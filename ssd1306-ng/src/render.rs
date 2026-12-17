//! Rendering in 8-row bands, without a frame buffer, and with unchanged pages skipped.
//!
//! [`Ssd1306::render`](crate::Ssd1306::render) asks the scene to draw itself once per page,
//! into one 128-byte [`Band`]. Each band then goes to the display. A [`Renderer`] keeps a
//! checksum of each page that it sent, and does not send a page again while its checksum
//! stays the same. On I²C, the transfer is most of the frame time, so a scene that changes
//! in few pages renders much faster.
//!
//! ```mermaid
//! flowchart LR
//!     clear[clear band] --> draw["scene(band of page p)"]
//!     draw --> sum[checksum]
//!     sum -- changed --> send[send page p]
//!     sum -- same --> next[next page]
//!     send --> next
//!     next -- "p < pages" --> clear
//! ```

use core::ops::Range;

/// The number of columns of a band: the panel width.
const BAND_WIDTH: usize = 128;

/// The largest number of pages of a panel.
const MAX_PAGES: usize = 8;

/// The rows of one page.
const PAGE_ROWS: i16 = 8;

/// One page of the screen: 128 columns of 8 rows, in screen coordinates.
///
/// [`Ssd1306::render`](crate::Ssd1306::render) gives the scene one band per page. The
/// scene draws in screen coordinates; the band keeps the pixels in its rows and drops all
/// others. Use [`touches`](Self::touches) to skip work for objects in other pages. With the
/// `embedded-graphics` feature, a band is a `DrawTarget` for `BinaryColor` the size of the
/// screen.
#[derive(Debug)]
pub struct Band<'a> {
    /// The GDDRAM bytes of the page: one byte per column, least significant bit on top.
    pixels: &'a mut [u8; BAND_WIDTH],
    /// The page, `0` to `7`.
    page: u8,
    /// The panel height in pixels.
    height: u8,
}

impl Band<'_> {
    /// The page of the band: it shows rows `8 * page` to `8 * page + 7`.
    #[must_use]
    pub fn page(&self) -> u8 {
        self.page
    }

    /// The height of the screen in pixels: 64 or 32.
    #[must_use]
    pub fn screen_height(&self) -> u8 {
        self.height
    }

    /// The screen row of the top edge of the band.
    #[must_use]
    pub fn top(&self) -> i16 {
        i16::from(self.page).saturating_mul(PAGE_ROWS)
    }

    /// Whether any of the rows `y` to `y + height - 1` lies in the band.
    #[must_use]
    pub fn touches(&self, y: i16, height: i16) -> bool {
        self.rows(y, height).is_some()
    }

    /// Sets the pixel at column `x` and row `y` of the screen. Pixels outside the band
    /// change nothing.
    pub fn set_pixel(&mut self, x: i16, y: i16, on: bool) {
        self.fill_rect(x, y, 1, 1, on);
    }

    /// Sets the pixels of the rectangle at column `x` and row `y` of the screen, `width`
    /// columns wide and `height` rows high. The part outside the band changes nothing.
    pub fn fill_rect(&mut self, x: i16, y: i16, width: i16, height: i16, on: bool) {
        let (Some(rows), Some(columns)) = (self.rows(y, height), columns(x, width)) else {
            return;
        };
        let Some(bytes) = self.pixels.get_mut(columns) else {
            return;
        };

        let mask = row_mask(rows);
        for byte in bytes {
            if on {
                *byte |= mask;
            } else {
                *byte &= !mask;
            }
        }
    }

    /// The GDDRAM bytes of the page, to fill from your own renderer: one byte per column,
    /// least significant bit on the top row of the band.
    pub fn data_mut(&mut self) -> &mut [u8; BAND_WIDTH] {
        self.pixels
    }

    /// The rows of the band, `0` to `8`, that the screen rows `y` to `y + height - 1`
    /// cover, or `None` if they miss the band.
    fn rows(&self, y: i16, height: i16) -> Option<Range<i16>> {
        let top = self.top();
        let start = y.saturating_sub(top).max(0);
        let end = y.saturating_add(height).saturating_sub(top).min(PAGE_ROWS);

        (start < end).then_some(start..end)
    }
}

/// The columns, `0` to `128`, that the screen columns `x` to `x + width - 1` cover, or
/// `None` if they miss the screen.
fn columns(x: i16, width: i16) -> Option<Range<usize>> {
    let start = usize::try_from(x.max(0)).ok()?;
    let end = usize::try_from(x.saturating_add(width).max(0))
        .ok()?
        .min(BAND_WIDTH);

    (start < end).then_some(start..end)
}

