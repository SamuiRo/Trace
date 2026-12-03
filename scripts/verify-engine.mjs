import { resolve } from 'node:path';
import { runEngine, validateEngineLayout } from './engine-layout.mjs';

const directory = resolve(process.argv[2] ?? 'src-tauri/resources/engine');
const manifest = await validateEngineLayout(directory);
const version = runEngine(directory, ['-ver']).trim();
console.log(`Verified ${manifest.platform}/${manifest.arch}, ExifTool ${version}, without PATH or user Perl modules.`);
