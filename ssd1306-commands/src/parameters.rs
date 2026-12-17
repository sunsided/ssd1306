//! Commands with parameter bytes after the opcode.
//!
//! Each type implements [`hardware_commands::Command`] with its opcode, and [`ToBits`] with
//! its parameter bytes, so a driver sends any of them the same way.

use hardware_commands::ToBits;

/// Implements [`hardware_commands::Command`] for a parameter type with the code of an
/// [`Opcode`](crate::Opcode) variant.
macro_rules! opcode {
    ($ty:ty => $command:ident) => {
        impl hardware_commands::Command for $ty {
            type Opcode = u8;
            const OPCODE: u8 = crate::Opcode::$command.code();
        }
    };
}

/// Implements [`ToBits`] with `N` parameter bytes from a `const fn bytes(&self)`.
macro_rules! parameter_bytes {
    ($ty:ty, $n:literal) => {
        impl ToBits for $ty {
            type Target = [u8; $n];

            fn to_bits(&self) -> [u8; $n] {
                self.bytes()
            }
        }
    };
}

/// Contrast (`81h`): the segment output current, `0` to `255`. Higher is brighter.
/// Default after reset: `7Fh`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Contrast(pub u8);

impl Contrast {
    /// The parameter byte.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        [self.0]
    }
}

opcode!(Contrast => Contrast);
parameter_bytes!(Contrast, 1);

/// Memory addressing mode (`20h`): how the GDDRAM pointer advances after each data byte.
/// Default after reset: [`Page`](Self::Page).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum AddressingMode {
    /// Column by column within the column window, then to the next page of the page
    /// window, then back to the start of both windows.
    Horizontal,
    /// Page by page within the page window, then to the next column of the column
    /// window, then back to the start of both windows.
    Vertical,
    /// Column by column within the page set by [`PageStart`](crate::PageStart); the
    /// column wraps to 0 after 127 and the page stays.
    #[default]
    Page,
}

impl AddressingMode {
    /// The parameter byte.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        match self {
            Self::Horizontal => [0x00],
            Self::Vertical => [0x01],
            Self::Page => [0x02],
        }
    }

    /// Decodes the parameter byte; bits 7 to 2 are ignored. Returns `None` for the
    /// invalid value `0b11`.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte & 0x03 {
            0x00 => Some(Self::Horizontal),
            0x01 => Some(Self::Vertical),
            0x02 => Some(Self::Page),
            _ => None,
        }
    }
}

opcode!(AddressingMode => AddressingMode);
parameter_bytes!(AddressingMode, 1);

/// Column address window (`21h`) for horizontal and vertical addressing mode: the
/// inclusive start and end column, `0` to `127`. Bit 7 of each is dropped. Default after
/// reset: `0` to `127`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ColumnAddress {
    /// The first column of the window.
    pub start: u8,
    /// The last column of the window, inclusive.
    pub end: u8,
}

impl ColumnAddress {
    /// The two parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 2] {
        [self.start & 0x7F, self.end & 0x7F]
    }
}

opcode!(ColumnAddress => ColumnAddress);
parameter_bytes!(ColumnAddress, 2);

/// Page address window (`22h`) for horizontal and vertical addressing mode: the inclusive
/// start and end page, `0` to `7`. Bits 7 to 3 of each are dropped. Default after reset:
/// `0` to `7`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PageAddress {
    /// The first page of the window.
    pub start: u8,
    /// The last page of the window, inclusive.
    pub end: u8,
}

impl PageAddress {
    /// The two parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 2] {
        [self.start & 0x07, self.end & 0x07]
    }
}

opcode!(PageAddress => PageAddress);
parameter_bytes!(PageAddress, 2);

/// Multiplex ratio (`A8h`): the number of active COM lines, `16` to `64`. Set it to the
/// panel height. Default after reset: `64`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MultiplexRatio {
    /// The number of rows, `16..=64`.
    rows: u8,
}

