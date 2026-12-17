//! # Solomon Systech SSD1306 OLED Controller Commands
//!
//! This crate provides the SSD1306 command set and typed parameter layouts.
//!
//! The SSD1306 has no readable register file over I²C or 4-wire SPI: the host only writes.
//! A command is one opcode byte, followed by zero to six parameter bytes. Both go out in
//! command mode: with the `D/C#` pin low on SPI, after a `0x00` control byte on I²C.
//! Display data goes to the graphic display data RAM (GDDRAM) in data mode.
//!
//! Commands come in two shapes:
//!
//! - **Opcode and parameter bytes**, such as [`Contrast`] (`81h`, then the level). These
//!   implement [`hardware_commands::Command`] and [`ToBits`](hardware_commands::ToBits)
//!   with an array of parameter bytes.
//! - **Command words**: the parameter sits in the low bits of the opcode byte, such as
//!   [`StartLine`] (`40h` to `7Fh`). These implement [`ToBits`](hardware_commands::ToBits)
//!   with a `u8` of parameter bits; [`word`] combines them with the opcode.
//!
//! Commands without parameters (`2Eh`, `2Fh`, `E3h`) are only in [`Opcode`].
//!
//! Codes and layouts follow the SSD1306 datasheet (Rev 1.1, April 2008).

#![deny(missing_docs)]
#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod opcode;
mod parameters;
mod words;

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

pub use hardware_commands;
pub use opcode::Opcode;
pub use parameters::*;
pub use words::*;

/// The number of columns (segments) of the GDDRAM.
pub const WIDTH: u8 = 128;

/// The number of pages of the GDDRAM. A page is a band of 8 rows; one byte holds one
/// column of a page, least significant bit on top.
pub const PAGES: u8 = 8;

/// The number of rows (COM lines) of the GDDRAM: 8 pages of 8 rows.
pub const HEIGHT: u8 = 64;

/// The control byte that starts a command stream on I²C: `Co = 0`, `D/C# = 0`. All
/// following bytes of the transfer are command bytes.
pub const I2C_COMMAND_STREAM: u8 = 0x00;

/// The control byte that starts a data stream on I²C: `Co = 0`, `D/C# = 1`. All following
/// bytes of the transfer go to the GDDRAM.
pub const I2C_DATA_STREAM: u8 = 0x40;

/// Bit 7 of an I²C control byte: `Co`, continuation. When set, only one byte follows,
/// then another control byte.
pub const I2C_CONTINUATION: u8 = 0x80;

/// Bit 6 of an I²C control byte: `D/C#`. Set for GDDRAM data, clear for commands.
pub const I2C_DATA: u8 = 0x40;

/// Combines a command word with its opcode: the byte to send.
///
/// ```
/// use ssd1306_commands::{StartLine, word};
///
/// assert_eq!(word(&StartLine::new(5)), 0x45);
/// ```
#[must_use]
pub fn word<C>(command: &C) -> u8
where
    C: hardware_commands::Command<Opcode = u8> + hardware_commands::ToBits<Target = u8>,
{
    C::OPCODE | command.to_bits()
}
