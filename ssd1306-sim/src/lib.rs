//! # Solomon Systech SSD1306 behavioral model
//!
//! A command-level model of the SSD1306 OLED controller for host tests of the `ssd1306-ng`
//! driver. It decodes the byte streams of both buses the driver supports:
//!
//! - I²C: [`FakeI2c`] on the model; control bytes select command or
//!   data mode, with or without the continuation bit `Co`.
//! - 4-wire SPI: [`FakeSpi`] on the model plus a [`SimPin`] on [`Line::Dc`].
//!
//! The model implements the 128×64 GDDRAM, the three addressing modes with their column
//! and page windows and pointers, every setting of the command table, the scroll setup
//! (state only), and the hardware reset through [`Line::Reset`].
//! [`Ssd1306Model::panel_pixel`] shows what the panel displays.
//!
//! ```mermaid
//! flowchart LR
//!     i2c[I²C control byte] --> route{D/C#}
//!     spi[SPI byte + D/C pin] --> route
//!     route -- command --> parser[opcode + parameters] --> settings
//!     route -- data --> gddram[GDDRAM at the pointer] --> advance[advance pointer]
//!     settings --> panel[panel_pixel]
//!     gddram --> panel
//! ```
//!
//! ## Assumptions
//!
//! - Segment re-map and COM scan direction apply when the panel shows the GDDRAM. On the
//!   chip, segment re-map affects only data written afterwards; the driver sets both
//!   before it writes data, so the difference does not show.
//! - The panel is wired as on common modules, mirrored in both axes: with segment re-map
//!   (`A1h`) and a reversed COM scan (`C8h`), GDDRAM column 0 and row 0 show top left.
//!   Without re-map, column `c` shows at `x = 127 - c`. With a normal COM scan, panel row
//!   `y` shows COM line `mux - 1 - y`, otherwise COM line `y`. COM line `l` shows GDDRAM
//!   row `(l + start line + offset) mod 64`. Rows from the multiplex ratio on are dark.
//!   The COM pin configuration is assumed to match the module wiring.
//! - In page addressing mode, the column pointer wraps from 127 to 0.
//! - The panel is dark while the display is off or the charge pump is off: modules
//!   without an external `V_CC` need the pump.
//! - Scrolling is stored, not animated: [`Ssd1306Model::is_scrolling`] reports it.
//! - Reads are not modeled: an I²C read is not acknowledged.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bus;
mod pins;

pub use fake_bus::{Clock, FakeDelay, FakeI2c};
pub use pins::{Line, SimPin};

use ssd1306_commands::{AddressingMode, HEIGHT, Opcode, PAGES, WIDTH};

/// An SPI device with an [`Ssd1306Model`] attached; pair it with a [`SimPin`] on
/// [`Line::Dc`].
pub type FakeSpi<'a> = fake_bus::FakeSpi<'a, Ssd1306Model>;

/// The I²C device address with `SA0` low.
pub const DEFAULT_ADDRESS: u8 = 0x3C;

/// The most parameter bytes any command takes (the horizontal scroll setups).
const MAX_PARAMETERS: usize = 6;

/// The last GDDRAM column.
const LAST_COLUMN: u8 = WIDTH - 1;

/// The last GDDRAM page.
const LAST_PAGE: u8 = PAGES - 1;

/// One page of the GDDRAM: a byte per column, least significant bit on the top row.
type Page = [u8; WIDTH_USIZE];

/// [`WIDTH`] as `usize`, for the array length.
const WIDTH_USIZE: usize = 128;

/// [`PAGES`] as `usize`, for the array length.
const PAGES_USIZE: usize = 8;

/// A command whose opcode arrived and whose parameters are still coming.
#[derive(Debug, Copy, Clone)]
struct Pending {
    /// The opcode byte.
    code: u8,
    /// The parameters received so far; the first `received` are valid.
    parameters: [u8; MAX_PARAMETERS],
    /// The number of parameters received.
    received: usize,
}

/// The state of the I²C byte stream within one transaction.
#[derive(Debug, Copy, Clone, Default)]
struct I2cStream {
    /// The next byte is a control byte.
    expect_control: bool,
    /// The bytes after the last control byte go to the GDDRAM.
    data: bool,
    /// The last control byte had `Co` set: one byte follows, then a control byte.
    continuation: bool,
}