impl MultiplexRatio {
    /// The ratio for `rows` rows, or `None` outside `16..=64`.
    #[must_use]
    pub const fn new(rows: u8) -> Option<Self> {
        if rows >= 16 && rows <= 64 {
            Some(Self { rows })
        } else {
            None
        }
    }

    /// The ratio for `rows` rows, clamped to `16..=64`.
    #[must_use]
    pub const fn clamped(rows: u8) -> Self {
        let rows = if rows < 16 {
            16
        } else if rows > 64 {
            64
        } else {
            rows
        };
        Self { rows }
    }

    /// The number of rows.
    #[must_use]
    pub const fn rows(&self) -> u8 {
        self.rows
    }

    /// The parameter byte: the number of rows minus one.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        [self.rows.saturating_sub(1)]
    }
}

opcode!(MultiplexRatio => MultiplexRatio);
parameter_bytes!(MultiplexRatio, 1);

/// Display offset (`D3h`): the vertical shift of the COM lines, `0` to `63`. Bits 7 and 6
/// are dropped. Default after reset: `0`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DisplayOffset(pub u8);

impl DisplayOffset {
    /// The parameter byte.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        [self.0 & 0x3F]
    }
}

opcode!(DisplayOffset => DisplayOffset);
parameter_bytes!(DisplayOffset, 1);

/// Display clock (`D5h`): the divide ratio of the display clock, and the oscillator
/// frequency setting. Default after reset: ratio 1, frequency 8 (`80h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ClockDivide {
    /// The divide ratio, `1..=16`.
    divide_ratio: u8,
    /// The oscillator frequency setting, `0..=15`. Higher is faster.
    oscillator: u8,
}

impl ClockDivide {
    /// The setting for `divide_ratio` (`1..=16`) and `oscillator` (`0..=15`), or `None`
    /// outside these ranges.
    #[must_use]
    pub const fn new(divide_ratio: u8, oscillator: u8) -> Option<Self> {
        if divide_ratio >= 1 && divide_ratio <= 16 && oscillator <= 15 {
            Some(Self {
                divide_ratio,
                oscillator,
            })
        } else {
            None
        }
    }

    /// The parameter byte: the frequency in bits 7 to 4, the ratio minus one in bits 3
    /// to 0.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        [self.oscillator << 4_u32 | self.divide_ratio.saturating_sub(1)]
    }
}

impl Default for ClockDivide {
    fn default() -> Self {
        Self {
            divide_ratio: 1,
            oscillator: 8,
        }
    }
}

opcode!(ClockDivide => ClockDivide);
parameter_bytes!(ClockDivide, 1);

/// Pre-charge period (`D9h`): the length of the two pre-charge phases, in display clocks.
/// Default after reset: 2 and 2 (`22h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Precharge {
    /// Phase 1, `1..=15` clocks.
    phase1: u8,
    /// Phase 2, `1..=15` clocks.
    phase2: u8,
}

impl Precharge {
    /// The periods for `phase1` and `phase2` (`1..=15` clocks each), or `None` outside
    /// this range.
    #[must_use]
    pub const fn new(phase1: u8, phase2: u8) -> Option<Self> {
        if phase1 >= 1 && phase1 <= 15 && phase2 >= 1 && phase2 <= 15 {
            Some(Self { phase1, phase2 })
        } else {
            None
        }
    }

    /// The parameter byte: phase 2 in bits 7 to 4, phase 1 in bits 3 to 0.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        [self.phase2 << 4_u32 | self.phase1]
    }
}

impl Default for Precharge {
    fn default() -> Self {
        Self {
            phase1: 2,
            phase2: 2,
        }
    }
}

opcode!(Precharge => Precharge);
parameter_bytes!(Precharge, 1);

/// COM pins hardware configuration (`DAh`): how the COM lines connect to the panel rows.
/// Depends on the module wiring. Default after reset: alternative, no remap (`12h`).
///
/// 128×64 modules use `alternative: true`; 128×32 modules use `alternative: false`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ComPins {
    /// Alternative (interleaved) COM pin configuration, instead of sequential.
    pub alternative: bool,
    /// Left/right remap of the COM pins.
    pub left_right_remap: bool,
}

