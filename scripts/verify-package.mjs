import { createHash, randomUUID } from 'node:crypto';
import { cp, mkdir, readFile, readdir, rm, stat, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, dirname, extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { runEngine, validateEngineLayout } from './engine-layout.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cache = join(root, '.trace-cache');
const artifact = resolve(process.argv[2] ?? (() => { throw new Error('Usage: npm run verify:package -- <installer.exe | portable.zip | package.deb | app.AppImage | Trace.app | disk.dmg>'); })());
const workspace = join(cache, `package-${randomUUID()}`);
const extracted = join(workspace, 'extracted');
const relocated = join(workspace, 'Перевірка Trace з пробілами', 'engine');

function execute(executable, args, options = {}) {
  const result = spawnSync(executable, args, { cwd: root, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, timeout: 600_000, windowsHide: true, ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${executable} failed (${result.status}):\n${result.stdout}\n${result.stderr}`);
  return result;
}

// Symbolic links are not followed, so this bound only guards against a broken
// archive. AppImages bundle GTK/WebKit data trees that go well past 12 levels.
const MAX_DEPTH = 40;

async function walk(directory, depth = 0) {
  if (depth > MAX_DEPTH) throw new Error(`Unexpected package directory depth: ${directory}`);
  const result = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) result.push(...await walk(path, depth + 1));
    else if (entry.isFile()) result.push(path);
  }
  return result;
}

await mkdir(extracted, { recursive: true });
let mounted = false;
try {
  const extension = extname(artifact).toLowerCase();
  if ((extension === '.exe' || extension === '.zip') && process.platform === 'win32') {
    const candidates = [process.env.TRACE_7ZIP, join(process.env.ProgramFiles ?? 'C:\\Program Files', '7-Zip', '7z.exe'), 'C:\\Program Files\\7-Zip\\7z.exe'];
    const sevenZip = candidates.find((candidate) => candidate && existsSync(candidate));
    if (!sevenZip) throw new Error('7-Zip is required for package verification (development/CI only); set TRACE_7ZIP.');
    // Extracting NSIS (or the portable zip) does not install it, run WebView setup, or change the registry.
    execute(sevenZip, ['x', artifact, `-o${extracted}`, '-y']);
  } else if (extension === '.deb' && process.platform === 'linux') {
    execute('dpkg-deb', ['--extract', artifact, extracted]);
  } else if (extension === '.appimage' && process.platform === 'linux') {
    execute(artifact, ['--appimage-extract'], { cwd: extracted });
  } else if (extension === '.app' && process.platform === 'darwin') {
    await cp(artifact, join(extracted, 'Trace.app'), { recursive: true, dereference: true });
  } else if (extension === '.dmg' && process.platform === 'darwin') {
    execute('hdiutil', ['attach', '-readonly', '-nobrowse', '-noautoopen', '-mountpoint', extracted, artifact]);
    mounted = true;
  } else { throw new Error('Verify this artifact on its own operating system.'); }
  const files = await walk(extracted);
  const manifests = files.filter((file) => file.endsWith(`${sep}engine-info.json`));
  if (manifests.length !== 1) throw new Error(`Expected exactly one bundled engine, found ${manifests.length}`);
  const appName = process.platform === 'win32' ? 'trace.exe' : 'trace';
  if (!files.some((file) => file.split(sep).pop()?.toLowerCase() === appName)) throw new Error('Application executable is missing');
  await cp(dirname(manifests[0]), relocated, { recursive: true, dereference: true });
  const manifest = await validateEngineLayout(relocated);
  const version = runEngine(relocated, ['-ver']).trim();
  console.log(`Extracted and relocated ExifTool ${version}; running the Rust cleaning tests against the packaged engine…`);

  const cargoBin = join(homedir(), '.cargo', 'bin');
  const cargoPath = join(cargoBin, process.platform === 'win32' ? 'cargo.exe' : 'cargo');
  const env = { ...process.env, TRACE_TEST_ENGINE_DIR: relocated, PERL5OPT: '-MTraceShouldNeverLoad', PERL5LIB: join(workspace, 'nonexistent-modules') };
  const pathKey = Object.keys(env).find((key) => key.toLowerCase() === 'path');
  const inheritedPath = pathKey ? env[pathKey] : '';
  for (const key of Object.keys(env)) if (key.toLowerCase() === 'path') delete env[key];
  env[process.platform === 'win32' ? 'Path' : 'PATH'] = `${cargoBin}${delimiter}${inheritedPath ?? ''}`;
  const tests = execute(existsSync(cargoPath) ? cargoPath : 'cargo', ['test', '--locked', '--manifest-path', 'src-tauri/Cargo.toml', '--lib', 'metadata::tests::', '--', '--test-threads=1'], { env });
  console.log(tests.stdout.trim());
  const report = {
    artifact, platform: process.platform, arch: process.arch, engine: manifest,
    sha256: (await stat(artifact)).isFile() ? createHash('sha256').update(await readFile(artifact)).digest('hex') : null,
    relocatedPathContainsUnicodeAndSpaces: true, engineRunsWithEmptyPath: true,
    ignoresInjectedPerlOptions: true, cleaningTestsPassed: true,
  };
  const reportDirectory = join(cache, 'reports');
  await mkdir(reportDirectory, { recursive: true });
  const reportPath = join(reportDirectory, `package-${process.platform}-${process.arch}-${extension.slice(1)}.json`);
  await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`);
  console.log(`Package verification passed. Report: ${reportPath}`);
} finally {
  // Never recursively clean a mounted disk image. Failed detach leaves the
  // temporary directory for manual inspection instead of traversing the mount.
  if (mounted) execute('hdiutil', ['detach', extracted]);
  const absolute = resolve(workspace);
  if (!absolute.startsWith(`${resolve(cache)}${sep}`)) throw new Error('Unsafe package cleanup path');
  await rm(absolute, { recursive: true, force: true });
}
