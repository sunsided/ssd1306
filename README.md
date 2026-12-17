# Solomon Systech SSD1306 OLED Controller

[![CI](https://github.com/sunsided/ssd1306/actions/workflows/ci.yml/badge.svg)](https://github.com/sunsided/ssd1306/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/sunsided/ssd1306/graph/badge.svg)](https://codecov.io/gh/sunsided/ssd1306)

> Platform-agnostic Rust support for the Solomon Systech SSD1306 monochrome OLED controller
> (128×64 and 128×32 modules).

| Crate                                                                              | Description                                                              |
|------------------------------------------------------------------------------------|--------------------------------------------------------------------------|
| [`ssd1306-commands`](https://github.com/sunsided/ssd1306/tree/main/ssd1306-commands) | The SSD1306 command set, typed.                                          |
| [`ssd1306-ng`](https://github.com/sunsided/ssd1306/tree/main/ssd1306-ng)             | An `embedded-hal` 1.0 driver (blocking and async, I²C and 4-wire SPI).   |
| [`ssd1306-sim`](https://github.com/sunsided/ssd1306/tree/main/ssd1306-sim)           | A behavioral model of the controller for tests. Not published.           |

The name `ssd1306` is taken on crates.io by another driver; `ssd1306-ng` is not related
to it.

## Usage

```toml
[dependencies]
ssd1306-ng = "0.1"
```

```rust,ignore
use ssd1306_ng::{ADDRESS, Size, Ssd1306};

let mut display = Ssd1306::new(i2c, ADDRESS, Size::Display128x64);
display.init()?;
display.clear()?;

// An 8×8 tile at column 16 of page 2 (rows 16 to 23): one byte per column.
display.draw_page(16, 2, &[0x18, 0x3C, 0x7E, 0xFF, 0xFF, 0x7E, 0x3C, 0x18])?;
```

The driver needs no frame buffer: whole 8-row pages go straight to the display RAM, which
fits an ATmega328P with 2 KiB of RAM. With the `render` feature, `render` draws a full screen in screen coordinates
through one 128-byte band per page, and sends only the pages that changed since the last
frame; with the `embedded-graphics` feature, the band is a `DrawTarget`. An optional
`Buffer` holds a full screen in 1 KiB for `flush`.

| Feature             | Enables                                                     |
|---------------------|-------------------------------------------------------------|
| `async`             | The async driver on `embedded-hal-async`, in `ssd1306_ng::asynch`. |
| `embedded-graphics` | `DrawTarget` for the buffers.                               |
| `defmt`             | `defmt::Format` for the public types.                       |
| `render`            | `Ssd1306::render`: band rendering that skips unchanged pages. |

See the [crate documentation](https://docs.rs/ssd1306-ng/) for the full API.

## Hardware

| Interface   | Status                                                                     |
|-------------|----------------------------------------------------------------------------|
| I²C         | Tested on an ATmega328P with a 128×64 module at `0x3C`, using `avr-hal`.   |
| 4-wire SPI  | Tested against the behavioral model in `ssd1306-sim` only.                 |

The I²C path sends the control byte and the payload as two adjacent writes of one
`embedded-hal` transaction. The `embedded-hal` contract requires a HAL to send those
without a repeated start; a HAL that breaks it garbles the transfers.

The SH1106 (132 columns, page addressing only) is not supported. `draw` assumes
horizontal addressing mode, which `init` sets.

## Emulation

The behavioral model in `ssd1306-sim` decodes the command stream of the I²C interface
(with control bytes) and the 4-wire SPI interface (with the D/C pin) into the display RAM.
It implements all three addressing modes and the reset. The host tests and doctests of the
driver run against it.

## Development

The [Taskfile](https://github.com/sunsided/ssd1306/blob/main/Taskfile.dist.yaml) wraps the
common commands: `task ci` runs what CI runs, `task test` the tests, `task lint` the
linters, `task build:embedded` builds for Cortex-M and RISC-V, and `task build:avr` for the
ATmega328P (nightly with `rust-src`; release builds only, because LLVM runs out of AVR
registers compiling `core` unoptimized). `task` lists everything.
[CONTRIBUTING.md](https://github.com/sunsided/ssd1306/blob/main/CONTRIBUTING.md) describes
the setup, the code style and the branch and commit rules.

## Releasing

[release-plz](https://release-plz.dev/) keeps a release PR up to date on `main`. Both
published crates share one version. A merge of the release PR tags `ssd1306-ng` as `vX.Y.Z`
and `ssd1306-commands` as `ssd1306-commands-vX.Y.Z` and creates their GitHub Releases. Each
tag runs the publish workflow, which publishes its crate to crates.io via
[trusted publishing](https://crates.io/docs/trusted-publishing) (no API token in the
repository), and attaches the packaged `.crate` files, with
[build provenance attestations](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations),
to the GitHub Release.

## Code of Conduct

We abide by the [Contributor Covenant][cc] and ask that you do as well.

## License

Copyright © 2026 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/ssd1306/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/ssd1306/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/ssd1306/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

[cc]: https://contributor-covenant.org