impl ComPins {
    /// The parameter byte.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        let alternative = if self.alternative { 0x10 } else { 0x00 };
        let remap = if self.left_right_remap { 0x20 } else { 0x00 };
        [0x02 | alternative | remap]
    }
}

opcode!(ComPins => ComPins);
parameter_bytes!(ComPins, 1);

/// `V_COMH` deselect level (`DBh`), as a fraction of `V_CC`. Default after reset:
/// [`Vcc077`](Self::Vcc077).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum VcomhLevel {
    /// About 0.65 × `V_CC`.
    Vcc065,
    /// About 0.77 × `V_CC`.
    #[default]
    Vcc077,
    /// About 0.83 × `V_CC`.
    Vcc083,
}

impl VcomhLevel {
    /// The parameter byte.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        match self {
            Self::Vcc065 => [0x00],
            Self::Vcc077 => [0x20],
            Self::Vcc083 => [0x30],
        }
    }
}

opcode!(VcomhLevel => VcomhLevel);
parameter_bytes!(VcomhLevel, 1);

/// Charge pump (`8Dh`): generates the panel voltage from `V_BAT`. Turn it on for
/// modules without an external `V_CC` supply, which is most modules. It takes effect
/// with the next display on. Default after reset: off.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ChargePump(pub bool);

impl ChargePump {
    /// The parameter byte: `14h` on, `10h` off.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 1] {
        if self.0 { [0x14] } else { [0x10] }
    }
}

opcode!(ChargePump => ChargePump);
parameter_bytes!(ChargePump, 1);

/// The time between scroll steps, in frames.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ScrollInterval {
    /// 2 frames.
    Frames2,
    /// 3 frames.
    Frames3,
    /// 4 frames.
    Frames4,
    /// 5 frames.
    #[default]
    Frames5,
    /// 25 frames.
    Frames25,
    /// 64 frames.
    Frames64,
    /// 128 frames.
    Frames128,
    /// 256 frames.
    Frames256,
}

impl ScrollInterval {
    /// The 3-bit parameter value.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Frames5 => 0b000,
            Self::Frames64 => 0b001,
            Self::Frames128 => 0b010,
            Self::Frames256 => 0b011,
            Self::Frames3 => 0b100,
            Self::Frames4 => 0b101,
            Self::Frames25 => 0b110,
            Self::Frames2 => 0b111,
        }
    }

    /// The number of frames between scroll steps.
    #[must_use]
    pub const fn frames(self) -> u16 {
        match self {
            Self::Frames2 => 2,
            Self::Frames3 => 3,
            Self::Frames4 => 4,
            Self::Frames5 => 5,
            Self::Frames25 => 25,
            Self::Frames64 => 64,
            Self::Frames128 => 128,
            Self::Frames256 => 256,
        }
    }

    /// Decodes the 3-bit parameter value; bits 7 to 3 are ignored.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code & 0b111 {
            0b000 => Self::Frames5,
            0b001 => Self::Frames64,
            0b010 => Self::Frames128,
            0b011 => Self::Frames256,
            0b100 => Self::Frames3,
            0b101 => Self::Frames4,
            0b110 => Self::Frames25,
            _ => Self::Frames2,
        }
    }
}

/// The pages and speed of a horizontal scroll. Pages are `0` to `7`; bits 7 to 3 are
/// dropped. `end_page` must not be less than `start_page`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct HorizontalScroll {
    /// The first page that scrolls.
    pub start_page: u8,
    /// The time between scroll steps.
    pub interval: ScrollInterval,
    /// The last page that scrolls, inclusive.
    pub end_page: u8,
}

impl HorizontalScroll {
    /// The six parameter bytes, with the two dummy bytes the datasheet requires.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 6] {
        [
            0x00,
            self.start_page & 0x07,
            self.interval.code(),
            self.end_page & 0x07,
            0x00,
            0xFF,
        ]
    }
}

/// Right horizontal scroll setup (`26h`). Start it with
/// [`ActivateScroll`](crate::Opcode::ActivateScroll).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScrollRight(pub HorizontalScroll);