/// The settings of the command table, at their power-on defaults after a reset.
#[derive(Debug, Copy, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool models one independent mode flag of the datasheet"
)]
struct Settings {
    /// The addressing mode (`20h`).
    addressing: AddressingMode,
    /// The column window (`21h`), inclusive.
    columns: (u8, u8),
    /// The page window (`22h`), inclusive.
    pages: (u8, u8),
    /// Display on (`AFh`).
    display_on: bool,
    /// Inverse display (`A7h`).
    inverse: bool,
    /// Entire display on (`A5h`).
    entire_on: bool,
    /// Segment re-map (`A1h`).
    segment_remap: bool,
    /// COM scan reversed (`C8h`).
    com_reversed: bool,
    /// Charge pump on (`8Dh` `14h`).
    charge_pump: bool,
    /// Contrast (`81h`).
    contrast: u8,
    /// Display start line (`40h`–`7Fh`).
    start_line: u8,
    /// Active rows (`A8h`), 16 to 64.
    multiplex: u8,
    /// Display offset (`D3h`).
    offset: u8,
    /// COM pins configuration byte (`DAh`).
    com_pins: u8,
    /// Clock divide byte (`D5h`).
    clock: u8,
    /// Pre-charge byte (`D9h`).
    precharge: u8,
    /// `V_COMH` byte (`DBh`).
    vcomh: u8,
    /// The last scroll setup: opcode and parameters.
    scroll_setup: Option<(u8, [u8; MAX_PARAMETERS])>,
    /// Scrolling is active (`2Fh`).
    scrolling: bool,
    /// Vertical scroll area (`A3h`): fixed rows and scrolling rows.
    scroll_area: (u8, u8),
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            addressing: AddressingMode::Page,
            columns: (0, LAST_COLUMN),
            pages: (0, LAST_PAGE),
            display_on: false,
            inverse: false,
            entire_on: false,
            segment_remap: false,
            com_reversed: false,
            charge_pump: false,
            contrast: 0x7F,
            start_line: 0,
            multiplex: HEIGHT,
            offset: 0,
            com_pins: 0x12,
            clock: 0x80,
            precharge: 0x22,
            vcomh: 0x20,
            scroll_setup: None,
            scrolling: false,
            scroll_area: (0, HEIGHT),
        }
    }
}

/// The behavioral model of an SSD1306.
#[derive(Debug, Clone)]
pub struct Ssd1306Model {
    /// The I²C device address.
    address: u8,
    /// The GDDRAM.
    gddram: [Page; PAGES_USIZE],
    /// The settings of the command table.
    settings: Settings,
    /// The GDDRAM column pointer.
    column: u8,
    /// The GDDRAM page pointer.
    page: u8,
    /// A command waiting for parameters.
    pending: Option<Pending>,
    /// The I²C stream state.
    i2c: I2cStream,
    /// The level of the SPI `D/C#` pin: high for data.
    dc: bool,
    /// `RES#` is low: the chip ignores the bus.
    in_reset: bool,
    /// Command bytes that are no documented opcode.
    unknown_commands: u64,
    /// GDDRAM bytes written.
    data_bytes: u64,
    /// The model time, in nanoseconds.
    now_ns: u64,
}

impl Default for Ssd1306Model {
    fn default() -> Self {
        Self::new(DEFAULT_ADDRESS)
    }
}

impl Ssd1306Model {
    /// Creates a model at I²C `address` (`0x3C` or `0x3D`), in the power-on state. The
    /// GDDRAM is cleared; on the chip, its content is undefined after power-on.
    #[must_use]
    pub fn new(address: u8) -> Self {
        Self {
            address,
            gddram: [[0; WIDTH_USIZE]; PAGES_USIZE],
            settings: Settings::default(),
            column: 0,
            page: 0,
            pending: None,
            i2c: I2cStream::default(),
            dc: false,
            in_reset: false,
            unknown_commands: 0,
            data_bytes: 0,
            now_ns: 0,
        }
    }

    /// The I²C device address.
    #[must_use]
    pub fn address(&self) -> u8 {
        self.address
    }

    /// The GDDRAM byte at `column` (0–127) of `page` (0–7), or `None` outside.
    #[must_use]
    pub fn gddram(&self, column: u8, page: u8) -> Option<u8> {
        self.gddram
            .get(usize::from(page))
            .and_then(|p| p.get(usize::from(column)))
            .copied()
    }

    /// The GDDRAM bit of `column` (0–127) and `row` (0–63); `false` outside.
    #[must_use]
    pub fn pixel(&self, column: u8, row: u8) -> bool {
        self.gddram(column, row >> 3_u32)
            .is_some_and(|byte| byte >> (row & 7) & 1 != 0)
    }

