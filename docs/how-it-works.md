# How cleaning works

This page describes what Trace does to a file, how it checks the result, and where
the guarantees end. For how to use the app, see the [README](../README.md).

## Engine

Trace reads and writes metadata with [ExifTool](https://exiftool.org/) 13.59, which
is bundled with the app together with its own Perl runtime:

- On **Windows**, the runtime comes from the `exiftool-vendored.exe` package. Trace
  adds a UTF-8 application manifest so that installation paths with non-ASCII
  characters work.
- On **macOS and Linux**, Perl 5.42.3 is compiled from a checksum-verified CPAN source
  as a relocatable runtime.

Trace never uses a system Perl, `PATH`, `PERL5LIB` or `PERL5OPT`, or user modules.
Files are processed one at a time, with these limits:

| Limit | Value |
| --- | --- |
| File size | 200 MB |
| One ExifTool call | 60 seconds |
| ExifTool output | 4 MB |
| Folder scan depth | 8 levels |
| Files per folder scan | 2,000 (hidden items and symbolic links are skipped) |
| Preview of the original | 48 MB; otherwise the embedded JPEG thumbnail, if any |

## The pipeline

For each file:

1. **Read.** ExifTool lists every field. Trace sorts each field into a category:
   location, author, dates, device, description, camera settings, other, or
   technical. A field Trace does not recognise counts as potentially private.
2. **Hash.** ExifTool computes `ImageDataHash`, a SHA-256 of the image data only.
3. **Write to a temporary file** in the destination folder. Depending on the mode,
   Trace removes all metadata groups (`-all=`), or only the location fields. In
   decoy mode it removes and then writes invented values in the same call. The ICC
   profile, EXIF colour space and orientation are always written back.
4. **Verify.** The temporary file is read again:
   - The image hash must match the original.
   - No targeted field may remain. In decoy mode, the only private fields left must
     be the invented ones.
   - ExifTool must report no errors.
5. **Publish.**
   - *Copy beside* and *Copy to folder* move the verified file to a free name:
     `photo_clean.jpg`, then `photo_clean_1.jpg`, and so on. Existing files are
     never overwritten.
   - *Replace original* is described below.

If any step fails, the temporary file is deleted and nothing is saved. Stopping a
batch lets the current file finish and does not start the next one.

## Replacing the original

*Replace original* is available after a confirmation dialog. It goes through the
same pipeline, with these additional steps:

- **Before processing,** Trace records the file's size and modification time, and
  refuses read-only files.
- **Before swapping,** Trace checks the size and modification time again. If the
  file changed while it was being processed, the original is left alone.
- **The swap** is a single atomic rename of the verified temporary file over the
  original. The original's permissions and modification time are copied to it
  first.

No backup is kept, so the original metadata cannot be restored. Hard links to the
file keep pointing at the old content.

## Modes

### All private data

Removes every embedded metadata group, then restores the ICC profile, colour space
and orientation. The ICC profile is kept whole, and it can include descriptive text.

### Location only

Removes GPS tags and known structured place fields, such as the IPTC and XMP city,
country and sublocation. Addresses typed into comments or captions are not
recognised, and neither is text visible in the image.

### Replace with invented

First removes all private fields, then writes a plausible set. All files in one batch
share one invented "walk":

- **Device:** the same phone or camera for every shot, with make, model, lens and
  software version. The iOS version is one that existed on the shot's date.
- **Time:** shots a few minutes apart, in daylight, after the device's release date.
  The timezone offset is the city's real one for that date, daylight saving time
  included.
- **Place:** the same city for every shot, a few hundred metres apart, with altitude
  and a GPS UTC timestamp.
- **Camera settings:** exposure, aperture, ISO and focal length.

The generator is in `src/lib/decoy.ts`. The Rust side accepts only a typed
structure and validates every value: characters, date formats and ranges. It also
decides which tags are written, so the interface cannot write arbitrary tags.

Limits:

- Maker notes, thumbnails and sensor-specific fields are not faked, so forensic
  analysis can detect the substitution.
- The lists of devices, cities and iOS versions need occasional updates.
- GIF files are only cleaned in this mode.

## Format notes

| Format | Notes |
| --- | --- |
| JPEG, PNG, WebP | Fully supported. |
| TIFF | IFD0 is the image itself, so `-all=` cannot drop its descriptive tags. Trace removes Artist, Make, Software and similar tags by name. A minor ExifTool warning is accepted, and verification decides the result. The original is not previewed. |
| GIF | ExifTool has no image hash for GIF, so the tests compare image blocks and the app relies on the re-read. GIF has no EXIF orientation. |
| HEIC/HEIF, AVIF | Container structure (brands, properties, codec configuration) cannot be removed. QuickTime fields count as technical unless their names point to dates, device, author, place or description. HEIC is previewed on macOS only. The test fixture is an AVIF container with the `heic` brand; testing on real iPhone and Android photos is pending. |

## What Trace does not change

- The file name and file system timestamps (creation, access).
- NTFS alternate data streams and XMP sidecar files.
- Anything visible in the picture.
- Data hidden in ways ExifTool does not parse. The re-read checks only what ExifTool
  understands.