/// The bit mask of the band rows `rows`, a range within `0..8`.
fn row_mask(rows: Range<i16>) -> u8 {
    let below_end = u32::try_from(rows.end)
        .ok()
        .and_then(|end| 1_u16.checked_shl(end))
        .map_or(0, |bit| bit.wrapping_sub(1));
    let below_start = u32::try_from(rows.start)
        .ok()
        .and_then(|start| 1_u16.checked_shl(start))
        .map_or(0, |bit| bit.wrapping_sub(1));

    u8::try_from(below_end & !below_start).unwrap_or(u8::MAX)
}

/// The state of [`Ssd1306::render`](crate::Ssd1306::render): the band buffer, and a
/// checksum of each page that the display shows: the 128-byte band, 16 bytes of checksums
/// and 1 byte of flags. On AVR that is 145 bytes, 17 more than a
/// [`PageBuffer`](crate::PageBuffer).
///
/// Use one renderer per display. When the GDDRAM changes outside `render`, the next
/// `render` sends every page again. The driver sees its own writes (`init`, `draw`,
/// `fill`, rotation and scroll changes); after raw commands that change the GDDRAM or how
/// the display maps it, call [`invalidate`](Self::invalidate).
///
/// The checksum sees every change of a single byte and every sideways move of a pattern.
/// For other changes, two different pages can have the same checksum, with a chance of
/// about 1 in 65 000. Such a page stays stale until it changes again. To repair this, call
/// `invalidate` from time to time, for example once per second.
#[derive(Debug, Clone)]
pub struct Renderer {
    /// The pixels of the current band.
    band: [u8; BAND_WIDTH],
    /// The checksum of each page as the display shows it; valid where `known` has its bit.
    sums: [u16; MAX_PAGES],
    /// One bit per page: set when the display shows the page with the checksum in `sums`.
    known: u8,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    /// A renderer that sends every page on its first render.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            band: [0; BAND_WIDTH],
            sums: [0; MAX_PAGES],
            known: 0,
        }
    }

    /// Forgets what the display shows: the next render sends every page.
    pub fn invalidate(&mut self) {
        self.known = 0;
    }

    /// Clears the band, lets `scene` draw `page` of a panel `height` rows high into it, and
    /// returns the checksum of the result.
    pub(crate) fn draw_band<F>(&mut self, page: u8, height: u8, scene: &mut F) -> u16
    where
        F: FnMut(&mut Band<'_>),
    {
        self.band.fill(0);
        scene(&mut Band {
            pixels: &mut self.band,
            page,
            height,
        });

        checksum(&self.band)
    }

    /// Whether the display already shows `page` with the checksum `sum`.
    pub(crate) fn shows(&self, page: u8, sum: u16) -> bool {
        let known = self.known & page_bit(page) != 0;
        known && self.sums.get(usize::from(page)) == Some(&sum)
    }

    /// Forgets `page`, before it goes out: a failed transfer leaves it unknown.
    pub(crate) fn forget(&mut self, page: u8) {
        self.known &= !page_bit(page);
    }

    /// Records that the display shows `page` with the checksum `sum`.
    pub(crate) fn remember(&mut self, page: u8, sum: u16) {
        if let Some(slot) = self.sums.get_mut(usize::from(page)) {
            *slot = sum;
            self.known |= page_bit(page);
        }
    }

    /// The pixels of the current band.
    pub(crate) fn band(&self) -> &[u8] {
        &self.band
    }
}

/// The bit of `page` in [`Renderer::known`], or `0` for pages past 7.
fn page_bit(page: u8) -> u8 {
    1_u8.checked_shl(u32::from(page)).unwrap_or(0)
}

/// A 16-bit checksum of `bytes`: the byte sum and a sum weighted by position, both 16 bits,
/// folded into one.
///
/// The byte sum of a band is at most 32 640, so it never wraps: every change of a single
/// byte changes it. A move of a pattern by up to 128 columns keeps the byte sum, but changes
/// the weighted sum by a nonzero amount below 65 536. Two 16-bit additions per byte.
fn checksum(bytes: &[u8]) -> u16 {
    let (sum, weighted) = bytes.iter().fold((0_u16, 0_u16), |(sum, weighted), &byte| {
        let sum = sum.wrapping_add(u16::from(byte));
        (sum, weighted.wrapping_add(sum))
    });

    weighted ^ sum.rotate_left(8)
}

#[cfg(feature = "embedded-graphics")]
mod graphics {
    //! The `embedded-graphics` draw target of a band.

    use super::{BAND_WIDTH, Band};
    use core::convert::Infallible;
    use embedded_graphics_core::Pixel;
    use embedded_graphics_core::draw_target::DrawTarget;
    use embedded_graphics_core::geometry::{OriginDimensions, Size};
    use embedded_graphics_core::pixelcolor::BinaryColor;
    use embedded_graphics_core::primitives::Rectangle;

