# SSD1306 OLED driver

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
[![Safety Dance][safety-image]][safety-link]
![MSRV][msrv-image]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A platform-agnostic, `no_std` driver for the Solomon Systech SSD1306 OLED controller.

- 128×64 and 128×32 modules, on I²C or 4-wire SPI.
- Blocking on [`embedded-hal`] 1.0; async on [`embedded-hal-async`] with the `async`
  feature.
- No frame buffer needed: tiles, glyphs and sprites of whole 8-row pages go straight to the
  display RAM. That fits an ATmega328P with 2 KiB of RAM.
- With the `render` feature, `render` draws a full screen through one 128-byte band and
  sends only the pages that changed since the last frame.
- Optional `Buffer` in the display RAM layout, a `DrawTarget` with the `embedded-graphics`
  feature: a full screen in 1 KiB, or one 8-row band in 128 bytes.
- Every command of the datasheet, typed, in [`ssd1306-commands`].
- `defmt` support with the `defmt` feature.

```rust
# use core::cell::RefCell;
# use ssd1306_sim::{FakeI2c, Ssd1306Model};
use ssd1306_ng::{ADDRESS, Size, Ssd1306};
# let model = RefCell::new(Ssd1306Model::default());
# let i2c = FakeI2c::new(&model);

let mut display = Ssd1306::new(i2c, ADDRESS, Size::Display128x64);
display.init()?;
display.clear()?;

// An 8×8 tile at column 16 of page 2 (rows 16 to 23): one byte per column.
display.draw_page(16, 2, &[0x18, 0x3C, 0x7E, 0xFF, 0xFF, 0x7E, 0x3C, 0x18])?;
# Ok::<(), ssd1306_ng::Error<embedded_hal::i2c::ErrorKind>>(())
```

The name `ssd1306` is taken on crates.io by another driver; this crate is not related to it.

[`embedded-hal`]: https://crates.io/crates/embedded-hal
[`embedded-hal-async`]: https://crates.io/crates/embedded-hal-async
[`ssd1306-commands`]: https://crates.io/crates/ssd1306-commands

## License

Copyright © 2026 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/ssd1306/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/ssd1306/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/ssd1306/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

[crates-image]: https://img.shields.io/crates/v/ssd1306-ng
[crates-link]: https://crates.io/crates/ssd1306-ng
[docs-image]: https://docs.rs/ssd1306-ng/badge.svg
[docs-link]: https://docs.rs/ssd1306-ng/
[build-image]: https://github.com/sunsided/ssd1306/actions/workflows/ci.yml/badge.svg
[build-link]: https://github.com/sunsided/ssd1306/actions/workflows/ci.yml
[safety-image]: https://img.shields.io/badge/unsafe-forbidden-success.svg
[safety-link]: https://github.com/rust-secure-code/safety-dance/
[msrv-image]: https://img.shields.io/badge/rustc-1.85+-blue.svg
[license-eupl-image]: https://img.shields.io/badge/license-EUPL_1.2-blue.svg
[license-eupl-link]: https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12
[license-apache-image]: https://img.shields.io/badge/license-Apache_2.0-blue.svg
[license-apache-link]: https://www.apache.org/licenses/LICENSE-2.0
[license-mit-image]: https://img.shields.io/badge/license-MIT-blue.svg
[license-mit-link]: https://opensource.org/licenses/MIT
