//! The driver body, shared by the blocking and the async driver.
//!
//! [`define_driver!`] expands once with plain functions and once with `async` functions, and
//! inserts `.await` after every bus access and delay.

/// Defines `reset`, the bus interface trait with its implementations, and the driver
/// struct with its methods.
///
/// `$i2c`, `$spi` and `$delay` are the bus and delay traits, `$doc` is the struct
/// documentation, `$trait_attr` are attributes of the interface trait, `$($async)?` is empty
/// or `async`, and `$($await)*` is empty or `.await`.
macro_rules! define_driver {
    (
        $i2c:path,
        $spi:path,
        $delay:path,
        $doc:literal,
        [$(#[$trait_attr:meta])*],
        [$($async:tt)?],
        [$($await:tt)*]
    ) => {
        use $crate::buffer::Buffer;
        #[cfg(feature = "render")]
        use $crate::render::{Band, Renderer};
        use $crate::commands::hardware_commands::{Command, ToBits};
        use $crate::commands::{
            AddressingMode, ChargePump, ClockDivide, ColumnAddress, ComScanReversed, Contrast,
            DisplayOffset, DisplayOn, EntireDisplayOn, HorizontalScroll, I2C_COMMAND_STREAM,
            I2C_DATA_STREAM, Inverse, Opcode, PageAddress, Precharge, ScrollLeft, ScrollRight,
            SegmentRemap, StartLine, VcomhLevel, word,
        };
        use $crate::geometry::{Area, AreaError};
        use $crate::interface::{I2cInterface, REPEAT_CHUNK, SpiError, SpiInterface, sealed::Sealed};
        use $crate::{Error, RESET_DELAY_MS, RESET_PULSE_US, Rotation, ScrollDirection, Size};
        use embedded_hal::digital::OutputPin;
        use embedded_hal::i2c::Operation as I2cOperation;
        use embedded_hal::spi::Operation as SpiOperation;

        /// Resets the controller through its active-low `RES#` pin: holds it low for
        /// [`RESET_PULSE_US`](crate::RESET_PULSE_US), then waits
        /// [`RESET_DELAY_MS`](crate::RESET_DELAY_MS).
        ///
        /// The settings return to their power-on defaults; call `init` next.
        ///
        /// # Errors
        ///
        /// Returns the pin error if `RES#` cannot be driven.
        pub $($async)? fn reset<P, D>(rst: &mut P, delay: &mut D) -> Result<(), P::Error>
        where
            P: OutputPin,
            D: $delay,
        {
            rst.set_low()?;
            delay.delay_us(RESET_PULSE_US) $($await)*;
            rst.set_high()?;
            delay.delay_ms(RESET_DELAY_MS) $($await)*;
            Ok(())
        }

        /// Command and GDDRAM access over a bus: [`I2cInterface`] or [`SpiInterface`].
        ///
        /// The trait is sealed. Use it as a bound, to write code for both buses.
        $(#[$trait_attr])*
        pub trait Interface: Sealed {
            /// The error type of the bus adapter.
            type Error;

            /// Sends one command: the opcode byte, then its parameter bytes, in command mode.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn send_command(&mut self, opcode: u8, parameters: &[u8]) -> Result<(), Self::Error>;

            /// Sends GDDRAM bytes in data mode. They go to the GDDRAM pointer, which
            /// advances by the addressing mode.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn send_data(&mut self, data: &[u8]) -> Result<(), Self::Error>;

            /// Sends `byte` `count` times in data mode, in transfers of up to 32 bytes from
            /// a stack buffer.
            ///
            /// # Errors
            ///
            /// Returns the bus error if a transfer fails.
            $($async)? fn send_data_repeat(&mut self, byte: u8, count: usize) -> Result<(), Self::Error> {
                let chunk = [byte; REPEAT_CHUNK];
                let mut left = count;
                while left > 0 {
                    let len = left.min(REPEAT_CHUNK);
                    self.send_data(chunk.get(..len).unwrap_or_default()) $($await)* ?;
                    left = left.saturating_sub(len);
                }

                Ok(())
            }
        }

        impl<I: $i2c> Interface for I2cInterface<I> {
            type Error = I::Error;

            $($async)? fn send_command(&mut self, opcode: u8, parameters: &[u8]) -> Result<(), Self::Error> {
                let head = [I2C_COMMAND_STREAM, opcode];
                if parameters.is_empty() {
                    return self.i2c.write(self.address, &head) $($await)*;
                }

                // Adjacent writes go out as one transfer, without a repeated start.
                self.i2c
                    .transaction(self.address, &mut [I2cOperation::Write(&head), I2cOperation::Write(parameters)])
                    $($await)*
            }

            $($async)? fn send_data(&mut self, data: &[u8]) -> Result<(), Self::Error> {
                if data.is_empty() {
                    return Ok(());
                }

                self.i2c
                    .transaction(self.address, &mut [I2cOperation::Write(&[I2C_DATA_STREAM]), I2cOperation::Write(data)])
                    $($await)*
            }
        }

        impl<S: $spi, DC: OutputPin> Interface for SpiInterface<S, DC> {
            type Error = SpiError<S::Error, DC::Error>;

            $($async)? fn send_command(&mut self, opcode: u8, parameters: &[u8]) -> Result<(), Self::Error> {
                // Parameters are command bytes too: D/C# stays low.
                self.dc.set_low().map_err(SpiError::Pin)?;
                self.spi
                    .transaction(&mut [SpiOperation::Write(&[opcode]), SpiOperation::Write(parameters)])
                    $($await)*
                    .map_err(SpiError::Spi)
            }

            $($async)? fn send_data(&mut self, data: &[u8]) -> Result<(), Self::Error> {
                if data.is_empty() {
                    return Ok(());
                }

                self.dc.set_high().map_err(SpiError::Pin)?;
                self.spi.write(data) $($await)* .map_err(SpiError::Spi)
            }
        }

        #[doc = $doc]
        ///
        /// `B` is the bus: [`I2cInterface`] from [`new`](Ssd1306::new), or [`SpiInterface`]
        /// from [`new_spi`](Ssd1306::new_spi).
        #[derive(Debug)]
        pub struct Ssd1306<B> {
            /// The bus adapter.
            bus: B,
            /// The panel size; bounds every area the driver writes.
            size: Size,
            /// Whether the GDDRAM changed outside [`render`](Self::render) since its last
            /// call: the next render then sends every page.
            #[cfg(feature = "render")]
            stale: bool,
        }

        impl<I> Ssd1306<I2cInterface<I>> {
            /// Creates a driver for a module of `size` on an I²C bus, at the 7-bit device
            /// `address` (`0x3C` or `0x3D`). Performs no bus access; call
            /// [`init`](Self::init) next.
            pub fn new(i2c: I, address: u8, size: Size) -> Self {
                Self {
                    bus: I2cInterface { i2c, address },
                    size,
                    #[cfg(feature = "render")]
                    stale: true,
                }
            }
        }

        impl<S, DC> Ssd1306<SpiInterface<S, DC>> {
            /// Creates a driver for a module of `size` on 4-wire SPI, with the `D/C#` pin.
            /// Performs no bus access; call [`init`](Self::init) next.
            pub fn new_spi(spi: S, dc: DC, size: Size) -> Self {
                Self {
                    bus: SpiInterface { spi, dc },
                    size,
                    #[cfg(feature = "render")]
                    stale: true,
                }
            }
        }

        impl<B> Ssd1306<B> {
            /// Consumes the driver and returns the bus adapter.
            pub fn release(self) -> B {
                self.bus
            }

            /// The panel size.
            pub fn size(&self) -> Size {
                self.size
            }

            /// Records a GDDRAM write outside [`render`](Self::render), so that the next
            /// render sends every page. Does nothing without the `render` feature.
            fn mark_stale(&mut self) {
                #[cfg(feature = "render")]
                {
                    self.stale = true;
                }
            }
        }

        impl<B: Interface> Ssd1306<B> {
            /// Initializes the controller for the panel size: display off, clock, multiplex
            /// ratio, offset, start line, charge pump on, horizontal addressing,
            /// [`Rotation::Normal`], COM pins, contrast, pre-charge, `V_COMH`, scroll off,
            /// normal display, display on.
            ///
            /// Assumes a module that powers the panel from the charge pump, as most do. For
            /// an external `V_CC`, send `ChargePump(false)` and a pre-charge of 2 and 2
            /// afterwards. The GDDRAM content is undefined: call [`clear`](Self::clear).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn init(&mut self) -> Result<(), Error<B::Error>> {
                let size = self.size;
                self.mark_stale();
                self.send_word(&DisplayOn(false)) $($await)* ?;
                self.send(&ClockDivide::default()) $($await)* ?;
                self.send(&size.multiplex()) $($await)* ?;
                self.send(&DisplayOffset(0)) $($await)* ?;
                self.send_word(&StartLine::new(0)) $($await)* ?;
                self.send(&ChargePump(true)) $($await)* ?;
                self.send(&AddressingMode::Horizontal) $($await)* ?;
                self.set_rotation(Rotation::Normal) $($await)* ?;
                self.send(&size.com_pins()) $($await)* ?;
                self.send(&Contrast(0xCF)) $($await)* ?;
                self.send(&Precharge::new(1, 15).unwrap_or_default()) $($await)* ?;
                self.send(&VcomhLevel::Vcc083) $($await)* ?;
                self.send_command(Opcode::DeactivateScroll.code(), &[]) $($await)* ?;
                self.send_word(&EntireDisplayOn(false)) $($await)* ?;
                self.send_word(&Inverse(false)) $($await)* ?;
                self.send_word(&DisplayOn(true)) $($await)*
            }

            /// Sends a raw command: the opcode byte, then its parameter bytes.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn send_command(&mut self, opcode: u8, parameters: &[u8]) -> Result<(), Error<B::Error>> {
                self.bus.send_command(opcode, parameters) $($await)* .map_err(Error::Bus)
            }

            /// Sends a typed command with parameter bytes, such as
            /// [`Contrast`](crate::commands::Contrast) or
            /// [`MultiplexRatio`](crate::commands::MultiplexRatio).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn send<C>(&mut self, command: &C) -> Result<(), Error<B::Error>>
            where
                C: Command<Opcode = u8> + ToBits,
                C::Target: AsRef<[u8]>,
            {
                self.send_command(C::OPCODE, command.to_bits().as_ref()) $($await)*
            }

            /// Sends a typed command word, such as [`StartLine`](crate::commands::StartLine)
            /// or [`DisplayOn`](crate::commands::DisplayOn).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn send_word<C>(&mut self, command: &C) -> Result<(), Error<B::Error>>
            where
                C: Command<Opcode = u8> + ToBits<Target = u8>,
            {
                self.send_command(word(command), &[]) $($await)*
            }

            /// Turns the display on, or off (sleep mode; the GDDRAM is kept).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn set_display_on(&mut self, on: bool) -> Result<(), Error<B::Error>> {
                self.send_word(&DisplayOn(on)) $($await)*
            }

            /// Sets the contrast, `0` to `255`.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn set_contrast(&mut self, contrast: u8) -> Result<(), Error<B::Error>> {
                self.send(&Contrast(contrast)) $($await)*
            }

            /// Inverts the display: set GDDRAM bits turn their pixels off.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn set_inverted(&mut self, inverted: bool) -> Result<(), Error<B::Error>> {
                self.send_word(&Inverse(inverted)) $($await)*
            }

            /// Sets the rotation. The segment re-map applies only to data written afterwards:
            /// redraw the screen after a change.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn set_rotation(&mut self, rotation: Rotation) -> Result<(), Error<B::Error>> {
                self.mark_stale();
                let (remap, reversed) = rotation.flags();
                self.send_word(&SegmentRemap(remap)) $($await)* ?;
                self.send_word(&ComScanReversed(reversed)) $($await)*
            }

            /// Sets the GDDRAM row shown on the top line, `0` to `63`: a vertical scroll by
            /// whole rows without rewriting the GDDRAM.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn set_start_line(&mut self, line: u8) -> Result<(), Error<B::Error>> {
                self.send_word(&StartLine::new(line)) $($await)*
            }

            /// Sets the column and page windows to `area`; the pointer moves to its start.
            $($async)? fn set_area(&mut self, area: Area) -> Result<(), Error<B::Error>> {
                self.send(&ColumnAddress { start: area.column, end: area.last_column }) $($await)* ?;
                self.send(&PageAddress { start: area.page, end: area.last_page }) $($await)*
            }

            /// Writes GDDRAM bytes to an area of `width` columns from `column`, and as many
            /// pages from `page` as `data` fills. Each byte is one column of one page, least
            /// significant bit on top; rows of `width` bytes run top to bottom.
            ///
            /// Needs no frame buffer: draw tiles, glyphs or sprites of whole pages directly.
            ///
            /// Needs horizontal addressing mode, which [`init`](Self::init) sets: after
            /// another [`AddressingMode`](crate::commands::AddressingMode), the bytes land in
            /// the wrong place. Do not draw while a scroll runs.
            ///
            /// # Errors
            ///
            /// - [`Error::BufferLength`] if `data` is empty or not a multiple of `width`.
            /// - [`Error::OutOfBounds`] if the area does not lie within the display.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn draw(&mut self, column: u8, page: u8, width: u8, data: &[u8]) -> Result<(), Error<B::Error>> {
                self.mark_stale();
                self.write(column, page, width, data) $($await)*
            }

            /// Writes `data` as [`draw`](Self::draw) does, but leaves the record of
            /// [`render`](Self::render) as it is.
            $($async)? fn write(&mut self, column: u8, page: u8, width: u8, data: &[u8]) -> Result<(), Error<B::Error>> {
                let area = Area::for_data(self.size, column, page, width, data.len()).map_err(|error| match error {
                    AreaError::Length => Error::BufferLength,
                    AreaError::Bounds => Error::OutOfBounds,
                })?;
                self.set_area(area) $($await)* ?;
                self.bus.send_data(data) $($await)* .map_err(Error::Bus)
            }

            /// Writes `data` into one page from `column` on: one byte per column.
            ///
            /// # Errors
            ///
            /// As [`draw`](Self::draw).
            pub $($async)? fn draw_page(&mut self, column: u8, page: u8, data: &[u8]) -> Result<(), Error<B::Error>> {
                let width = u8::try_from(data.len()).map_err(|_| Error::OutOfBounds)?;
                self.draw(column, page, width, data) $($await)*
            }

            /// Writes a [`Buffer`] to the area from `column` and `page` on. A buffer of the
            /// full size goes to `(0, 0)`; a band of pages goes to its page.
            ///
            /// # Errors
            ///
            /// As [`draw`](Self::draw).
            pub $($async)? fn flush<const WIDTH: usize, const PAGES: usize>(
                &mut self,
                buffer: &Buffer<WIDTH, PAGES>,
                column: u8,
                page: u8,
            ) -> Result<(), Error<B::Error>> {
                let width = u8::try_from(WIDTH).map_err(|_| Error::OutOfBounds)?;
                self.draw(column, page, width, buffer.data()) $($await)*
            }

            /// Sets every GDDRAM byte to `byte`: all 8 pages, also the 4 that a 128×32 panel
            /// does not show, so that a start line, display offset or vertical scroll shows
            /// no stale content.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn fill(&mut self, byte: u8) -> Result<(), Error<B::Error>> {
                self.mark_stale();
                self.set_area(Area::GDDRAM) $($await)* ?;
                self.bus.send_data_repeat(byte, Area::GDDRAM.len()) $($await)* .map_err(Error::Bus)
            }

            /// Turns every pixel off.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn clear(&mut self) -> Result<(), Error<B::Error>> {
                self.fill(0) $($await)*
            }

            /// Draws a frame without a frame buffer: calls `scene` once per page with a
            /// [`Band`] of that page, and sends the pages that changed since the last render.
            /// Returns the number of pages sent.
            ///
            /// The scene draws in screen coordinates, and must draw the same frame for each
            /// band. `renderer` remembers what the display shows; use one per display. The
            /// first render, and the first after a write outside `render`, sends every page.
            /// Effects such as [`set_contrast`](Self::set_contrast),
            /// [`set_inverted`](Self::set_inverted) and
            /// [`set_start_line`](Self::set_start_line) leave the GDDRAM as it is and do not
            /// cause a full redraw.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails. The pages not sent are sent on the
            /// next render.
            #[cfg(feature = "render")]
            #[cfg_attr(docsrs, doc(cfg(feature = "render")))]
            pub $($async)? fn render<F>(&mut self, renderer: &mut Renderer, mut scene: F) -> Result<u8, Error<B::Error>>
            where
                F: FnMut(&mut Band<'_>),
            {
                if core::mem::take(&mut self.stale) {
                    renderer.invalidate();
                }

                let mut sent = 0_u8;
                for page in 0..self.size.pages() {
                    let sum = renderer.draw_band(page, self.size.height(), &mut scene);
                    if renderer.shows(page, sum) {
                        continue;
                    }

                    renderer.forget(page);
                    self.write(0, page, self.size.width(), renderer.band()) $($await)* ?;
                    renderer.remember(page, sum);
                    sent = sent.saturating_add(1);
                }

                Ok(sent)
            }

            /// Starts a continuous horizontal scroll of the pages in `scroll`. Stops a
            /// running scroll first, as the datasheet requires. Stop the scroll before
            /// drawing: the datasheet forbids GDDRAM writes while it runs.
            ///
            /// # Errors
            ///
            /// - [`Error::OutOfBounds`] if `end_page` lies before `start_page` or below the
            ///   panel.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn start_scroll(
                &mut self,
                direction: ScrollDirection,
                scroll: HorizontalScroll,
            ) -> Result<(), Error<B::Error>> {
                if scroll.end_page < scroll.start_page || scroll.end_page >= self.size.pages() {
                    return Err(Error::OutOfBounds);
                }

                self.stop_scroll() $($await)* ?;
                match direction {
                    ScrollDirection::Right => self.send(&ScrollRight(scroll)) $($await)* ?,
                    ScrollDirection::Left => self.send(&ScrollLeft(scroll)) $($await)* ?,
                }
                self.send_command(Opcode::ActivateScroll.code(), &[]) $($await)*
            }

            /// Stops scrolling. The scrolled GDDRAM content is not restored: redraw it.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn stop_scroll(&mut self) -> Result<(), Error<B::Error>> {
                // A scroll moves the GDDRAM content: the next render redraws it.
                self.mark_stale();
                self.send_command(Opcode::DeactivateScroll.code(), &[]) $($await)*
            }
        }
    };
}

pub(crate) use define_driver;
