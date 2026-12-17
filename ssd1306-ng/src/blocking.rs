//! Blocking driver on `embedded-hal`.

crate::driver::define_driver!(
    embedded_hal::i2c::I2c,
    embedded_hal::spi::SpiDevice,
    embedded_hal::delay::DelayNs,
    "Blocking SSD1306 driver on an [`embedded_hal::i2c::I2c`] or \
     [`embedded_hal::spi::SpiDevice`] bus.",
    [],
    [],
    []
);