impl ScrollRight {
    /// The six parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 6] {
        self.0.bytes()
    }
}

opcode!(ScrollRight => ScrollRight);
parameter_bytes!(ScrollRight, 6);

/// Left horizontal scroll setup (`27h`). Start it with
/// [`ActivateScroll`](crate::Opcode::ActivateScroll).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScrollLeft(pub HorizontalScroll);

impl ScrollLeft {
    /// The six parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 6] {
        self.0.bytes()
    }
}

opcode!(ScrollLeft => ScrollLeft);
parameter_bytes!(ScrollLeft, 6);

/// The pages, speed and vertical step of a combined vertical and horizontal scroll.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DiagonalScroll {
    /// The pages and speed of the horizontal part.
    pub horizontal: HorizontalScroll,
    /// Rows the content moves up per step, `0` to `63`. Bits 7 and 6 are dropped.
    pub vertical_offset: u8,
}

impl DiagonalScroll {
    /// The five parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 5] {
        let [dummy, start, interval, end, _, _] = self.horizontal.bytes();
        [dummy, start, interval, end, self.vertical_offset & 0x3F]
    }
}

/// Vertical and right horizontal scroll setup (`29h`). The vertical part scrolls the
/// [`VerticalScrollArea`]. Start it with [`ActivateScroll`](crate::Opcode::ActivateScroll).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScrollVerticalRight(pub DiagonalScroll);

impl ScrollVerticalRight {
    /// The five parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 5] {
        self.0.bytes()
    }
}

opcode!(ScrollVerticalRight => ScrollVerticalRight);
parameter_bytes!(ScrollVerticalRight, 5);

/// Vertical and left horizontal scroll setup (`2Ah`). The vertical part scrolls the
/// [`VerticalScrollArea`]. Start it with [`ActivateScroll`](crate::Opcode::ActivateScroll).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScrollVerticalLeft(pub DiagonalScroll);

impl ScrollVerticalLeft {
    /// The five parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 5] {
        self.0.bytes()
    }
}

opcode!(ScrollVerticalLeft => ScrollVerticalLeft);
parameter_bytes!(ScrollVerticalLeft, 5);

/// Vertical scroll area (`A3h`): rows at the top that stay fixed, and the rows below them
/// that scroll. Default after reset: 0 fixed rows, 64 scrolling rows.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct VerticalScrollArea {
    /// Fixed rows at the top, `0` to `63`. Bits 7 and 6 are dropped.
    pub fixed_rows: u8,
    /// Scrolling rows below the fixed rows, `0` to `127`. Bit 7 is dropped.
    pub scroll_rows: u8,
}

impl VerticalScrollArea {
    /// The two parameter bytes.
    #[must_use]
    pub const fn bytes(&self) -> [u8; 2] {
        [self.fixed_rows & 0x3F, self.scroll_rows & 0x7F]
    }
}

opcode!(VerticalScrollArea => VerticalScrollArea);
parameter_bytes!(VerticalScrollArea, 2);

#[cfg(test)]
mod tests {
    use super::*;

    /// The interval code round-trips for all eight intervals.
    #[test]
    fn scroll_interval_codes_round_trip() {
        for code in 0..8 {
            assert_eq!(ScrollInterval::from_code(code).code(), code, "code {code}");
        }
    }

    /// Out-of-range settings are rejected; the bounds are accepted.
    #[test]
    fn ranges_are_checked() {
        assert!(MultiplexRatio::new(15).is_none(), "below 16 rows");
        assert_eq!(MultiplexRatio::new(64).map(|m| m.bytes()), Some([63]));
        assert!(ClockDivide::new(0, 0).is_none(), "ratio 0");
        assert_eq!(ClockDivide::new(16, 15).map(|c| c.bytes()), Some([0xFF]));
        assert!(Precharge::new(1, 16).is_none(), "phase 2 above 15");
        assert_eq!(ClockDivide::default().bytes(), [0x80]);
        assert_eq!(Precharge::default().bytes(), [0x22]);
    }
}
