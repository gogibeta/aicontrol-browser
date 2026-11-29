import { afterEach, describe, expect, test } from '@jest/globals';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'fs';
import { join } from 'path';
import { tmpdir } from 'os';
import { spawnSync } from 'child_process';
import { dirname } from 'path';
import { fileURLToPath } from 'url';
import { externalExecutableFromEnv } from '../postinstall.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const tempDirs = [];

function makeExecutable() {
  const dir = mkdtempSync(join(tmpdir(), 'aicontrol-postinstall-test-'));
  tempDirs.push(dir);
  const executable = join(dir, 'aicontrol-bin');
  writeFileSync(executable, '#!/bin/sh\nexit 0\n');
  chmodSync(executable, 0o755);
  return executable;
}

function postinstallTestEnv(overrides = {}) {
  const env = {};
  for (const name of [
    'PATH',
    'Path',
    'HOME',
    'USERPROFILE',
    'APPDATA',
    'LOCALAPPDATA',
    'TMPDIR',
    'TEMP',
    'TMP',
    'SystemRoot',
    'WINDIR',
    'ComSpec',
    'PATHEXT',
  ]) {
    if (process.env[name] !== undefined) env[name] = process.env[name];
  }
  return { ...env, ...overrides };
}

afterEach(() => {
  for (const dir of tempDirs.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

describe('postinstall external executable handling', () => {
  test('uses AICONTROL_EXECUTABLE before compatibility aliases', () => {
    expect(externalExecutableFromEnv({
      AICONTROL_EXECUTABLE: '/primary',
      AICONTROL_EXECUTABLE_PATH: '/compat',
    })).toEqual({ name: 'AICONTROL_EXECUTABLE', value: '/primary' });
  });

  test('uses the external executable when configured (no bundled download)', () => {
    const executable = makeExecutable();
    const result = spawnSync(process.execPath, ['postinstall.js'], {
      cwd: join(__dirname, '..'),
      encoding: 'utf8',
      env: postinstallTestEnv({
        AICONTROL_EXECUTABLE: executable,
        PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD: '1',
      }),
    });

    expect(result.status).toBe(0);
    expect(result.stdout).toContain('external Aicontrol bundle will be used');
    expect(result.stderr).toBe('');
  });
});