    /// Whether the panel lights the pixel at `x` (0–127, left) and `y` (0–63, top). See
    /// the assumptions in the crate docs.
    #[must_use]
    pub fn panel_pixel(&self, x: u8, y: u8) -> bool {
        let s = &self.settings;
        if !s.display_on || !s.charge_pump || x > LAST_COLUMN || y >= s.multiplex {
            return false;
        }
        if s.entire_on {
            return true;
        }

        let com = if s.com_reversed {
            y
        } else {
            s.multiplex.saturating_sub(1).saturating_sub(y)
        };
        let row = com.wrapping_add(s.start_line).wrapping_add(s.offset) & 0x3F;
        let column = if s.segment_remap {
            x
        } else {
            LAST_COLUMN.saturating_sub(x)
        };

        self.pixel(column, row) != s.inverse
    }

    /// The column pointer: where the next data byte goes.
    #[must_use]
    pub fn column_pointer(&self) -> u8 {
        self.column
    }

    /// The page pointer: where the next data byte goes.
    #[must_use]
    pub fn page_pointer(&self) -> u8 {
        self.page
    }

    /// The addressing mode.
    #[must_use]
    pub fn addressing_mode(&self) -> AddressingMode {
        self.settings.addressing
    }

    /// The column window, inclusive.
    #[must_use]
    pub fn column_window(&self) -> (u8, u8) {
        self.settings.columns
    }

    /// The page window, inclusive.
    #[must_use]
    pub fn page_window(&self) -> (u8, u8) {
        self.settings.pages
    }

    /// Whether the display is on (`AFh`).
    #[must_use]
    pub fn is_display_on(&self) -> bool {
        self.settings.display_on
    }

    /// Whether the display is inverse (`A7h`).
    #[must_use]
    pub fn is_inverse(&self) -> bool {
        self.settings.inverse
    }

    /// Whether all pixels are on regardless of the GDDRAM (`A5h`).
    #[must_use]
    pub fn is_entire_display_on(&self) -> bool {
        self.settings.entire_on
    }

    /// Whether the charge pump is on.
    #[must_use]
    pub fn is_charge_pump_on(&self) -> bool {
        self.settings.charge_pump
    }

    /// Whether the segment re-map is set (`A1h`).
    #[must_use]
    pub fn is_segment_remapped(&self) -> bool {
        self.settings.segment_remap
    }

    /// Whether the COM scan is reversed (`C8h`).
    #[must_use]
    pub fn is_com_scan_reversed(&self) -> bool {
        self.settings.com_reversed
    }

    /// The contrast.
    #[must_use]
    pub fn contrast(&self) -> u8 {
        self.settings.contrast
    }

    /// The display start line.
    #[must_use]
    pub fn start_line(&self) -> u8 {
        self.settings.start_line
    }

    /// The number of active rows (multiplex ratio).
    #[must_use]
    pub fn multiplex_ratio(&self) -> u8 {
        self.settings.multiplex
    }

    /// The display offset.
    #[must_use]
    pub fn display_offset(&self) -> u8 {
        self.settings.offset
    }

    /// The COM pins configuration byte (`DAh`).
    #[must_use]
    pub fn com_pins(&self) -> u8 {
        self.settings.com_pins
    }

    /// The clock divide byte (`D5h`).
    #[must_use]
    pub fn clock_divide(&self) -> u8 {
        self.settings.clock
    }

    /// The pre-charge byte (`D9h`).
    #[must_use]
    pub fn precharge(&self) -> u8 {
        self.settings.precharge
    }

    /// The `V_COMH` byte (`DBh`).
    #[must_use]
    pub fn vcomh(&self) -> u8 {
        self.settings.vcomh
    }

    /// Whether scrolling is active (`2Fh` after a setup).
    #[must_use]
    pub fn is_scrolling(&self) -> bool {
        self.settings.scrolling
    }

    /// The last scroll setup: its opcode and its parameter bytes (zero-padded to six).
    #[must_use]
    pub fn scroll_setup(&self) -> Option<(u8, [u8; MAX_PARAMETERS])> {
        self.settings.scroll_setup
    }

    /// The vertical scroll area (`A3h`): fixed rows and scrolling rows.
    #[must_use]
    pub fn vertical_scroll_area(&self) -> (u8, u8) {
        self.settings.scroll_area
    }

    /// The number of command bytes that were no documented opcode.
    #[must_use]
    pub fn unknown_commands(&self) -> u64 {
        self.unknown_commands
    }

    /// The number of GDDRAM bytes written.
    #[must_use]
    pub fn data_bytes(&self) -> u64 {
        self.data_bytes
    }

