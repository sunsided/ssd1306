//! # SSD1306 OLED driver
//!
//! A `no_std` driver for the Solomon Systech SSD1306 monochrome OLED controller (128×64 and
//! 128×32 modules), built on [`embedded-hal`] 1.0, on I²C ([`Ssd1306::new`]) or 4-wire SPI
//! ([`Ssd1306::new_spi`]). Enable the `async` feature for the same driver on
//! [`embedded-hal-async`] in the `asynch` module.
//!
//! ## Example
//!
//! ```
//! # use core::cell::RefCell;
//! # use ssd1306_sim::{FakeI2c, Ssd1306Model};
//! use ssd1306_ng::{Size, Ssd1306};
//! # let model = RefCell::new(Ssd1306Model::default());
//! # let i2c = FakeI2c::new(&model);
//!
//! let mut display = Ssd1306::new(i2c, 0x3C, Size::Display128x64);
//! display.init()?;
//! display.clear()?;
//!
//! // An 8×8 tile at column 16 of page 2 (rows 16 to 23): one byte per column.
//! display.draw_page(16, 2, &[0x18, 0x3C, 0x7E, 0xFF, 0xFF, 0x7E, 0x3C, 0x18])?;
//! # assert!(model.borrow().panel_pixel(19, 16));
//! # Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! ## Memory
//!
//! The controller holds the image in its GDDRAM: 8 pages of 8 rows, one byte per column of
//! a page, least significant bit on top. The driver writes it directly
//! ([`draw`](Ssd1306::draw), [`draw_page`](Ssd1306::draw_page), [`fill`](Ssd1306::fill)),
//! so it needs no frame buffer: on an ATmega328P with 2 KiB of RAM, draw tiles and glyphs
//! of whole pages straight to the display.
//!
//! For a full screen in 128 bytes, enable the `render` feature and use `Ssd1306::render`:
//! it calls the scene once per page with a `Band` of that page, and sends only the pages
//! that changed since the last frame. The scene draws in screen coordinates. With the
//! `embedded-graphics` feature too, a `Band` is a `DrawTarget`:
//!
#![cfg_attr(all(feature = "render", feature = "embedded-graphics"), doc = "```")]
#![cfg_attr(
    not(all(feature = "render", feature = "embedded-graphics")),
    doc = "```ignore"
)]
//! # use core::cell::RefCell;
//! # use ssd1306_sim::{FakeI2c, Ssd1306Model};
//! use embedded_graphics::mono_font::{MonoTextStyle, ascii::FONT_6X10};
//! use embedded_graphics::pixelcolor::BinaryColor;
//! use embedded_graphics::prelude::*;
//! use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
//! use embedded_graphics::text::Text;
//! use ssd1306_ng::{Renderer, Ssd1306};
//! # let model = RefCell::new(Ssd1306Model::default());
//! # let mut display = Ssd1306::new(FakeI2c::new(&model), 0x3C, ssd1306_ng::Size::Display128x64);
//! # display.init()?;
//!
//! let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
//! let ball = PrimitiveStyle::with_fill(BinaryColor::On);
//! let mut renderer = Renderer::new();
//! for x in 0..3 {
//!     let sent = display.render(&mut renderer, |band| {
//!         let Ok(_) = Text::new("Score 7", Point::new(0, 8), style).draw(band);
//!         let Ok(()) = Rectangle::new(Point::new(x, 40), Size::new(4, 4)).into_styled(ball).draw(band);
//!     })?;
//!     // All 8 pages for the first frame; then only page 5, where the ball moves.
//!     assert_eq!(sent, if x == 0 { 8 } else { 1 });
//! }
//! # assert!(model.borrow().panel_pixel(2, 40));
//! # Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! A [`Buffer`] holds pixels in the GDDRAM layout for [`Ssd1306::flush`]: [`FullBuffer`]
//! the whole screen in 1 KiB, a [`PageBuffer`] one page in 128 bytes.
//!
//! ## Effects
//!
//! Some effects cost one command and leave the GDDRAM as it is. With the `render` feature,
//! the next render still sends only the changed pages:
//!
//! - **Flash**, for a hit: [`set_inverted`](Ssd1306::set_inverted) for a frame or two.
//! - **Shake**: [`set_start_line`](Ssd1306::set_start_line) with a small offset, then back
//!   to `0`. The rows that move out at the top come back at the bottom.
//! - **Fade** in or out: [`set_contrast`](Ssd1306::set_contrast) in steps. The panel stays
//!   visible at contrast `0`; turn it off with [`set_display_on`](Ssd1306::set_display_on).
//!
//! ```
//! # use core::cell::RefCell;
//! # use ssd1306_sim::{FakeI2c, Ssd1306Model};
//! use ssd1306_ng::{Size, Ssd1306};
//! # let model = RefCell::new(Ssd1306Model::default());
//! # let mut display = Ssd1306::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
//! # display.init()?;
//!
//! // Shake: 2 rows up, 2 rows down, rest. One command per frame.
//! for line in [2, 62, 0] {
//!     display.set_start_line(line)?;
//! }
//!
//! // Fade out, then turn the panel off.
//! for contrast in (0..=0xCF_u8).rev().step_by(16) {
//!     display.set_contrast(contrast)?;
//! }
//! display.set_display_on(false)?;
//! # assert!(!model.borrow().is_display_on());
//! # Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! ## Bring-up
//!
//! ```mermaid
//! flowchart LR
//!     reset["reset (optional, RES#)"] --> init[init: display off,<br/>timing, charge pump,<br/>addressing, rotation]
//!     init --> on[display on]
//!     on --> clear[clear]
//!     clear --> draw[draw / flush]
//! ```
//!
//! ## Typed commands
//!
//! [`Ssd1306::send`] and [`Ssd1306::send_word`] send any command of [`commands`], for
//! settings the driver has no method for:
//!
//! ```
//! # use core::cell::RefCell;
//! # use ssd1306_sim::{FakeI2c, Ssd1306Model};
//! use ssd1306_ng::commands::{DisplayOffset, VerticalScrollArea};
//! use ssd1306_ng::{Size, Ssd1306};
//! # let model = RefCell::new(Ssd1306Model::default());
//! # let mut display = Ssd1306::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
//!
//! display.send(&DisplayOffset(4))?;
//! display.send(&VerticalScrollArea { fixed_rows: 16, scroll_rows: 48 })?;
//! # assert_eq!(model.borrow().display_offset(), 4);
//! # Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! [`embedded-hal`]: https://crates.io/crates/embedded-hal
//! [`embedded-hal-async`]: https://crates.io/crates/embedded-hal-async

