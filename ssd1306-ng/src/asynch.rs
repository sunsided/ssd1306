//! Async driver on `embedded-hal-async`, for Embassy and other async executors.
//!
//! Mirrors the blocking [`Ssd1306`](crate::Ssd1306). Both are generated from the same
//! source.
//!
//! ```
//! # use core::cell::RefCell;
//! # use ssd1306_sim::{FakeI2c, Ssd1306Model};
//! use ssd1306_ng::Size;
//! use ssd1306_ng::asynch::Ssd1306;
//! # let model = RefCell::new(Ssd1306Model::default());
//! # let i2c = FakeI2c::new(&model);
//! # embassy_futures::block_on(async {
//!
//! // With Embassy: an `embassy_*::i2c::I2c` in async mode.
//! let mut display = Ssd1306::new(i2c, 0x3C, Size::Display128x64);
//! display.init().await?;
//! display.clear().await?;
//! display.draw_page(0, 0, &[0xFF; 8]).await?;
//! # Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! # }).unwrap();
//! # assert!(model.borrow().panel_pixel(0, 0));
//! ```
//!
//! ## Cancellation
//!
//! Every method is safe to drop between bus transfers. A dropped draw leaves the column
//! and page windows set: the next draw sets them again.

crate::driver::define_driver!(
    embedded_hal_async::i2c::I2c,
    embedded_hal_async::spi::SpiDevice,
    embedded_hal_async::delay::DelayNs,
    "Async SSD1306 driver on an [`embedded_hal_async::i2c::I2c`] or \
     [`embedded_hal_async::spi::SpiDevice`] bus.",
    [#[expect(
        async_fn_in_trait,
        reason = "the trait is sealed, and the driver futures are Send when the bus is"
    )]],
    [async],
    [.await]
);