    /// Whether a command still waits for parameter bytes.
    #[must_use]
    pub fn is_command_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// The model time, in nanoseconds.
    #[must_use]
    pub fn now_ns(&self) -> u64 {
        self.now_ns
    }

    /// Drives `RES#`: low holds the chip in reset, and the settings and pointers return
    /// to their power-on defaults. The GDDRAM is kept.
    pub fn set_reset_line(&mut self, high: bool) {
        self.in_reset = !high;
        if !high {
            self.settings = Settings::default();
            self.column = 0;
            self.page = 0;
            self.pending = None;
            self.i2c = I2cStream::default();
        }
    }

    /// Receives one byte in command mode: an opcode or a parameter of the pending command.
    pub fn receive_command(&mut self, byte: u8) {
        if self.in_reset {
            return;
        }

        let Some(mut pending) = self.pending.take() else {
            self.start_command(byte);
            return;
        };

        if let Some(slot) = pending.parameters.get_mut(pending.received) {
            *slot = byte;
        }
        pending.received = pending.received.saturating_add(1);
        self.finish_or_wait(pending);
    }

    /// Receives one byte in data mode: writes it to the GDDRAM at the pointer and advances
    /// the pointer.
    pub fn receive_data(&mut self, byte: u8) {
        if self.in_reset {
            return;
        }

        if let Some(cell) = self
            .gddram
            .get_mut(usize::from(self.page))
            .and_then(|p| p.get_mut(usize::from(self.column)))
        {
            *cell = byte;
        }
        self.data_bytes = self.data_bytes.wrapping_add(1);
        self.advance_pointer();
    }

    /// Handles the opcode byte of a new command.
    fn start_command(&mut self, code: u8) {
        let Some(opcode) = Opcode::decode(code) else {
            self.unknown_commands = self.unknown_commands.wrapping_add(1);
            return;
        };

        let pending = Pending {
            code,
            parameters: [0; MAX_PARAMETERS],
            received: 0,
        };
        if opcode.parameter_count() == 0 {
            self.execute(opcode, &pending);
        } else {
            self.pending = Some(pending);
        }
    }

    /// Runs the pending command once all its parameters arrived; keeps it otherwise.
    fn finish_or_wait(&mut self, pending: Pending) {
        let Some(opcode) = Opcode::decode(pending.code) else {
            return;
        };
        if pending.received < opcode.parameter_count() {
            self.pending = Some(pending);
        } else {
            self.execute(opcode, &pending);
        }
    }

    /// Applies a complete command.
    fn execute(&mut self, opcode: Opcode, command: &Pending) {
        let [p0, p1, ..] = command.parameters;
        let code = command.code;
        match opcode {
            Opcode::LowerColumn => self.column = (self.column & 0xF0) | (code & 0x0F),
            Opcode::HigherColumn => self.column = (self.column & 0x0F) | ((code & 0x07) << 4_u32),
            Opcode::PageStart => self.page = code & 0x07,
            Opcode::AddressingMode => {
                if let Some(mode) = AddressingMode::from_byte(p0) {
                    self.settings.addressing = mode;
                }
            }
            Opcode::ColumnAddress => {
                self.settings.columns = (p0 & 0x7F, p1 & 0x7F);
                self.column = p0 & 0x7F;
            }
            Opcode::PageAddress => {
                self.settings.pages = (p0 & 0x07, p1 & 0x07);
                self.page = p0 & 0x07;
            }
            _ => self.apply_setting(opcode, command),
        }
    }

    /// Applies a command that changes a setting but not the GDDRAM pointer.
    fn apply_setting(&mut self, opcode: Opcode, command: &Pending) {
        let [p0, p1, ..] = command.parameters;
        let set = command.code & 0x01 != 0;
        let s = &mut self.settings;
        match opcode {
            Opcode::DisplayOn => s.display_on = set,
            Opcode::Inverse => s.inverse = set,
            Opcode::EntireDisplayOn => s.entire_on = set,
            Opcode::SegmentRemap => s.segment_remap = set,
            Opcode::ComScanDirection => s.com_reversed = command.code & 0x08 != 0,
            Opcode::StartLine => s.start_line = command.code & 0x3F,
            Opcode::Contrast => s.contrast = p0,
            Opcode::ChargePump => s.charge_pump = p0 & 0x04 != 0,
            // Values below 15 are invalid and ignored by the chip.
            Opcode::MultiplexRatio if p0 & 0x3F >= 15 => {
                s.multiplex = (p0 & 0x3F).saturating_add(1);
            }
            Opcode::DisplayOffset => s.offset = p0 & 0x3F,
            Opcode::ComPins => s.com_pins = p0,
            Opcode::ClockDivide => s.clock = p0,
            Opcode::Precharge => s.precharge = p0,
            Opcode::VcomhLevel => s.vcomh = p0,
            Opcode::VerticalScrollArea => s.scroll_area = (p0 & 0x3F, p1 & 0x7F),
            Opcode::ScrollRight
            | Opcode::ScrollLeft
            | Opcode::ScrollVerticalRight
            | Opcode::ScrollVerticalLeft => {
                s.scroll_setup = Some((command.code, command.parameters));
            }
            Opcode::ActivateScroll => s.scrolling = s.scroll_setup.is_some(),
            Opcode::DeactivateScroll => s.scrolling = false,
            _ => {}
        }
    }

