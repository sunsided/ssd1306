//! The bus side of the model: I²C control bytes, SPI bytes, and time for fake delays.

use crate::{I2cStream, Ssd1306Model};
use fake_bus::{Clock, I2cTarget, SpiTarget};
use ssd1306_commands::{I2C_CONTINUATION, I2C_DATA};

impl Ssd1306Model {
    /// Routes one byte to command or data mode.
    fn receive(&mut self, byte: u8, data: bool) {
        if data {
            self.receive_data(byte);
        } else {
            self.receive_command(byte);
        }
    }
}

impl I2cTarget for Ssd1306Model {
    fn address(&self) -> u8 {
        Ssd1306Model::address(self)
    }

    /// Acknowledges writes only: reads are not modeled, and the chip ignores the bus
    /// while `RES#` is low.
    fn start(&mut self, is_read: bool) -> bool {
        self.i2c = I2cStream {
            expect_control: true,
            ..I2cStream::default()
        };
        !is_read && !self.in_reset
    }

    fn write(&mut self, byte: u8) -> bool {
        if self.i2c.expect_control {
            self.i2c = I2cStream {
                expect_control: false,
                data: byte & I2C_DATA != 0,
                continuation: byte & I2C_CONTINUATION != 0,
            };
            return true;
        }

        let data = self.i2c.data;
        self.receive(byte, data);
        // With `Co` set, every byte is followed by another control byte.
        self.i2c.expect_control = self.i2c.continuation;
        true
    }

    fn read(&mut self) -> u8 {
        0
    }

    fn stop(&mut self) {
        self.i2c = I2cStream::default();
    }
}

impl SpiTarget for Ssd1306Model {
    fn select(&mut self) {}

    /// Takes one byte, in data mode while `D/C#` is high. The chip has no SPI output.
    fn transfer(&mut self, mosi: u8) -> u8 {
        if !self.in_reset {
            let data = self.dc;
            self.receive(mosi, data);
        }
        0
    }
}

impl Clock for Ssd1306Model {
    fn advance_ns(&mut self, ns: u64) {
        self.now_ns = self.now_ns.saturating_add(ns);
    }
}

#[cfg(test)]
mod tests {
    use crate::{DEFAULT_ADDRESS, FakeI2c, Ssd1306Model};
    use core::cell::RefCell;
    use fake_bus::embedded_hal::i2c::I2c;

    /// A command stream, then a data stream, each behind one control byte.
    #[test]
    fn i2c_streams() {
        let model = RefCell::new(Ssd1306Model::default());
        let mut bus = FakeI2c::new(&model);
        bus.write(DEFAULT_ADDRESS, &[0x00, 0x20, 0x00, 0x81, 0x33])
            .unwrap();
        bus.write(DEFAULT_ADDRESS, &[0x40, 0xAB, 0xCD]).unwrap();

        let model = model.borrow();
        assert_eq!(model.contrast(), 0x33);
        assert_eq!(model.gddram(0, 0), Some(0xAB));
        assert_eq!(model.gddram(1, 0), Some(0xCD));
    }

    /// With `Co` set, control bytes alternate with payload bytes.
    #[test]
    fn i2c_continuation() {
        let model = RefCell::new(Ssd1306Model::default());
        let mut bus = FakeI2c::new(&model);
        bus.write(DEFAULT_ADDRESS, &[0x80, 0xAF, 0xC0, 0x5A, 0x00, 0xA7])
            .unwrap();

        let model = model.borrow();
        assert!(model.is_display_on(), "first command");
        assert_eq!(model.gddram(0, 0), Some(0x5A), "data after Co + D/C#");
        assert!(model.is_inverse(), "command stream after Co = 0");
    }

    /// Reads are not acknowledged.
    #[test]
    fn i2c_reads_nack() {
        let model = RefCell::new(Ssd1306Model::default());
        let mut bus = FakeI2c::new(&model);
        assert!(bus.read(DEFAULT_ADDRESS, &mut [0]).is_err(), "no read");
    }
}
