# Solomon Systech SSD1306 OLED Controller Commands

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
[![Safety Dance][safety-image]][safety-link]
![MSRV][msrv-image]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A typed map of the SSD1306's command set.

The SSD1306 drives 128×64 monochrome OLED panels. The host only writes to it: an opcode
byte and up to six parameter bytes in command mode, and display data in data mode. This
crate provides the command codes (`Opcode`), typed commands with parameter bytes
(`Contrast`, `AddressingMode`, `ColumnAddress`, the scroll setups, ...) and the command
words that carry their parameter in the opcode byte (`StartLine`, `PageStart`,
`DisplayOn`, ...).

The types are typed commands of [`hardware-commands`]: each knows its opcode and encodes
its parameters.

```rust
use ssd1306_commands::hardware_commands::{Command as _, ToBits};
use ssd1306_commands::{ColumnAddress, StartLine, word};

// 21h: columns 32 to 95.
let window = ColumnAddress { start: 32, end: 95 };
assert_eq!(ColumnAddress::OPCODE, 0x21);
assert_eq!(window.to_bits(), [32, 95]);

// 40h-7Fh: the start line sits in the opcode byte.
assert_eq!(word(&StartLine::new(8)), 0x48);
```

Codes and layouts follow the SSD1306 datasheet (Rev 1.1).

[`hardware-commands`]: https://crates.io/crates/hardware-commands

## License

Copyright © 2026 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/ssd1306/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/ssd1306/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/ssd1306/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

[crates-image]: https://img.shields.io/crates/v/ssd1306-commands
[crates-link]: https://crates.io/crates/ssd1306-commands
[docs-image]: https://docs.rs/ssd1306-commands/badge.svg
[docs-link]: https://docs.rs/ssd1306-commands/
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
