# Changelog

All notable changes to Trace are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.1] - 2026-12-07

### Documentation

- Rewrote the README in English for users.
- Moved the technical details into [`docs/how-it-works.md`](docs/how-it-works.md)
  and [`docs/development.md`](docs/development.md).

## [0.3.0] - 2026-12-06

The first published release.

### Added

- English interface. The app starts in the system language, and the language can
  be switched from the toolbar. Backend messages are translated too.
- *Replace original* destination. The verified result atomically replaces the file
  itself, after a confirmation dialog. Read-only files are refused, and a file that
  changes during processing is left alone.
- Windows portable build (`*_x64-portable.zip`), attached to every release.

### Changed

- Removed explanatory text from the toolbar.

### Fixed

- Unix builds failed when the build ran a second time, because the copied Perl
  files were read-only.
- Package verification rejected AppImages with deep directory trees.

## [0.2.0] - 2026-12-06

Tagged but never published: the release build failed.

### Added

- Redesigned, compact interface with file previews and metadata grouped by
  category.
- TIFF, GIF, HEIC/HEIF and AVIF support.
- *Replace with invented* mode. Private metadata is replaced with a plausible,
  consistent fake device, time, place and camera settings.
- Tag-triggered release workflow. It builds and verifies packages for all four
  platforms and attaches them to a draft release with `SHA256SUMS.txt`.

## [0.1.0]

Internal prototype: the Tauri app, the bundled ExifTool engine, packaging scripts and
CI.

[Unreleased]: https://github.com/SamuiRo/Trace/compare/v0.3.1...HEAD
[0.3.1]: https://github.com/SamuiRo/Trace/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/SamuiRo/Trace/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/SamuiRo/Trace/releases/tag/v0.2.0
