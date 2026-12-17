//! Command words: the parameter sits in the low bits of the opcode byte.
//!
//! Each type implements [`hardware_commands::Command`] with the base code of its opcode,
//! and [`ToBits`] with the parameter bits; [`word`](crate::word) combines both.

use hardware_commands::ToBits;

/// Defines a command word on a `bool`: the opcode base, plus `bit` when `true`.
macro_rules! flag_word {
    ($(#[$doc:meta])* $name:ident => $opcode:ident, $bit:literal) => {
        $(#[$doc])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $name(pub bool);

        impl hardware_commands::Command for $name {
            type Opcode = u8;
            const OPCODE: u8 = crate::Opcode::$opcode.code();
        }

        impl ToBits for $name {
            type Target = u8;

            fn to_bits(&self) -> u8 {
                if self.0 { $bit } else { 0 }
            }
        }
    };
}

/// Defines a command word on a number: the opcode base, plus the number masked to `mask`.
macro_rules! number_word {
    ($(#[$doc:meta])* $name:ident => $opcode:ident, $mask:literal) => {
        $(#[$doc])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $name(u8);

        impl $name {
            #[doc = concat!("The command for `value`; bits outside `", stringify!($mask), "` are dropped.")]
            #[must_use]
            pub const fn new(value: u8) -> Self {
                Self(value & $mask)
            }

            /// The value, within the mask.
            #[must_use]
            pub const fn value(self) -> u8 {
                self.0
            }
        }

        impl hardware_commands::Command for $name {
            type Opcode = u8;
            const OPCODE: u8 = crate::Opcode::$opcode.code();
        }

        impl ToBits for $name {
            type Target = u8;

            fn to_bits(&self) -> u8 {
                self.0
            }
        }
    };
}

flag_word!(
    /// Display on (`AFh`) or off (`AEh`). Off is sleep mode: the GDDRAM is kept. Default
    /// after reset: off.
    DisplayOn => DisplayOn, 0x01
);

flag_word!(
    /// Inverse display (`A7h`): a set GDDRAM bit turns its pixel off. Normal (`A6h`) when
    /// `false`. Default after reset: normal.
    Inverse => Inverse, 0x01
);

flag_word!(
    /// Entire display on (`A5h`): all pixels on, ignoring the GDDRAM. Show the GDDRAM
    /// (`A4h`) when `false`. Default after reset: show the GDDRAM.
    EntireDisplayOn => EntireDisplayOn, 0x01
);

flag_word!(
    /// Segment re-map (`A1h`): column 127 drives segment 0, mirroring the display
    /// horizontally. Column 0 drives segment 0 (`A0h`) when `false`. Affects only data
    /// written afterwards. Default after reset: `false`.
    SegmentRemap => SegmentRemap, 0x01
);

flag_word!(
    /// COM output scan direction (`C8h`): scans from COM63 to COM0, mirroring the display
    /// vertically. Scans from COM0 (`C0h`) when `false`. Takes effect at once. Default
    /// after reset: `false`.
    ComScanReversed => ComScanDirection, 0x08
);

number_word!(
    /// Display start line (`40h`–`7Fh`): the GDDRAM row shown on the top COM line,
    /// `0` to `63`. Default after reset: `0`.
    StartLine => StartLine, 0x3F
);

number_word!(
    /// Page start address (`B0h`–`B7h`) for page addressing mode, `0` to `7`.
    PageStart => PageStart, 0x07
);

number_word!(
    /// Lower nibble of the column start address (`00h`–`0Fh`) for page addressing mode.
    LowerColumn => LowerColumn, 0x0F
);

number_word!(
    /// Higher nibble of the column start address (`10h`–`1Fh`) for page addressing mode.
    HigherColumn => HigherColumn, 0x0F
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::word;

    /// Command words land on the datasheet codes.
    #[test]
    fn words_match_the_datasheet() {
        assert_eq!(word(&DisplayOn(true)), 0xAF);
        assert_eq!(word(&DisplayOn(false)), 0xAE);
        assert_eq!(word(&Inverse(true)), 0xA7);
        assert_eq!(word(&EntireDisplayOn(false)), 0xA4);
        assert_eq!(word(&SegmentRemap(true)), 0xA1);
        assert_eq!(word(&ComScanReversed(true)), 0xC8);
        assert_eq!(word(&StartLine::new(63)), 0x7F);
        assert_eq!(word(&StartLine::new(64)), 0x40);
        assert_eq!(word(&PageStart::new(7)), 0xB7);
        assert_eq!(word(&LowerColumn::new(0x1F)), 0x0F);
        assert_eq!(word(&HigherColumn::new(0x07)), 0x17);
    }
}
