# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2](https://github.com/sunsided/ssd1306/compare/v0.1.1...v0.1.2) - 2026-12-17

### Added

- `render` feature with `Ssd1306::render`: draws a full screen with a 128-byte `Band` per page, in screen
  coordinates, and sends only the pages that changed since the last frame. `Renderer`
  holds the band and a 16-bit checksum per page (145 bytes on AVR). With the `embedded-graphics`
  feature, `Band` is a `DrawTarget`. Off by default; without it, the driver is as small as
  before.
- An "Effects" section in the crate docs: flash, shake and fade with one command each.

## [0.1.1](https://github.com/sunsided/ssd1306/compare/v0.1.0...v0.1.1) - 2026-12-17

### Fixed

- `fill` and `clear` cover all 8 GDDRAM pages, also on 128×32 panels, so a start line,
  display offset or vertical scroll no longer shows stale content.
- `start_scroll` returns `Error::OutOfBounds` for an end page before the start page or
  below the panel, instead of sending the range to the chip.

## [0.1.0](https://github.com/sunsided/ssd1306/releases/tag/v0.1.0) - 2026-12-17

### Added

- `Ssd1306` driver for 128×64 and 128×32 modules on I²C (`new`) and 4-wire SPI
  (`new_spi`), blocking on `embedded-hal` and, with the `async` feature, async on
  `embedded-hal-async` in `asynch`.
- `init`, `reset`, display on/off, contrast, inversion, rotation, start line, horizontal
  scrolling, and `send` / `send_word` for any typed command of `ssd1306-commands`.
- Buffer-less drawing into the display RAM: `draw`, `draw_page`, `fill`, `clear`.
- `Buffer` (`FullBuffer`, `PageBuffer`) in the display RAM layout and `flush`; with the
  `embedded-graphics` feature, `Buffer` is a `DrawTarget` for `BinaryColor`.
- `defmt` feature.