    impl OriginDimensions for Band<'_> {
        /// The whole screen: the scene draws in screen coordinates.
        fn size(&self) -> Size {
            let width = u32::try_from(BAND_WIDTH).unwrap_or(u32::MAX);
            Size::new(width, u32::from(self.screen_height()))
        }
    }

    impl DrawTarget for Band<'_> {
        type Color = BinaryColor;
        type Error = Infallible;

        /// Sets the pixels that lie in the band and skips the others.
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            for Pixel(point, color) in pixels {
                if let (Ok(x), Ok(y)) = (i16::try_from(point.x), i16::try_from(point.y)) {
                    self.set_pixel(x, y, color.is_on());
                }
            }
            Ok(())
        }

        /// Sets the part of `area` that lies in the band, a whole column byte at a time.
        fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Infallible> {
            let width = saturate(i64::from(area.size.width));
            let height = saturate(i64::from(area.size.height));
            let (x, y) = (
                saturate(area.top_left.x.into()),
                saturate(area.top_left.y.into()),
            );
            self.fill_rect(x, y, width, height, color.is_on());
            Ok(())
        }
    }

    /// `value` clamped to the range of `i16`: far beyond the screen either way.
    fn saturate(value: i64) -> i16 {
        let clamped = value.clamp(i64::from(i16::MIN), i64::from(i16::MAX));
        i16::try_from(clamped).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A band for `page` of a 128×64 panel over `pixels`.
    fn band(pixels: &mut [u8; BAND_WIDTH], page: u8) -> Band<'_> {
        Band {
            pixels,
            page,
            height: 64,
        }
    }

    /// Rectangles land on the rows of the band, clipped at its edges and at the screen.
    #[test]
    fn rectangles_are_clipped_to_the_band() {
        let mut pixels = [0; BAND_WIDTH];
        let mut band = band(&mut pixels, 1);
        band.fill_rect(-2, 6, 4, 4, true);
        band.fill_rect(126, 14, 10, 9, true);
        band.set_pixel(5, 7, true);
        band.set_pixel(5, 16, true);

        assert_eq!(pixels.get(..3), Some(&[0b11, 0b11, 0][..]));
        assert_eq!(pixels.get(5), Some(&0));
        assert_eq!(pixels.get(126..), Some(&[0b1100_0000, 0b1100_0000][..]));
    }

    /// A rectangle clears pixels too, and `touches` sees only the rows of the band.
    #[test]
    fn rectangles_clear_and_touch() {
        let mut pixels = [0xFF; BAND_WIDTH];
        let mut band = band(&mut pixels, 2);
        assert!(band.touches(23, 1) && band.touches(10, 7) && !band.touches(24, 8));
        assert!(!band.touches(16, 0), "an empty range touches nothing");

        band.fill_rect(0, 18, 1, 2, false);
        assert_eq!(pixels.first(), Some(&0b1111_0011));
    }

    /// The checksum sees a change of the byte order.
    #[test]
    fn checksum_sees_the_order() {
        assert_ne!(checksum(&[1, 2, 0]), checksum(&[2, 1, 0]));
        assert_ne!(checksum(&[0, 0, 1]), checksum(&[0, 1, 0]));
    }

    /// The checksum sees a change of any single byte of a band.
    #[test]
    fn checksum_sees_single_byte_changes() {
        let band = [0x5A_u8; BAND_WIDTH];
        let reference = checksum(&band);
        for position in 0..BAND_WIDTH {
            for value in (0..=0xFF_u8).filter(|&value| value != 0x5A) {
                let mut changed = band;
                if let Some(byte) = changed.get_mut(position) {
                    *byte = value;
                }
                assert_ne!(
                    checksum(&changed),
                    reference,
                    "byte {position} set to {value}"
                );
            }
        }
    }

    /// The checksum sees a sprite that moves sideways, also by whole bytes of `0xFF` and by
    /// 16 columns, which a rotating hash misses.
    #[test]
    fn checksum_sees_sideways_moves() {
        for value in [0xFF, 0x3C, 0x01] {
            for width in [1, 4, 8] {
                for at in 1..64 {
                    for step in [1, 8, 16, 32] {
                        let (from, to) =
                            (sprite(at, width, value), sprite(at + step, width, value));
                        assert_ne!(
                            checksum(&from),
                            checksum(&to),
                            "{value:#x} × {width} at {at} by {step}"
                        );
                    }
                }
            }
        }
    }

    /// A band with `width` columns of `value` from column `at`, and one fixed pixel in
    /// column 0.
    fn sprite(at: usize, width: usize, value: u8) -> [u8; BAND_WIDTH] {
        let mut band = [0_u8; BAND_WIDTH];
        band.iter_mut()
            .skip(at)
            .take(width)
            .for_each(|byte| *byte = value);
        if let Some(first) = band.first_mut() {
            *first |= 0x80;
        }

        band
    }
}
