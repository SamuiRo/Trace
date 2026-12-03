import { cp, readdir, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

async function findManifestTool() {
  if (process.env.TRACE_MT && existsSync(process.env.TRACE_MT)) return process.env.TRACE_MT;
  const sdkRoots = [process.env.WindowsSdkDir, join(process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)', 'Windows Kits', '10')].filter(Boolean);
  for (const root of sdkRoots) {
    const bin = join(root, 'bin');
    const entries = await readdir(bin, { withFileTypes: true }).catch(() => []);
    for (const entry of entries.sort((a, b) => b.name.localeCompare(a.name, undefined, { numeric: true }))) {
      const tool = join(bin, entry.name, 'x64', 'mt.exe');
      if (entry.isDirectory() && existsSync(tool)) return tool;
    }
  }
  throw new Error('Windows SDK mt.exe is missing. Install the Windows SDK with C++ Build Tools, or set TRACE_MT.');
}

export async function prepareWindowsRuntime(directory) {
  const mt = await findManifestTool();
  const runtime = join(directory, 'bin', 'exiftool_files');
  const executable = join(runtime, 'trace-perl.exe');
  const originalManifest = join(directory, 'patches', 'trace-perl-original.manifest');
  const utf8Manifest = join(directory, 'patches', 'trace-perl-utf8.manifest');
  // Retain the vendor executable. Only the distinctly named worker gets the
  // UTF-8 process manifest; original privileges and dependencies are merged.
  await cp(join(runtime, 'perl.exe'), executable);
  await cp(join(dirname(fileURLToPath(import.meta.url)), 'windows-utf8.manifest'), utf8Manifest);
  for (const args of [
    ['-nologo', `-inputresource:${executable};#1`, `-out:${originalManifest}`],
    ['-nologo', '-manifest', originalManifest, utf8Manifest, `-outputresource:${executable};#1`],
  ]) {
    const result = spawnSync(mt, args, { encoding: 'utf8', windowsHide: true });
    if (result.error || result.status !== 0) throw new Error(`Embedding the UTF-8 worker manifest failed: ${result.error?.message ?? result.stdout + result.stderr}`);
  }
  await writeFile(join(directory, 'patches', 'TRACE-WINDOWS-RUNTIME.md'), 'Trace adds a UTF-8 activeCodePage process manifest to trace-perl.exe, a renamed copy of the vendored perl.exe. The vendor executable, original manifest, licenses, and added manifest are retained. No Perl interpreter source or ExifTool source is changed. Requires Windows 10 version 1903 or newer.\n');
}
