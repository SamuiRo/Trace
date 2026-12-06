// Windows portable build: Trace.exe with its bundled engine in one zip.
// Tauri looks for resources next to the executable, so unpacking the folder
// anywhere is enough. WebView2 must already be on the system (Windows 11 and
// updated Windows 10 have it).
import { cp, mkdir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

if (process.platform !== 'win32') throw new Error('The portable zip is built on Windows only.');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const release = join(root, 'src-tauri', 'target', 'release');
const { version } = JSON.parse(await readFile(join(root, 'package.json'), 'utf8'));
const outputDirectory = join(release, 'bundle', 'portable');
const staging = join(outputDirectory, 'Trace');
const archive = join(outputDirectory, `Trace_${version}_x64-portable.zip`);

const parts = [
  ['trace.exe', 'Trace.exe'],
  ['engine', 'engine'],
  ['LICENSE', 'LICENSE'],
  ['THIRD_PARTY_NOTICES.md', 'THIRD_PARTY_NOTICES.md'],
];
for (const [source] of parts) {
  if (!existsSync(join(release, source))) throw new Error(`Missing ${source} in ${release}. Run npm run desktop:build first.`);
}
if (!existsSync(join(release, 'engine', 'engine-info.json'))) throw new Error('The bundled engine is incomplete.');

await rm(outputDirectory, { recursive: true, force: true });
await mkdir(staging, { recursive: true });
for (const [source, target] of parts) await cp(join(release, source), join(staging, target), { recursive: true });
await writeFile(join(staging, 'README.txt'), [
  `Trace ${version} — portable build for Windows 10 1903+ x64`,
  '',
  'Unpack the whole folder anywhere and run Trace.exe. Keep the engine folder next to it.',
  'Trace needs Microsoft Edge WebView2, which Windows 11 and updated Windows 10 already include.',
  'If the window does not open, install the WebView2 Runtime from Microsoft or use the installer.',
  'Settings are kept in your Windows user profile, not in this folder.',
  '',
  'Розпакуйте всю теку будь-куди й запустіть Trace.exe. Тека engine має лишатися поруч.',
  'Потрібен Microsoft Edge WebView2: у Windows 11 та оновленій Windows 10 він уже є.',
  'Налаштування зберігаються у профілі користувача Windows, а не в цій теці.',
  '',
].join('\r\n'));

// Compress-Archive keeps Unicode names and ships with every supported Windows.
const quote = (path) => `'${path.replaceAll("'", "''")}'`;
const result = spawnSync('powershell.exe', [
  '-NoProfile', '-NonInteractive', '-Command',
  `$ErrorActionPreference = 'Stop'; Compress-Archive -Path ${quote(staging)} -DestinationPath ${quote(archive)} -CompressionLevel Optimal`,
], { stdio: 'inherit', windowsHide: true });
if (result.error) throw result.error;
if (result.status !== 0) throw new Error(`Compress-Archive failed (${result.status})`);
await rm(staging, { recursive: true, force: true });
console.log(`Portable build: ${archive} (${((await stat(archive)).size / 1024 / 1024).toFixed(1)} MB)`);
