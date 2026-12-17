//! Command codes.

/// Command codes of the SSD1306, by the datasheet's command table (section 9).
///
/// For command words, the code is the base value with all parameter bits clear; see
/// [`word`](crate::word).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum Opcode {
    /// Lower column start address for page addressing mode (`00h`–`0Fh`). Command word,
    /// see [`LowerColumn`](crate::LowerColumn).
    LowerColumn = 0x00,
    /// Higher column start address for page addressing mode (`10h`–`1Fh`). Command word,
    /// see [`HigherColumn`](crate::HigherColumn).
    HigherColumn = 0x10,
    /// Memory addressing mode (`20h`). One parameter, see
    /// [`AddressingMode`](crate::AddressingMode).
    AddressingMode = 0x20,
    /// Column address window for horizontal and vertical addressing mode (`21h`). Two
    /// parameters, see [`ColumnAddress`](crate::ColumnAddress).
    ColumnAddress = 0x21,
    /// Page address window for horizontal and vertical addressing mode (`22h`). Two
    /// parameters, see [`PageAddress`](crate::PageAddress).
    PageAddress = 0x22,
    /// Right horizontal scroll setup (`26h`). Six parameters, see
    /// [`ScrollRight`](crate::ScrollRight).
    ScrollRight = 0x26,
    /// Left horizontal scroll setup (`27h`). Six parameters, see
    /// [`ScrollLeft`](crate::ScrollLeft).
    ScrollLeft = 0x27,
    /// Vertical and right horizontal scroll setup (`29h`). Five parameters, see
    /// [`ScrollVerticalRight`](crate::ScrollVerticalRight).
    ScrollVerticalRight = 0x29,
    /// Vertical and left horizontal scroll setup (`2Ah`). Five parameters, see
    /// [`ScrollVerticalLeft`](crate::ScrollVerticalLeft).
    ScrollVerticalLeft = 0x2A,
    /// Deactivate scroll (`2Eh`). Rewrite the GDDRAM afterwards: the scrolled content is
    /// not restored.
    DeactivateScroll = 0x2E,
    /// Activate scroll (`2Fh`), with the last scroll setup.
    ActivateScroll = 0x2F,
    /// Display start line (`40h`–`7Fh`). Command word, see
    /// [`StartLine`](crate::StartLine).
    StartLine = 0x40,
    /// Contrast control (`81h`). One parameter, see [`Contrast`](crate::Contrast).
    Contrast = 0x81,
    /// Charge pump setting (`8Dh`). One parameter, see
    /// [`ChargePump`](crate::ChargePump).
    ChargePump = 0x8D,
    /// Segment re-map (`A0h`/`A1h`). Command word, see
    /// [`SegmentRemap`](crate::SegmentRemap).
    SegmentRemap = 0xA0,
    /// Vertical scroll area (`A3h`). Two parameters, see
    /// [`VerticalScrollArea`](crate::VerticalScrollArea).
    VerticalScrollArea = 0xA3,
    /// Entire display on (`A4h`/`A5h`). Command word, see
    /// [`EntireDisplayOn`](crate::EntireDisplayOn).
    EntireDisplayOn = 0xA4,
    /// Normal or inverse display (`A6h`/`A7h`). Command word, see
    /// [`Inverse`](crate::Inverse).
    Inverse = 0xA6,
    /// Multiplex ratio (`A8h`). One parameter, see
    /// [`MultiplexRatio`](crate::MultiplexRatio).
    MultiplexRatio = 0xA8,
    /// Display off or on (`AEh`/`AFh`). Command word, see
    /// [`DisplayOn`](crate::DisplayOn).
    DisplayOn = 0xAE,
    /// Page start address for page addressing mode (`B0h`–`B7h`). Command word, see
    /// [`PageStart`](crate::PageStart).
    PageStart = 0xB0,
    /// COM output scan direction (`C0h`/`C8h`). Command word, see
    /// [`ComScanReversed`](crate::ComScanReversed).
    ComScanDirection = 0xC0,
    /// Display offset (`D3h`). One parameter, see
    /// [`DisplayOffset`](crate::DisplayOffset).
    DisplayOffset = 0xD3,
    /// Display clock divide ratio and oscillator frequency (`D5h`). One parameter, see
    /// [`ClockDivide`](crate::ClockDivide).
    ClockDivide = 0xD5,
    /// Pre-charge period (`D9h`). One parameter, see [`Precharge`](crate::Precharge).
    Precharge = 0xD9,
    /// COM pins hardware configuration (`DAh`). One parameter, see
    /// [`ComPins`](crate::ComPins).
    ComPins = 0xDA,
    /// `V_COMH` deselect level (`DBh`). One parameter, see
    /// [`VcomhLevel`](crate::VcomhLevel).
    VcomhLevel = 0xDB,
    /// No operation (`E3h`).
    Nop = 0xE3,
}

