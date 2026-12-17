//! Property tests of the drawing path: any area within the display lands in the GDDRAM
//! byte for byte and leaves the rest alone; any area outside is rejected untouched.

use core::cell::RefCell;
use proptest::prelude::*;
use ssd1306_ng::{Error, Size, Ssd1306};
use ssd1306_sim::{FakeI2c, Ssd1306Model};

/// Returns an area within a 128×64 display, with data for it.
fn area() -> impl Strategy<Value = (u8, u8, u8, Vec<u8>)> {
    (0..128_u8, 0..8_u8).prop_flat_map(|(column, page)| {
        let widths = 1..=128_u8.saturating_sub(column);
        let pages = 1..=8_u8.saturating_sub(page);
        (Just(column), Just(page), widths, pages).prop_flat_map(|(column, page, width, pages)| {
            let len = usize::from(width).saturating_mul(usize::from(pages));
            (
                Just(column),
                Just(page),
                Just(width),
                proptest::collection::vec(any::<u8>(), len),
            )
        })
    })
}

proptest! {
    /// `draw` writes exactly the area, row by row, and nothing else.
    #[test]
    fn draw_writes_exactly_the_area((column, page, width, data) in area()) {
        let model = RefCell::new(Ssd1306Model::default());
        let mut display = Ssd1306::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        display.init().unwrap();
        display.fill(0xA5).unwrap();

        display.draw(column, page, width, &data).unwrap();

        let model = model.borrow();
        let rows = data.len().checked_div(usize::from(width)).unwrap();
        for p in 0..8_u8 {
            for c in 0..128_u8 {
                let (dx, dp) = (usize::from(c.wrapping_sub(column)), usize::from(p.wrapping_sub(page)));
                let inside = c >= column && p >= page && dx < usize::from(width) && dp < rows;
                let expected = if inside {
                    data[dp.saturating_mul(usize::from(width)).saturating_add(dx)]
                } else {
                    0xA5
                };
                prop_assert_eq!(model.gddram(c, p), Some(expected), "column {} page {}", c, p);
            }
        }
    }

    /// Areas that reach past the display are rejected and send no data.
    #[test]
    fn draw_rejects_areas_outside(column in 0..=255_u8, page in 0..=255_u8, width in 1..=255_u8) {
        prop_assume!(column.checked_add(width).is_none_or(|end| end > 128) || page >= 4);
        let model = RefCell::new(Ssd1306Model::default());
        let mut display = Ssd1306::new(FakeI2c::new(&model), 0x3C, Size::Display128x32);

        let data = vec![0xFF; usize::from(width)];
        prop_assert_eq!(display.draw(column, page, width, &data), Err(Error::OutOfBounds));
        prop_assert_eq!(model.borrow().data_bytes(), 0);
    }
}
