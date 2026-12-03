import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { join, resolve, sep } from 'node:path';
import { engineEnvironment, engineInvocation, validateEngineLayout, EXIFTOOL_PACKAGE_VERSION } from './engine-layout.mjs';

test('engine environment removes inherited Perl hooks and all PATH casing variants', () => {
  const original = { PATH: 'developer-tools', Path: 'other-tools', PERL5OPT: '-MBadModule', PERL5LIB: '/user/modules', PERLLIB: '/modules', PERL_UNICODE: 'S', SystemRoot: 'C:\\Windows' };
  const env = engineEnvironment(original);
  assert.equal(Object.keys(env).filter((key) => key.toLowerCase() === 'path').length, 1);
  assert.equal(env.PATH ?? env.Path, '');
  assert.equal(env.PERL5OPT, undefined);
  assert.equal(env.PERL5LIB, undefined);
  assert.equal(env.PERLLIB, undefined);
  assert.equal(env.PERL_UNICODE, undefined);
  assert.equal(env.SystemRoot, original.SystemRoot);
  assert.equal(original.PERL5OPT, '-MBadModule');
});

test('Unix workers use an explicit bundled executable rather than system Perl', () => {
  const root = resolve('Збірка Trace');
  for (const platform of ['linux', 'darwin']) {
    const invocation = engineInvocation(root, platform);
    assert.equal(invocation.executable, join(root, 'runtime', 'bin', 'perl'));
    assert.equal(invocation.args[0], join(root, 'bin', 'exiftool'));
  }
});

test('incomplete or wrong-architecture packages are rejected', async () => {
  const cache = resolve('.trace-cache');
  await mkdir(cache, { recursive: true });
  const directory = await mkdtemp(join(cache, 'test-layout-'));
  try {
    await writeFile(join(directory, 'engine-info.json'), JSON.stringify({ platform: process.platform, arch: 'incorrect-architecture', exiftoolPackageVersion: EXIFTOOL_PACKAGE_VERSION }));
    await assert.rejects(validateEngineLayout(directory), /expected/u);
    await writeFile(join(directory, 'engine-info.json'), JSON.stringify({ platform: process.platform, arch: process.arch, exiftoolPackageVersion: EXIFTOOL_PACKAGE_VERSION }));
    await assert.rejects(validateEngineLayout(directory), /ENOENT/u);
  } finally {
    assert.ok(resolve(directory).startsWith(cache + sep));
    await rm(directory, { recursive: true, force: true });
  }
});
