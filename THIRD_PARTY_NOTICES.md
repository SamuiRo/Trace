# Third-party components

Trace's own source code is licensed under MIT. Bundled third-party components
retain their original licenses; Trace's MIT license does not replace them.

## ExifTool

ExifTool by Phil Harvey: https://exiftool.org/ and https://github.com/exiftool/exiftool

Distributed under the same terms as Perl (Perl Artistic License or GPL).
Trace retains the executable and support files supplied by
`exiftool-vendored.exe` / `exiftool-vendored.pl`, version 13.59.3.
These packages contain upstream patches from PhotoStructure, retained under
`engine/patches`; Trace applies no further changes to ExifTool itself.
On Windows, Trace also creates `trace-perl.exe`, a distinctly named copy of the
vendor's `perl.exe`, with a merged UTF-8 `activeCodePage` application manifest.
This fixes non-ASCII installation paths on Windows 10 version 1903 and newer.
Interpreter code is unchanged; the original executable, original manifest,
added manifest and modification notice are retained in the engine package.
Original license, copyright and packaging notices are retained in the bundled
`engine` directory. The Windows package includes its Perl runtime and support files.

Package sources: https://github.com/photostructure/exiftool-vendored.exe and
https://github.com/photostructure/exiftool-vendored.pl

## Bundled Perl on macOS and Linux

The Unix build recipe compiles an unmodified Perl 5.42.3 source distribution
as a relocatable, non-shared-libperl runtime. Original `Artistic` and `Copying`
licenses are retained in `engine/runtime`. Build metadata is recorded in
`engine/runtime/BUILD-INFO.json`.

Source: https://www.cpan.org/src/5.0/perl-5.42.3.tar.gz
SHA-256: `1137740985837b5cdf15f0cfab932279dcb4352f912fed6fc144e8b4f0823627`
Checksum source: https://www.cpan.org/src/5.0/perl-5.42.3.tar.gz.sha256.txt

Before a public release, audit the exact packaged dependency tree, retain its
license files, and generate the complete third-party license inventory.
The Unix build recipe and unsigned test packages still require native CI and
clean-system validation. Test artifact generation does not constitute a release.