#![deny(missing_docs)]
#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "async")]
#[cfg_attr(docsrs, doc(cfg(feature = "async")))]
pub mod asynch;
mod blocking;
mod buffer;
mod driver;
mod error;
mod geometry;
mod interface;
#[cfg(feature = "render")]
mod render;

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

pub use blocking::{Interface, Ssd1306, reset};
pub use buffer::{Buffer, FullBuffer, PageBuffer};
pub use error::Error;
pub use geometry::{Rotation, Size};
pub use interface::{I2cInterface, SpiError, SpiInterface};
#[cfg(feature = "render")]
#[cfg_attr(docsrs, doc(cfg(feature = "render")))]
pub use render::{Band, Renderer};
pub use ssd1306_commands as commands;

/// The I²C device address with `SA0` low; most modules.
pub const ADDRESS: u8 = 0x3C;

/// The I²C device address with `SA0` high.
pub const ADDRESS_ALTERNATE: u8 = 0x3D;

/// How long [`reset`] holds `RES#` low, in microseconds. The datasheet requires at least
/// 3 µs.
pub const RESET_PULSE_US: u32 = 10;

/// How long [`reset`] waits after releasing `RES#`, in milliseconds.
pub const RESET_DELAY_MS: u32 = 10;

/// The direction of a horizontal scroll.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ScrollDirection {
    /// Content moves right.
    #[default]
    Right,
    /// Content moves left.
    Left,
}
