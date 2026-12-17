//! Behavioral tests of the blocking and the async driver against the model, on I²C and SPI.

use core::cell::RefCell;
use ssd1306_commands::AddressingMode;
use ssd1306_ng::commands::{HorizontalScroll, ScrollInterval};
use ssd1306_ng::{Error, FullBuffer, Rotation, ScrollDirection, Size};
use ssd1306_sim::{FakeI2c, FakeSpi, Line, SimPin, Ssd1306Model};

/// A model at the default address, for one test.
fn model() -> RefCell<Ssd1306Model> {
    RefCell::new(Ssd1306Model::default())
}

/// The pixels the panel lights, as a 128×64 grid of rows.
fn panel(model: &RefCell<Ssd1306Model>) -> Vec<Vec<bool>> {
    let model = model.borrow();
    (0..64)
        .map(|y| (0..128).map(|x| model.panel_pixel(x, y)).collect())
        .collect()
}

/// Defines each test once per driver API.
macro_rules! driver_tests {
    ($($(#[doc = $doc:literal])* $name:ident $body:block)*) => {
        /// The tests against the blocking driver.
        mod blocking {
            use super::*;
            use ssd1306_ng::Ssd1306 as Driver;

            /// Calls the driver as is.
            macro_rules! aw {
                ($call:expr) => {
                    $call
                };
            }

            $(
                $(#[doc = $doc])*
                #[test]
                fn $name() $body
            )*
        }

        /// The tests against the async driver.
        #[cfg(feature = "async")]
        mod asynchronous {
            use super::*;
            use ssd1306_ng::asynch::Ssd1306 as Driver;

            /// Awaits the driver call.
            macro_rules! aw {
                ($call:expr) => {
                    $call.await
                };
            }

            $(
                $(#[doc = $doc])*
                #[test]
                fn $name() {
                    embassy_futures::block_on(async $body)
                }
            )*
        }
    };
}

driver_tests! {
    /// `init` turns the panel on with the settings for a 128×64 module.
    init_configures_a_128x64_module {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        let m = model.borrow();
        assert!(m.is_display_on() && m.is_charge_pump_on(), "panel powered");
        assert_eq!(m.multiplex_ratio(), 64);
        assert_eq!(m.com_pins(), 0x12);
        assert_eq!(m.addressing_mode(), AddressingMode::Horizontal);
        assert!(m.is_segment_remapped() && m.is_com_scan_reversed(), "upright");
        assert_eq!((m.contrast(), m.precharge(), m.vcomh()), (0xCF, 0xF1, 0x30));
        assert!(!m.is_inverse() && !m.is_entire_display_on() && !m.is_scrolling(), "plain");
        assert_eq!(m.unknown_commands(), 0, "every byte is a known command");
        assert!(!m.is_command_pending(), "every command complete");
    }

    /// `init` sets the multiplex ratio and COM pins of a 128×32 module.
    init_configures_a_128x32_module {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x32);
        aw!(display.init()).unwrap();

        assert_eq!(model.borrow().multiplex_ratio(), 32);
        assert_eq!(model.borrow().com_pins(), 0x02);
    }

    /// `fill` lights the whole panel, and `clear` turns it off again.
    fill_and_clear_cover_the_panel {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        aw!(display.fill(0xFF)).unwrap();
        assert!(panel(&model).iter().flatten().all(|&on| on), "all on");

        aw!(display.clear()).unwrap();
        assert!(panel(&model).iter().flatten().all(|&on| !on), "all off");
    }

    /// A page write shows at its column and rows, least significant bit on top.
    draw_page_shows_top_left {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();
        aw!(display.clear()).unwrap();

        aw!(display.draw_page(3, 1, &[0b0000_0001, 0b1000_0000])).unwrap();
        let lit: Vec<_> = (0..64_u8)
            .flat_map(|y| (0..128_u8).map(move |x| (x, y)))
            .filter(|&(x, y)| model.borrow().panel_pixel(x, y))
            .collect();
        assert_eq!(lit, [(3, 8), (4, 15)]);
    }

    /// A multi-page area fills row by row of its width.
    draw_fills_an_area {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        aw!(display.draw(126, 6, 2, &[1, 2, 3, 4])).unwrap();
        let m = model.borrow();
        assert_eq!(
            [m.gddram(126, 6), m.gddram(127, 6), m.gddram(126, 7), m.gddram(127, 7)],
            [Some(1), Some(2), Some(3), Some(4)]
        );
    }

    /// Areas outside the display and partial rows are rejected before any data goes out.
    draw_rejects_bad_areas {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x32);
        aw!(display.init()).unwrap();

        assert_eq!(aw!(display.draw(127, 0, 2, &[0; 2])), Err(Error::OutOfBounds));
        assert_eq!(aw!(display.draw(0, 3, 1, &[0; 2])), Err(Error::OutOfBounds));
        assert_eq!(aw!(display.draw(0, 0, 2, &[0; 3])), Err(Error::BufferLength));
        assert_eq!(aw!(display.draw_page(0, 0, &[])), Err(Error::BufferLength));
        assert_eq!(aw!(display.draw_page(0, 0, &[0; 129])), Err(Error::OutOfBounds));
        assert_eq!(model.borrow().data_bytes(), 0, "no data sent");
    }

    /// A full buffer shows on the panel pixel for pixel.
    flush_shows_the_buffer {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        let mut buffer = FullBuffer::new();
        for (x, y) in (0..128).step_by(2).zip(0..64) {
            buffer.set_pixel(x, y, true);
        }
        aw!(display.flush(&buffer, 0, 0)).unwrap();

        for (y, row) in panel(&model).iter().enumerate() {
            for (x, &on) in row.iter().enumerate() {
                assert_eq!(on, buffer.pixel(x, y).unwrap(), "pixel ({x}, {y})");
            }
        }
    }

    /// Upside down, GDDRAM column 0 and row 0 show bottom right.
    rotation_turns_the_image {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();
        aw!(display.clear()).unwrap();

        aw!(display.set_rotation(Rotation::UpsideDown)).unwrap();
        aw!(display.draw_page(0, 0, &[1])).unwrap();
        assert!(model.borrow().panel_pixel(127, 63), "bottom right");
        assert!(!model.borrow().panel_pixel(0, 0), "top left");
    }

    /// Settings reach the chip.
    settings_reach_the_chip {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        aw!(display.set_contrast(0x12)).unwrap();
        aw!(display.set_inverted(true)).unwrap();
        aw!(display.set_start_line(9)).unwrap();
        aw!(display.set_display_on(false)).unwrap();

        let m = model.borrow();
        assert_eq!((m.contrast(), m.start_line()), (0x12, 9));
        assert!(m.is_inverse() && !m.is_display_on(), "inverse and off");
    }

    /// A scroll is set up and started, and stops again.
    scroll_starts_and_stops {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
        aw!(display.init()).unwrap();

        let scroll = HorizontalScroll { start_page: 1, interval: ScrollInterval::Frames2, end_page: 3 };
        aw!(display.start_scroll(ScrollDirection::Left, scroll)).unwrap();
        assert!(model.borrow().is_scrolling(), "scrolling");
        assert_eq!(model.borrow().scroll_setup(), Some((0x27, [0x00, 1, 0b111, 3, 0x00, 0xFF])));

        aw!(display.stop_scroll()).unwrap();
        assert!(!model.borrow().is_scrolling(), "stopped");
    }

    /// Scrolls of reversed pages or pages below the panel are refused.
    scroll_rejects_bad_pages {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x32);
        aw!(display.init()).unwrap();

        let reversed = HorizontalScroll { start_page: 2, end_page: 1, ..Default::default() };
        let below = HorizontalScroll { start_page: 0, end_page: 4, ..Default::default() };
        assert_eq!(aw!(display.start_scroll(ScrollDirection::Right, reversed)), Err(Error::OutOfBounds));
        assert_eq!(aw!(display.start_scroll(ScrollDirection::Right, below)), Err(Error::OutOfBounds));
        assert_eq!(model.borrow().scroll_setup(), None, "nothing sent");
    }

    /// On a 128×32 panel, `clear` also clears the 4 pages that only a start line shows.
    clear_covers_the_hidden_pages {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3C, Size::Display128x32);
        aw!(display.init()).unwrap();
        {
            // Stale content in pages 4 to 7, as after power-on.
            let mut m = model.borrow_mut();
            for byte in [0x22, 4, 7] {
                m.receive_command(byte);
            }
            for _ in 0..512_u16 {
                m.receive_data(0xFF);
            }
        }

        aw!(display.clear()).unwrap();
        aw!(display.set_start_line(32)).unwrap();
        assert!(panel(&model).iter().flatten().all(|&on| !on), "no stale pixels");
    }

    /// The same drawing works over 4-wire SPI with the `D/C#` pin.
    spi_draws_like_i2c {
        let model = model();
        let dc = SimPin::new(&model, Line::Dc);
        let mut display = Driver::new_spi(FakeSpi::new(&model), dc, Size::Display128x64);
        aw!(display.init()).unwrap();
        aw!(display.clear()).unwrap();
        aw!(display.draw_page(0, 0, &[1])).unwrap();

        let m = model.borrow();
        assert!(m.is_display_on() && m.panel_pixel(0, 0), "drawn over SPI");
        assert_eq!(m.unknown_commands(), 0, "parameters stay in command mode");
    }

    /// A wrong address fails with the bus error.
    wrong_address_fails {
        let model = model();
        let mut display = Driver::new(FakeI2c::new(&model), 0x3D, Size::Display128x64);
        assert!(matches!(aw!(display.init()), Err(Error::Bus(_))), "NACK");
    }
}

/// The hardware reset returns the settings to their power-on defaults.
#[test]
fn reset_restores_the_defaults() {
    let model = model();
    let mut display = ssd1306_ng::Ssd1306::new(FakeI2c::new(&model), 0x3C, Size::Display128x64);
    display.init().unwrap();

    let mut rst = SimPin::new(&model, Line::Reset);
    let mut delay = ssd1306_sim::FakeDelay::new(&model);
    ssd1306_ng::reset(&mut rst, &mut delay).unwrap();

    let m = model.borrow();
    assert!(
        !m.is_display_on() && !m.is_charge_pump_on(),
        "back to reset state"
    );
    assert_eq!(m.addressing_mode(), AddressingMode::Page);
    assert!(m.now_ns() >= 10_000_000, "waited after the pulse");
}
