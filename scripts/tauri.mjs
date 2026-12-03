import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';

// An already running desktop app may have inherited PATH before rustup was installed.
const cargoBin = join(homedir(), '.cargo', 'bin');
const env = { ...process.env };
const pathKey = Object.keys(env).find((key) => key.toLowerCase() === 'path');
const inheritedPath = pathKey ? env[pathKey] : '';
for (const key of Object.keys(env)) if (key.toLowerCase() === 'path') delete env[key];
env[process.platform === 'win32' ? 'Path' : 'PATH'] = [
  dirname(process.execPath), ...(existsSync(cargoBin) ? [cargoBin] : []), inheritedPath ?? '',
].join(delimiter);
const result = spawnSync(process.execPath, [
  'node_modules/@tauri-apps/cli/tauri.js', ...process.argv.slice(2),
], { stdio: 'inherit', env });
if (result.error) console.error(result.error.message);
process.exit(result.status ?? 1);
