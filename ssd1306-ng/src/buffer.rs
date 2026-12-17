//! An optional frame buffer in the GDDRAM layout, for drawing with `embedded-graphics`.
//!
//! The driver writes the GDDRAM directly ([`Ssd1306::draw`](crate::Ssd1306::draw)), so a
//! buffer is never required. A full 128×64 buffer takes 1 KiB, half the RAM of an
//! ATmega328P; a one-page band takes 128 bytes and draws the screen in eight passes.

/// A monochrome frame buffer of `WIDTH` columns and `PAGES` pages of 8 rows, in the GDDRAM
/// layout: one byte per column of a page, least significant bit on top.
///
/// With the `embedded-graphics` feature it is a `DrawTarget` for `BinaryColor`. Draw into
/// it, then send it with [`Ssd1306::flush`](crate::Ssd1306::flush).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer<const WIDTH: usize, const PAGES: usize> {
    /// The pages, top to bottom.
    pages: [[u8; WIDTH]; PAGES],
}

/// A buffer for a whole 128×64 display: 1024 bytes.
pub type FullBuffer = Buffer<128, 8>;

/// A buffer for one 128×8 band: 128 bytes.
pub type PageBuffer = Buffer<128, 1>;

impl<const WIDTH: usize, const PAGES: usize> Default for Buffer<WIDTH, PAGES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const WIDTH: usize, const PAGES: usize> Buffer<WIDTH, PAGES> {
    /// A buffer with all pixels off.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pages: [[0; WIDTH]; PAGES],
        }
    }

    /// Sets all pixels to `on`.
    pub fn clear(&mut self, on: bool) {
        let byte = if on { 0xFF } else { 0x00 };
        for page in &mut self.pages {
            page.fill(byte);
        }
    }

    /// Sets the pixel at column `x` and row `y`. Returns `false`, and changes nothing, if
    /// the pixel lies outside the buffer.
    pub fn set_pixel(&mut self, x: usize, y: usize, on: bool) -> bool {
        let mask = row_mask(y);
        let Some(byte) = self.pages.get_mut(y >> 3_u32).and_then(|p| p.get_mut(x)) else {
            return false;
        };

        if on {
            *byte |= mask;
        } else {
            *byte &= !mask;
        }
        true
    }

    /// The pixel at column `x` and row `y`, or `None` outside the buffer.
    #[must_use]
    pub fn pixel(&self, x: usize, y: usize) -> Option<bool> {
        let byte = self.pages.get(y >> 3_u32)?.get(x)?;
        Some(byte & row_mask(y) != 0)
    }

    /// The GDDRAM bytes, page by page: the order of horizontal addressing mode.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        self.pages.as_flattened()
    }

    /// The GDDRAM bytes, page by page, to fill from your own renderer.
    pub fn data_mut(&mut self) -> &mut [u8] {
        self.pages.as_flattened_mut()
    }
}

/// The bit of row `y` within its page byte.
fn row_mask(y: usize) -> u8 {
    let bit = u32::try_from(y & 7).unwrap_or(0);
    1_u8.wrapping_shl(bit)
}

#[cfg(feature = "embedded-graphics")]
mod graphics {
    //! The `embedded-graphics` draw target.

    use super::Buffer;
    use core::convert::Infallible;
    use embedded_graphics_core::Pixel;
    use embedded_graphics_core::draw_target::DrawTarget;
    use embedded_graphics_core::geometry::{OriginDimensions, Size};
    use embedded_graphics_core::pixelcolor::BinaryColor;

    impl<const WIDTH: usize, const PAGES: usize> OriginDimensions for Buffer<WIDTH, PAGES> {
        fn size(&self) -> Size {
            let width = u32::try_from(WIDTH).unwrap_or(u32::MAX);
            let height = u32::try_from(PAGES).unwrap_or(u32::MAX).saturating_mul(8);
            Size::new(width, height)
        }
    }

    impl<const WIDTH: usize, const PAGES: usize> DrawTarget for Buffer<WIDTH, PAGES> {
        type Color = BinaryColor;
        type Error = Infallible;

        /// Sets the pixels that lie within the buffer and skips the others.
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            for Pixel(point, color) in pixels {
                if let (Ok(x), Ok(y)) = (usize::try_from(point.x), usize::try_from(point.y)) {
                    self.set_pixel(x, y, color.is_on());
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixels land on their bit, and pixels outside are refused.
    #[test]
    fn pixels_map_to_the_gddram_layout() {
        let mut buffer = Buffer::<4, 2>::new();
        assert!(buffer.set_pixel(1, 9, true), "inside");
        assert!(!buffer.set_pixel(4, 0, true), "right of the buffer");
        assert!(!buffer.set_pixel(0, 16, true), "below the buffer");

        assert_eq!(buffer.data(), &[0, 0, 0, 0, 0, 0b10, 0, 0]);
        assert_eq!(buffer.pixel(1, 9), Some(true));
        assert_eq!(buffer.pixel(1, 8), Some(false));
        assert_eq!(buffer.pixel(9, 9), None);
    }
}