    /// Advances the GDDRAM pointer after a data byte, by the addressing mode.
    fn advance_pointer(&mut self) {
        let (first_column, last_column) = self.settings.columns;
        let (first_page, last_page) = self.settings.pages;
        match self.settings.addressing {
            AddressingMode::Page => {
                self.column = if self.column >= LAST_COLUMN {
                    0
                } else {
                    self.column.saturating_add(1)
                };
            }
            AddressingMode::Horizontal => {
                if self.column >= last_column {
                    self.column = first_column;
                    self.page = wrap_next(self.page, first_page, last_page);
                } else {
                    self.column = self.column.saturating_add(1);
                }
            }
            AddressingMode::Vertical => {
                if self.page >= last_page {
                    self.page = first_page;
                    self.column = wrap_next(self.column, first_column, last_column);
                } else {
                    self.page = self.page.saturating_add(1);
                }
            }
        }
    }
}

/// The next address after `value` within the inclusive window `first..=last`, wrapping
/// back to `first`.
fn wrap_next(value: u8, first: u8, last: u8) -> u8 {
    if value >= last {
        first
    } else {
        value.saturating_add(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends command bytes to the model.
    fn commands(model: &mut Ssd1306Model, bytes: &[u8]) {
        for &byte in bytes {
            model.receive_command(byte);
        }
    }

    /// Horizontal mode fills the window column by column, then page by page, and wraps.
    #[test]
    fn horizontal_mode_wraps_within_the_window() {
        let mut model = Ssd1306Model::default();
        commands(&mut model, &[0x20, 0x00, 0x21, 10, 11, 0x22, 2, 3]);
        for byte in 1..=5 {
            model.receive_data(byte);
        }

        assert_eq!(model.gddram(10, 2), Some(5), "wrapped to the window start");
        assert_eq!(model.gddram(11, 2), Some(2));
        assert_eq!(model.gddram(10, 3), Some(3));
        assert_eq!(model.gddram(11, 3), Some(4));
    }

    /// Vertical mode fills the window page by page, then column by column.
    #[test]
    fn vertical_mode_goes_down_first() {
        let mut model = Ssd1306Model::default();
        commands(&mut model, &[0x20, 0x01, 0x21, 0, 1, 0x22, 0, 1]);
        for byte in 1..=3 {
            model.receive_data(byte);
        }

        assert_eq!(model.gddram(0, 0), Some(1));
        assert_eq!(model.gddram(0, 1), Some(2));
        assert_eq!(model.gddram(1, 0), Some(3));
    }

    /// Page mode takes the column from two nibble commands and the page from `B0h`.
    #[test]
    fn page_mode_uses_the_nibble_commands() {
        let mut model = Ssd1306Model::default();
        commands(&mut model, &[0xB5, 0x0A, 0x14]);
        model.receive_data(0xAA);

        assert_eq!(model.gddram(0x4A, 5), Some(0xAA));
    }

    /// The panel stays dark until display and charge pump are on.
    #[test]
    fn panel_needs_display_and_charge_pump() {
        let mut model = Ssd1306Model::default();
        commands(&mut model, &[0xA5]);
        assert!(!model.panel_pixel(0, 0), "display off");

        commands(&mut model, &[0xAF]);
        assert!(!model.panel_pixel(0, 0), "charge pump off");

        commands(&mut model, &[0x8D, 0x14]);
        assert!(model.panel_pixel(0, 0), "entire display on");
    }

    /// Unknown command bytes are counted and do not disturb the next command.
    #[test]
    fn unknown_commands_are_counted() {
        let mut model = Ssd1306Model::default();
        commands(&mut model, &[0xFF, 0x81, 0x10]);

        assert_eq!(model.unknown_commands(), 1);
        assert_eq!(model.contrast(), 0x10);
    }
}
