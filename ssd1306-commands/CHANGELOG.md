# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]



## [0.1.0](https://github.com/sunsided/ssd1306/releases/tag/ssd1306-commands-v0.1.0) - 2026-12-17

### Added

- The SSD1306 command codes (`Opcode`) with their parameter counts and a decoder.
- Typed commands with parameter bytes on `hardware-commands`: `Contrast`, `AddressingMode`,
  `ColumnAddress`, `PageAddress`, `MultiplexRatio`, `DisplayOffset`, `ClockDivide`,
  `Precharge`, `ComPins`, `VcomhLevel`, `ChargePump`, `ScrollRight`, `ScrollLeft`,
  `ScrollVerticalRight`, `ScrollVerticalLeft` and `VerticalScrollArea`.
- Command words (`DisplayOn`, `Inverse`, `EntireDisplayOn`, `SegmentRemap`,
  `ComScanReversed`, `StartLine`, `PageStart`, `LowerColumn`, `HigherColumn`) and `word`
  to combine them with their opcode.
- The I²C control bytes (`I2C_COMMAND_STREAM`, `I2C_DATA_STREAM`).
