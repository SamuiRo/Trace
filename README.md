# Trace

[![Desktop checks](https://github.com/SamuiRo/Trace/actions/workflows/desktop.yml/badge.svg)](https://github.com/SamuiRo/Trace/actions/workflows/desktop.yml)
[![Latest release](https://img.shields.io/github/v/release/SamuiRo/Trace?include_prereleases)](https://github.com/SamuiRo/Trace/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Trace is a desktop app for Windows, macOS and Linux. It shows the metadata hidden
in your photos, then removes it or replaces it with invented values. Location,
author, camera and timestamps are covered. Everything runs on your computer: there
are no servers, accounts or telemetry.

> **Status: early release (0.x).** Trace works and is tested on every build, but the
> packages are not code-signed yet. Read [Limitations](#limitations) before relying
> on it for anything sensitive.

## Contents

- [Features](#features)
- [Download](#download)
- [Using Trace](#using-trace)
- [What gets removed](#what-gets-removed)
- [Limitations](#limitations)
- [Building from source](#building-from-source)
- [Documentation](#documentation)
- [License](#license)

## Features

- **See what a photo reveals.** Fields are grouped into location, author and rights,
  dates, device and software, description, camera settings and technical data.
  You can search across all of them.
- **Three cleaning modes:**
  - *All private data* removes GPS, author, device, dates, comments and other
    embedded fields.
  - *Location only* removes GPS and known place fields and keeps everything else.
  - *Replace with invented* writes a plausible but fake device, date, place and
    camera settings in place of the real ones.
- **Choose where results go:**
  - *Copy beside* saves the result as `photo_clean.jpg` next to the original.
  - *Copy to folder* saves copies in a separate folder.
  - *Replace original* overwrites the file itself, after you confirm.
- **Every result is verified.** The image data is hashed before and after cleaning,
  and the file is read again to look for any field that should be gone. If a check
  fails, the result is not saved.
- **Formats:** JPEG, PNG, WebP, TIFF, GIF, HEIC/HEIF and AVIF.
- **Batch work:** drop files or whole folders. Folders are scanned with their
  subfolders. You can stop a batch at any time and retry failed files.
- **Interface in English and Ukrainian**, with light and dark themes. Trace starts in
  your system language, and your choices are remembered.

## Download

Get the latest build from the [Releases page](https://github.com/SamuiRo/Trace/releases).
Each release includes `SHA256SUMS.txt`, which you can use to check the files.

| Platform | File | Notes |
| --- | --- | --- |
| Windows 10 1903+ x64 | `Trace_<version>_x64-setup.exe` | Installs for the current user only and needs no admin rights. Includes WebView2. |
| Windows 10 1903+ x64, portable | `Trace_<version>_x64-portable.zip` | Unpack anywhere and run `Trace.exe`. Needs WebView2, which Windows 11 and updated Windows 10 already have. |
| macOS 11+, Apple Silicon | `Trace_<version>_aarch64.dmg` | |
| macOS 11+, Intel | `Trace_<version>_x64.dmg` | |
| Linux x64 | `Trace_<version>_amd64.deb` or `.AppImage` | Built on Ubuntu 22.04. Needs WebKitGTK 4.1. |

No other software is needed: ExifTool and its Perl runtime are bundled with the app.

**Unsigned builds.** Your system will warn you the first time you open Trace:

- **Windows:** SmartScreen blocks the first launch. Click **More info**, then **Run anyway**.
- **macOS:** right-click the app and choose **Open**. You can also allow it in
  **System Settings → Privacy & Security**.

## Using Trace

1. Drop photos or folders onto the window, or use **Add files** or **Add folder**.
2. Select a file to see its preview and metadata. The list marks files that contain
   private data or a location.
3. Under **Data**, choose a mode. Under **Result**, choose where the output goes.
4. Click **Clean**. A summary shows what was removed or written for each file.

Originals are never touched unless you choose **Replace original**. In that mode
there is no backup, so the original metadata cannot be restored.

### Keyboard shortcuts

On macOS, use <kbd>⌘</kbd> instead of <kbd>Ctrl</kbd>.

| Keys | Action |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | Add files |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>O</kbd> | Add a folder |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Clean |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Select the previous or next file |
| <kbd>Delete</kbd> | Remove the selected file from the list |
| <kbd>Esc</kbd> | Stop after the current file |

## What gets removed

| Kept | Removed in *All private data* |
| --- | --- |
| Pixels: verified unchanged by hash | GPS coordinates and place names |
| Colour profile (ICC) and colour space | Author, copyright, owner |
| Orientation (except GIF, which has none) | Capture and modification dates |
| File name and file system dates | Camera, lens, phone model and software |
| | Titles, descriptions, comments, keywords |
| | Camera settings and unknown embedded fields |

*Location only* removes just the first row of the right column. *Replace with
invented* removes the whole column and writes a consistent fake set: one device, one
city, and shots a few minutes and a few hundred metres apart. Dates, timezone and OS
versions match the chosen device and city.

See [How cleaning works](docs/how-it-works.md) for the full details.

## Limitations

- **Metadata only.** Faces, street signs, screens or reflections in the picture
  itself are not changed, and neither is the file name.
- **ExifTool's view.** Verification covers everything ExifTool can read. It is not an
  independent audit of every byte in the file.
- **The colour profile is kept whole.** An ICC profile can contain descriptive text.
- **Invented metadata is not forensic-proof.** Maker notes, thumbnails and
  sensor-specific fields are not faked, so expert analysis can detect the
  substitution. GIF files are only cleaned in this mode.
- **Not covered:** XMP sidecar files, NTFS alternate data streams and file system
  timestamps.
- **Hard links** to a replaced file keep pointing at the old version.
- **Limits:** files up to 200 MB. Folder scans go up to 8 levels deep and 2,000
  files, and skip hidden items and symbolic links.
- **HEIC tests use synthetic files.** Testing on real iPhone and Android photos is
  still pending.

## Building from source

You need Node.js 22+, stable Rust, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/)
for your platform. On Windows, that means the MSVC Build Tools with the Windows SDK
and WebView2.

```sh
npm ci
npm run desktop:dev     # run the app in development mode
npm run desktop:build   # build installers into src-tauri/target/release/bundle
```

To preview the interface in a browser with sample data, run `npm run dev` and open
<http://127.0.0.1:1420/?demo>.

Tests, packaging and the release process are covered in the
[development guide](docs/development.md).

## Documentation

- [How cleaning works](docs/how-it-works.md): the pipeline, verification, format notes and invented metadata.
- [Development guide](docs/development.md): setup, tests, packaging, CI, releases and project layout.
- [Changelog](CHANGELOG.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)

## License

Trace's own code is released under the [MIT License](LICENSE).

The bundled [ExifTool](https://exiftool.org/) by Phil Harvey and the bundled Perl
runtime keep their own licenses (Perl Artistic License or GPL). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
