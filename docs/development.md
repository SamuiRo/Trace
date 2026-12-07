# Development guide

This guide covers setup, tests, packaging, CI and the release process.

**Stack:** Tauri 2, Rust, Svelte 5, TypeScript, and ExifTool 13.59 bundled with a
private Perl runtime.

## Requirements

| Tool | Notes |
| --- | --- |
| Node.js 22+ and npm | Optional dependencies must be enabled: ExifTool comes from optional npm packages. |
| Rust stable | On Windows, use the MSVC toolchain. |
| [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) | See the per-platform notes below. |
| 7-Zip | Only for `verify:package` on Windows. |

Per-platform prerequisites:

- **Windows:** Microsoft C++ Build Tools with the Windows SDK, and WebView2.
  `mt.exe` from the SDK is used to add the UTF-8 manifest to the bundled Perl.
- **macOS and Linux:** the Tauri system packages, plus a C compiler, `make` and
  `tar`. The bundled Perl runtime is compiled locally.

The `tauri` script finds Rust in the default rustup folder even when your editor
has not picked up an updated `PATH`.

## Running the app

```sh
npm ci
npm run desktop:dev
```

`desktop:dev` runs two preparation steps before starting the app:

- `prepare:runtime` sets up the Perl runtime.
  - **Windows:** nothing to do, because Perl ships inside the ExifTool package.
  - **macOS and Linux:** downloads Perl 5.42.3 from CPAN, checks its pinned SHA-256,
    builds it with a relocatable `@INC`, runs Perl's tests and installs it into
    `.trace-cache/`. The first build takes a while; later runs reuse the verified
    cache.
- `prepare:engine` checks the full engine layout, including runtime and licences.
  It then runs ExifTool with an empty `PATH`, and only after that copies the engine
  into the app's resources. On Unix it also makes the copied files owner-writable,
  so that repeated builds can overwrite them.

### Interface only

To work on the interface without the desktop shell:

```sh
npm run dev
```

Open <http://127.0.0.1:1420/?demo> for sample data. File operations are disabled in
a plain browser, and the demo never activates in the desktop build.

## Tests and checks

Run `prepare:runtime` and `prepare:engine` (or `desktop:dev`) once before the Rust
tests.

```sh
npm run build                     # svelte-check + Vite build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run test:packaging            # Node tests for the packaging scripts
npm run verify:engine             # checks the prepared engine
```

The Rust tests run the real bundled ExifTool on small synthetic images in
`src-tauri/tests/fixtures/`, never on user files. They check:

- every format and every mode;
- paths with non-ASCII characters and spaces;
- that pixels and orientation are preserved;
- that existing files are never overwritten;
- that replacing a file in place keeps its modification time and refuses read-only
  files.

## Packaging

Build on the target OS and architecture. Cross-compiling and universal macOS
binaries are not supported.

```sh
npm run desktop:build                                                   # Windows
npm run desktop:build -- --config src-tauri/tauri.linux.conf.json       # Linux
npm run desktop:build -- --config src-tauri/tauri.macos.conf.json       # macOS
npm run package:portable                                                # Windows portable zip, after desktop:build
```

| Platform | Output | Details |
| --- | --- | --- |
| Windows x64 | NSIS `*-setup.exe` | Per-user installation. The WebView2 offline installer is included, so installation needs no network but the download is larger. |
| Windows x64 | `*_x64-portable.zip` | `Trace.exe`, `engine/`, licences and a README. Needs WebView2 already installed. Settings live in the user profile, not next to the exe. |
| macOS 11+ | `.app` and `.dmg` | Separate Apple Silicon and Intel builds. Ad-hoc signed; public distribution needs a Developer ID and notarisation. |
| Linux x64 | `.deb` and `.AppImage` | Built on Ubuntu 22.04. Compatibility with every distribution is not guaranteed. |

### Verifying a package

```sh
npm run verify:package -- src-tauri/target/release/bundle/nsis/Trace_0.3.0_x64-setup.exe
```

