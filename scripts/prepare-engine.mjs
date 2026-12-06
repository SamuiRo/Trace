import { chmod, cp, lstat, mkdir, readdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { randomUUID } from 'node:crypto';
import { EXIFTOOL_PACKAGE_VERSION, PERL_VERSION, RUNTIME_RECIPE, runEngine, validateEngineLayout } from './engine-layout.mjs';
import { prepareWindowsRuntime } from './windows-runtime.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const resources = join(root, 'src-tauri', 'resources');
const target = join(resources, 'engine');
const staging = join(resources, `.engine-stage-${randomUUID()}`);
const backup = join(resources, `.engine-previous-${randomUUID()}`);
const packageName = process.platform === 'win32' ? 'exiftool-vendored.exe' : 'exiftool-vendored.pl';
const source = join(root, 'node_modules', packageName);
if (process.platform === 'win32' && process.arch !== 'x64') throw new Error('The current Windows ExifTool package supports x64 builds only.');
// Validate inputs before touching the last working engine.
const packageInfo = JSON.parse(await readFile(join(source, 'package.json'), 'utf8'));
if (packageInfo.version !== EXIFTOOL_PACKAGE_VERSION) throw new Error('Unexpected ExifTool package version');
const runtime = join(root, '.trace-cache', `perl-${PERL_VERSION}-${process.platform}-${process.arch}-r${RUNTIME_RECIPE}`);
if (process.platform !== 'win32') {
  try { await readFile(join(runtime, 'BUILD-INFO.json')); }
  catch { throw new Error('Bundled Perl is missing. Run npm run prepare:runtime first.'); }
}
/**
 * Perl installs its library read-only. Tauri copies resources into target/ on
 * every build, and a second build (clippy after tests) cannot overwrite them.
 */
async function addOwnerWrite(directory) {
  for (const entry of await readdir(directory, { recursive: true })) {
    const path = join(directory, entry);
    const info = await lstat(path);
    if (!info.isSymbolicLink()) await chmod(path, info.mode | 0o200);
  }
}

await mkdir(resources, { recursive: true });
let previousMoved = false;
try {
  await cp(source, staging, { recursive: true });
  if (process.platform === 'win32') await prepareWindowsRuntime(staging);
  if (process.platform !== 'win32') {
    await cp(runtime, join(staging, 'runtime'), { recursive: true, dereference: true });
    await addOwnerWrite(staging);
  }
  await writeFile(join(staging, 'engine-info.json'), `${JSON.stringify({ platform: process.platform, arch: process.arch, exiftoolPackageVersion: EXIFTOOL_PACKAGE_VERSION, perlRuntime: process.platform === 'win32' ? 'vendored-windows' : PERL_VERSION }, null, 2)}\n`);
  await validateEngineLayout(staging);
  const version = runEngine(staging, ['-ver']).trim();
  if (version !== EXIFTOOL_PACKAGE_VERSION.split('.').slice(0, 2).join('.')) throw new Error('ExifTool version check failed');
  try { await rename(target, backup); previousMoved = true; }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  try { await rename(staging, target); }
  catch (error) { if (previousMoved) await rename(backup, target); throw error; }
  if (previousMoved) await rm(backup, { recursive: true, force: true }).catch(() => { console.warn(`Old engine still in use; close Trace before removing ${backup}`); });
  console.log(`Prepared and verified bundled ExifTool ${version}: ${target}`);
} finally {
  await rm(staging, { recursive: true, force: true });
}
