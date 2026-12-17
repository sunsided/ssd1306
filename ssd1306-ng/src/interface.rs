//! Bus adapters between the driver and an I²C or a 4-wire SPI bus.
//!
//! The driver sends commands and GDDRAM data through [`I2cInterface`] or
//! [`SpiInterface`]; the blocking and the async `Interface` traits implement the transfers
//! (see `driver.rs`).

/// Seals the interface traits: only the adapters of this crate implement them.
pub(crate) mod sealed {
    /// Implemented by the bus adapters of this crate only.
    pub trait Sealed {}
}

/// The size of the stack buffer for repeated GDDRAM bytes (fills), in bytes. Each chunk is
/// one bus transfer.
pub(crate) const REPEAT_CHUNK: usize = 32;

/// The SSD1306 on an I²C bus, at a 7-bit device address: `0x3C` with `SA0` low, `0x3D`
/// with `SA0` high.
///
/// Commands and data each go out in one transfer: a control byte, then the payload. The
/// control byte and the payload are two adjacent write operations of one transaction,
/// which the `embedded-hal` contract sends without a repeated start, so the payload is
/// not copied.
#[derive(Debug)]
pub struct I2cInterface<I> {
    /// The bus.
    pub(crate) i2c: I,
    /// The 7-bit device address.
    pub(crate) address: u8,
}

impl<I> I2cInterface<I> {
    /// Consumes the adapter and returns the bus.
    pub fn release(self) -> I {
        self.i2c
    }
}

/// The SSD1306 on 4-wire SPI: an `SpiDevice` (with `CS#` as its chip select) and the
/// `D/C#` pin. Configure the device for SPI mode 0 (or 3), most significant bit first, at
/// up to 10 MHz.
///
/// `D/C#` is low for commands and their parameters, high for GDDRAM data.
#[derive(Debug)]
pub struct SpiInterface<S, DC> {
    /// The bus device, with its chip select.
    pub(crate) spi: S,
    /// The `D/C#` pin.
    pub(crate) dc: DC,
}

impl<S, DC> SpiInterface<S, DC> {
    /// Consumes the adapter and returns the SPI device and the `D/C#` pin.
    pub fn release(self) -> (S, DC) {
        (self.spi, self.dc)
    }
}

impl<I> sealed::Sealed for I2cInterface<I> {}

impl<S, DC> sealed::Sealed for SpiInterface<S, DC> {}

/// An error of the [`SpiInterface`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SpiError<S, P> {
    /// The SPI device failed.
    Spi(S),
    /// The `D/C#` pin failed.
    Pin(P),
}
