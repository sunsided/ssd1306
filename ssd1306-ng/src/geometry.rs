//! Panel sizes, rotation, and the areas the driver writes.

use ssd1306_commands::{ComPins, MultiplexRatio};

/// The panel size of the module.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Size {
    /// 128×64 pixels, 8 pages. The common 0.96" and 1.3" modules.
    #[default]
    Display128x64,
    /// 128×32 pixels, 4 pages. The common 0.91" modules.
    Display128x32,
}

impl Size {
    /// The width in pixels: 128.
    #[must_use]
    pub const fn width(self) -> u8 {
        128
    }

    /// The height in pixels.
    #[must_use]
    pub const fn height(self) -> u8 {
        match self {
            Self::Display128x64 => 64,
            Self::Display128x32 => 32,
        }
    }

    /// The number of 8-row pages.
    #[must_use]
    pub const fn pages(self) -> u8 {
        self.height() >> 3_u32
    }

    /// The multiplex ratio: one COM line per row.
    #[must_use]
    pub const fn multiplex(self) -> MultiplexRatio {
        MultiplexRatio::clamped(self.height())
    }

    /// The COM pin configuration that these modules are wired for.
    #[must_use]
    pub const fn com_pins(self) -> ComPins {
        ComPins {
            alternative: matches!(self, Self::Display128x64),
            left_right_remap: false,
        }
    }
}

/// The orientation of the image on the panel.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Rotation {
    /// Column 0 on the left, page 0 on top, for modules with the flex cable at the
    /// bottom. Sets segment re-map and the reversed COM scan.
    #[default]
    Normal,
    /// Rotated by 180°.
    UpsideDown,
}

impl Rotation {
    /// The segment re-map and COM scan reversal flags of the rotation.
    #[must_use]
    pub const fn flags(self) -> (bool, bool) {
        match self {
            Self::Normal => (true, true),
            Self::UpsideDown => (false, false),
        }
    }
}

/// A rectangle of whole pages: columns `column..column + width`, pages
/// `page..page + pages`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) struct Area {
    /// The first column.
    pub(crate) column: u8,
    /// The first page.
    pub(crate) page: u8,
    /// The last column, inclusive.
    pub(crate) last_column: u8,
    /// The last page, inclusive.
    pub(crate) last_page: u8,
}

impl Area {
    /// The area of `width` columns from `column` and `len / width` pages from `page`, for
    /// `len` data bytes. Checks the area against `size`.
    pub(crate) fn for_data(
        size: Size,
        column: u8,
        page: u8,
        width: u8,
        len: usize,
    ) -> Result<Self, AreaError> {
        let width_usize = usize::from(width);
        if width == 0 || len == 0 || len.checked_rem(width_usize) != Some(0) {
            return Err(AreaError::Length);
        }

        let pages = len
            .checked_div(width_usize)
            .and_then(|pages| u8::try_from(pages).ok())
            .ok_or(AreaError::Bounds)?;
        let last_column = last(column, width, size.width()).ok_or(AreaError::Bounds)?;
        let last_page = last(page, pages, size.pages()).ok_or(AreaError::Bounds)?;

        Ok(Self {
            column,
            page,
            last_column,
            last_page,
        })
    }

    /// The whole display of `size`.
    pub(crate) const fn full(size: Size) -> Self {
        Self {
            column: 0,
            page: 0,
            last_column: size.width().saturating_sub(1),
            last_page: size.pages().saturating_sub(1),
        }
    }

    /// The number of GDDRAM bytes in the area.
    pub(crate) fn len(self) -> usize {
        let columns = usize::from(self.last_column.saturating_sub(self.column)).saturating_add(1);
        let pages = usize::from(self.last_page.saturating_sub(self.page)).saturating_add(1);
        columns.saturating_mul(pages)
    }
}

/// Why an area was rejected.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum AreaError {
    /// Empty, or not whole rows of the width.
    Length,
    /// Not within the display.
    Bounds,
}

/// The last of `count` addresses from `start`, or `None` if they do not end within
/// `limit` addresses or `count` is 0.
const fn last(start: u8, count: u8, limit: u8) -> Option<u8> {
    match start.checked_add(count) {
        Some(end) if count > 0 && end <= limit => end.checked_sub(1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Areas inside the display pass; areas reaching past it fail.
    #[test]
    fn areas_are_checked() {
        let size = Size::Display128x32;
        let area = Area::for_data(size, 120, 2, 8, 16).unwrap();
        assert_eq!((area.last_column, area.last_page), (127, 3));
        assert_eq!(area.len(), 16);
        assert_eq!(Area::for_data(size, 121, 0, 8, 8), Err(AreaError::Bounds));
        assert_eq!(Area::for_data(size, 0, 3, 8, 16), Err(AreaError::Bounds));
        assert_eq!(Area::for_data(size, 0, 0, 8, 12), Err(AreaError::Length));
        assert_eq!(Area::for_data(size, 0, 0, 0, 0), Err(AreaError::Length));
        assert_eq!(Area::full(Size::Display128x64).len(), 1024);
    }
}
