//! Fake control pins that drive an [`Ssd1306Model`].

use crate::Ssd1306Model;
use core::cell::RefCell;
use core::convert::Infallible;
use fake_bus::embedded_hal::digital::{ErrorType, OutputPin};

/// The controller input a [`SimPin`] drives.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Line {
    /// `D/C#` on 4-wire SPI: low for commands and their parameters, high for GDDRAM data.
    Dc,
    /// `RES#`: active-low hardware reset.
    Reset,
}

/// An output pin connected to an [`Ssd1306Model`].
#[derive(Debug, Copy, Clone)]
pub struct SimPin<'a> {
    /// The model the pin is connected to.
    model: &'a RefCell<Ssd1306Model>,
    /// The line the pin drives.
    line: Line,
}

impl<'a> SimPin<'a> {
    /// Creates a pin that drives `line` of `model`.
    #[must_use]
    pub fn new(model: &'a RefCell<Ssd1306Model>, line: Line) -> Self {
        Self { model, line }
    }

    /// Drives the line to `high`.
    fn set(&mut self, high: bool) {
        let mut model = self.model.borrow_mut();
        match self.line {
            Line::Dc => model.dc = high,
            Line::Reset => model.set_reset_line(high),
        }
    }
}

impl ErrorType for SimPin<'_> {
    type Error = Infallible;
}

impl OutputPin for SimPin<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.set(false);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Infallible> {
        self.set(true);
        Ok(())
    }
}
