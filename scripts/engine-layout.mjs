import { access, readFile } from 'node:fs/promises';
import { constants } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

export const EXIFTOOL_PACKAGE_VERSION = '13.59.3';
export const PERL_VERSION = '5.42.3';
export const PERL_SHA256 = '1137740985837b5cdf15f0cfab932279dcb4352f912fed6fc144e8b4f0823627';
export const RUNTIME_RECIPE = 1;

export function engineInvocation(directory, platform = process.platform) {
  if (platform === 'win32') {
    const cwd = join(directory, 'bin', 'exiftool_files');
    return { executable: join(cwd, 'trace-perl.exe'), args: ['exiftool.pl'], cwd };
  }
  return { executable: join(directory, 'runtime', 'bin', 'perl'), args: [join(directory, 'bin', 'exiftool')], cwd: directory };
}

export function engineEnvironment(environment = process.env) {
  const env = { ...environment, LC_ALL: 'C', LC_CTYPE: 'C', LANG: 'C' };
  for (const key of Object.keys(env)) {
    if (['PERL5OPT', 'PERL5LIB', 'PERLLIB', 'PERL_UNICODE', 'PERL_LOCAL_LIB_ROOT'].includes(key.toUpperCase())) delete env[key];
    if (key.toLowerCase() === 'path') delete env[key];
  }
  // The engine must work without developer tools or a system Perl on PATH.
  env[process.platform === 'win32' ? 'Path' : 'PATH'] = '';
  return env;
}

export async function validateEngineLayout(directory, { platform = process.platform, arch = process.arch } = {}) {
  const manifest = JSON.parse(await readFile(join(directory, 'engine-info.json'), 'utf8'));
  if (manifest.platform !== platform || manifest.arch !== arch) throw new Error(`Engine is ${manifest.platform}/${manifest.arch}; expected ${platform}/${arch}`);
  if (manifest.exiftoolPackageVersion !== EXIFTOOL_PACKAGE_VERSION) throw new Error('Unexpected ExifTool version');
  const invocation = engineInvocation(directory, platform);
  const files = platform === 'win32'
    ? ['bin/exiftool_files/perl.exe', 'bin/exiftool_files/trace-perl.exe', 'bin/exiftool_files/perl532.dll', 'bin/exiftool_files/exiftool.pl', 'bin/exiftool_files/lib/Image/ExifTool.pm', 'LICENSE', 'bin/exiftool_files/LICENSE', 'bin/exiftool_files/Licenses_Strawberry_Perl.zip', 'patches/trace-perl-original.manifest', 'patches/trace-perl-utf8.manifest']
    : ['runtime/bin/perl', 'runtime/Artistic', 'runtime/Copying', 'runtime/BUILD-INFO.json', 'bin/exiftool', 'bin/lib/Image/ExifTool.pm', 'LICENSE'];
  for (const file of files) await access(join(directory, file), constants.R_OK);
  if (platform !== 'win32') {
    await access(invocation.executable, constants.X_OK);
    const info = JSON.parse(await readFile(join(directory, 'runtime', 'BUILD-INFO.json'), 'utf8'));
    if (info.version !== PERL_VERSION || info.sha256 !== PERL_SHA256 || info.recipe !== RUNTIME_RECIPE || info.platform !== platform || info.arch !== arch) throw new Error('Bundled Perl does not match the pinned runtime recipe');
  }
  return manifest;
}

export function runEngine(directory, args, options = {}) {
  const invocation = engineInvocation(directory);
  if (args.some((argument) => /[\r\n]/u.test(argument))) throw new Error('Newlines in arguments are unsupported');
  const result = spawnSync(invocation.executable, [...invocation.args, '-config', '', '-charset', 'filename=UTF8', '-@', '-'], {
    cwd: invocation.cwd, input: `${args.join('\n')}\n`, encoding: 'utf8', env: engineEnvironment(),
    timeout: 60_000, maxBuffer: 4 * 1024 * 1024, windowsHide: true, ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0 || result.stderr.trim()) throw new Error(`ExifTool failed: ${result.stderr || result.stdout}`);
  return result.stdout;
}