`verify:package` accepts an installer, portable zip, `.deb`, AppImage, `.app` or
`.dmg`, and must run on the package's own OS. It does the following:

1. Unpacks the package without installing it. NSIS installers and zips are
   extracted with 7-Zip. DMGs are mounted read-only. No registry entries, shortcuts
   or WebView changes are made.
2. Checks that there is exactly one engine and one app executable.
3. Copies the engine to a path that contains spaces and Cyrillic characters, then
   runs it with an empty `PATH`.
4. Runs the Rust cleaning tests against that copy, with deliberately broken Perl
   environment variables.
5. Writes a report with the package's SHA-256 to `.trace-cache/reports/`.

This verifies the package contents and the cleaning engine. It does not test the
installer wizard, SmartScreen or Gatekeeper, or the UI on a clean system.

## Continuous integration

[`.github/workflows/desktop.yml`](../.github/workflows/desktop.yml) runs on every
push and pull request. It runs on Windows x64, Linux x64, macOS arm64 and macOS x64,
and runs:

- the packaging tests;
- the runtime build;
- the frontend build;
- the Rust tests and Clippy.

All actions are pinned to commit SHAs, and jobs have read-only repository access.

To get test packages without a release, run **Desktop checks and test packages**
manually with `package = true`. The verified packages and reports are kept as
Actions artifacts for seven days.

## Releasing

1. Update the version in all of these files:
   - `package.json`
   - `package-lock.json`
   - `src-tauri/Cargo.toml`
   - `src-tauri/Cargo.lock`
   - `src-tauri/tauri.conf.json`
2. Add the release to [`CHANGELOG.md`](../CHANGELOG.md). Commit and push.
3. Tag and push the tag:

   ```sh
   git tag -a v0.4.0 -m "Trace 0.4.0"
   git push origin v0.4.0
   ```

4. [`.github/workflows/release.yml`](../.github/workflows/release.yml) then:
   - checks that the tag matches all version fields;
   - runs every check on all four platforms;
   - builds and verifies the packages;
   - attaches the packages and `SHA256SUMS.txt` to a **draft** release. Versions
     `0.x` and tags that contain `-` are marked as pre-releases.
5. Review the draft on GitHub and publish it.

Re-running the workflow for the same tag updates the draft's files. It refuses to
change a release that is already published. Only the job that creates the draft has
`contents: write`.

Packages are not code-signed. The release notes explain how to get past
SmartScreen and Gatekeeper.

## Project layout

```text
src/
  App.svelte              layout, keyboard shortcuts, drag and drop
  components/             Toolbar, FileList, Inspector, ActionBar, icons
  lib/
    queue.svelte.ts       read and clean queue
    settings.svelte.ts    persisted settings (mode, destination, theme, language)
    i18n.svelte.ts        English and Ukrainian interface text
    categories.ts         sorting fields into categories
    decoy.ts              generator for invented metadata
    api.ts                Tauri command wrappers
    demo.ts               sample data for the browser demo
  style.css               light and dark theme tokens
src-tauri/
  src/lib.rs              Tauri commands; tr! macro for backend messages
  src/metadata.rs         ExifTool adapter: formats, cleaning, verification, previews, folder scan
  tests/fixtures/         synthetic test images
scripts/                  engine and runtime preparation, packaging and verification
```

### Conventions

- **Interface text** lives in `src/lib/i18n.svelte.ts`. The `en` dictionary is typed
  against `uk`, so a missing translation fails the type check.
- **Backend messages** use `tr!("Ukrainian", "English", args…)`. The language follows
  the interface through the `set_language` command.
- **Colour meaning:**
  - green means an action;
  - amber means private data was found;
  - red means an error.

## Before a stable 1.0

- A full licence inventory for the dependencies.
- A wider test matrix for formats: ICC, transparency, animation, damaged files.
- Signed Windows installers, and notarised macOS builds.
- Testing installation and resource use on clean systems.
