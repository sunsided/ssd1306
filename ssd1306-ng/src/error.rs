//! Driver errors.

use core::fmt;

/// An error of the driver. `E` is the error type of the bus adapter.
///
/// New variants are not a breaking change: the enum is `#[non_exhaustive]`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum Error<E> {
    /// The bus transfer failed. On I²C, a NACK of the address usually means wiring,
    /// power, or an `SA0` level that does not match the address.
    Bus(E),
    /// The area or page range does not lie within the display, or ends before it starts.
    OutOfBounds,
    /// The data length is not a whole number of rows of the area width, or the area is
    /// empty.
    BufferLength,
}

impl<E> From<E> for Error<E> {
    fn from(error: E) -> Self {
        Self::Bus(error)
    }
}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bus(error) => write!(f, "the bus transfer failed: {error:?}"),
            Self::OutOfBounds => f.write_str("the area does not lie within the display"),
            Self::BufferLength => f.write_str("the data does not fill whole rows of the area"),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for Error<E> {}
