import { createHash } from 'node:crypto';
import { cp, mkdir, readFile, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { PERL_VERSION, PERL_SHA256, RUNTIME_RECIPE, engineEnvironment } from './engine-layout.mjs';

if (process.platform === 'win32') {
  console.log('Windows: Perl is already included in exiftool-vendored.exe.');
  process.exit(0);
}
if (!['linux', 'darwin'].includes(process.platform)) throw new Error('Unsupported runtime platform');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cache = join(root, '.trace-cache');
const identity = `perl-${PERL_VERSION}-${process.platform}-${process.arch}-r${RUNTIME_RECIPE}`;
const prefix = join(cache, identity);
const info = { version: PERL_VERSION, sha256: PERL_SHA256, recipe: RUNTIME_RECIPE, platform: process.platform, arch: process.arch };
const infoPath = join(prefix, 'BUILD-INFO.json');
const environment = { ...process.env, LC_ALL: 'C', LANG: 'C' };
if (process.platform === 'darwin') environment.MACOSX_DEPLOYMENT_TARGET = '11.0';
for (const key of ['PERL5OPT', 'PERL5LIB', 'PERLLIB', 'PERL_LOCAL_LIB_ROOT']) delete environment[key];

function run(executable, args, cwd) {
  const result = spawnSync(executable, args, { cwd, env: environment, stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${executable} failed (${result.status})`);
}

async function checkRuntime() {
  const result = spawnSync(join(prefix, 'bin', 'perl'), ['-MConfig', '-MCompress::Zlib', '-MEncode', '-MJSON::PP', '-MFile::Temp', '-MTime::HiRes', '-e', 'die "not relocatable" unless $Config{userelocatableinc}; print $^V'], {
    env: engineEnvironment(), encoding: 'utf8', timeout: 30_000,
  });
  if (result.error || result.status !== 0 || result.stderr || result.stdout !== `v${PERL_VERSION}`) throw new Error(`Perl runtime check failed: ${result.error?.message ?? result.stderr ?? result.stdout}`);
}

if (existsSync(infoPath) && JSON.stringify(JSON.parse(await readFile(infoPath, 'utf8'))) === JSON.stringify(info)) {
  await checkRuntime();
  console.log(`Using cached relocatable Perl: ${prefix}`);
  process.exit(0);
}
await mkdir(cache, { recursive: true });
const archive = join(cache, `perl-${PERL_VERSION}.tar.gz`);
if (!existsSync(archive)) {
  const response = await fetch(`https://www.cpan.org/src/5.0/perl-${PERL_VERSION}.tar.gz`, { signal: AbortSignal.timeout(120_000) });
  if (!response.ok) throw new Error(`Perl download failed: ${response.status}`);
  await writeFile(archive, new Uint8Array(await response.arrayBuffer()));
}
const hash = createHash('sha256').update(await readFile(archive)).digest('hex');
if (hash !== PERL_SHA256) throw new Error('Perl source SHA-256 mismatch; remove the cached archive and retry');
const buildDirectory = join(cache, `${identity}-build`);
await mkdir(buildDirectory, { recursive: true });
run('tar', ['-xzf', archive, '--strip-components=1', '-C', buildDirectory], root);
const configure = ['Configure', '-des', `-Dprefix=${prefix}`, '-Duserelocatableinc', '-Uuseshrplib', '-Uinstallusrbinperl', '-Dman1dir=none', '-Dman3dir=none', '-Dinc_version_list=none', '-Dnoextensions=DB_File GDBM_File NDBM_File ODBM_File'];
if (process.platform === 'darwin') configure.push('-Dcc=clang', '-Accflags=-mmacosx-version-min=11.0', '-Aldflags=-mmacosx-version-min=11.0');
run('sh', configure, buildDirectory);
run('make', [`-j${Math.min(availableParallelism(), 4)}`], buildDirectory);
run('make', ['test'], buildDirectory);
run('make', ['install'], buildDirectory);
for (const file of ['Artistic', 'Copying']) await cp(join(buildDirectory, file), join(prefix, file));
await checkRuntime();
await writeFile(infoPath, `${JSON.stringify(info, null, 2)}\n`);
console.log(`Built relocatable Perl: ${prefix}`);