impl Opcode {
    /// The code byte; for command words, the base with all parameter bits clear.
    #[must_use]
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless repr(u8) enum: the cast reads the discriminant without loss"
    )]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The number of parameter bytes that follow the opcode byte, from the datasheet's
    /// command table. Command words have none: their parameter is in the opcode byte.
    #[must_use]
    pub const fn parameter_count(self) -> usize {
        match self {
            Self::ScrollRight | Self::ScrollLeft => 6,
            Self::ScrollVerticalRight | Self::ScrollVerticalLeft => 5,
            Self::ColumnAddress | Self::PageAddress | Self::VerticalScrollArea => 2,
            Self::AddressingMode
            | Self::Contrast
            | Self::ChargePump
            | Self::MultiplexRatio
            | Self::DisplayOffset
            | Self::ClockDivide
            | Self::Precharge
            | Self::ComPins
            | Self::VcomhLevel => 1,
            Self::LowerColumn
            | Self::HigherColumn
            | Self::DeactivateScroll
            | Self::ActivateScroll
            | Self::StartLine
            | Self::SegmentRemap
            | Self::EntireDisplayOn
            | Self::Inverse
            | Self::DisplayOn
            | Self::PageStart
            | Self::ComScanDirection
            | Self::Nop => 0,
        }
    }

    /// Decodes a command byte into its opcode, matching command words by their base.
    /// Returns `None` for bytes that are no documented command.
    #[must_use]
    pub const fn decode(byte: u8) -> Option<Self> {
        let opcode = match byte {
            0x00..=0x0F => Self::LowerColumn,
            0x10..=0x1F => Self::HigherColumn,
            0x20 => Self::AddressingMode,
            0x21 => Self::ColumnAddress,
            0x22 => Self::PageAddress,
            0x26 => Self::ScrollRight,
            0x27 => Self::ScrollLeft,
            0x29 => Self::ScrollVerticalRight,
            0x2A => Self::ScrollVerticalLeft,
            0x2E => Self::DeactivateScroll,
            0x2F => Self::ActivateScroll,
            0x40..=0x7F => Self::StartLine,
            0x81 => Self::Contrast,
            0x8D => Self::ChargePump,
            0xA0 | 0xA1 => Self::SegmentRemap,
            0xA3 => Self::VerticalScrollArea,
            0xA4 | 0xA5 => Self::EntireDisplayOn,
            0xA6 | 0xA7 => Self::Inverse,
            0xA8 => Self::MultiplexRatio,
            0xAE | 0xAF => Self::DisplayOn,
            0xB0..=0xB7 => Self::PageStart,
            0xC0 | 0xC8 => Self::ComScanDirection,
            0xD3 => Self::DisplayOffset,
            0xD5 => Self::ClockDivide,
            0xD9 => Self::Precharge,
            0xDA => Self::ComPins,
            0xDB => Self::VcomhLevel,
            0xE3 => Self::Nop,
            _ => return None,
        };
        Some(opcode)
    }
}

impl From<Opcode> for u8 {
    fn from(opcode: Opcode) -> Self {
        opcode.code()
    }
}

#[cfg(test)]
mod tests {
    use super::Opcode;

    /// Every opcode decodes from its own code byte.
    #[test]
    fn codes_decode_to_themselves() {
        for byte in 0..=u8::MAX {
            if let Some(opcode) = Opcode::decode(byte) {
                assert_eq!(
                    Opcode::decode(opcode.code()),
                    Some(opcode),
                    "base of {byte:#04x}"
                );
            }
        }
    }
}
