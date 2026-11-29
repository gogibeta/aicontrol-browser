#!/usr/bin/env node
// External-only build: the Aicontrol browser is never downloaded here.
// It must be supplied as an external bundle via AICONTROL_EXECUTABLE.
// This script only verifies that the configured external executable exists
// and is executable; it never downloads anything.

import { accessSync, constants, existsSync, statSync } from 'node:fs';
import { homedir, platform } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const EXTERNAL_EXECUTABLE_ENV_VARS = [
  'AICONTROL_EXECUTABLE',
  'AICONTROL_EXECUTABLE_PATH',
];

function aicontrolCacheDir() {
  const home = homedir();
  const plat = platform();
  if (plat === 'darwin') return join(home, 'Library', 'Caches', 'aicontrol');
  if (plat === 'win32') {
    const base = process.env.LOCALAPPDATA || join(home, 'AppData', 'Local');
    return join(base, 'aicontrol', 'aicontrol', 'Cache');
  }
  return join(process.env.XDG_CACHE_HOME || join(home, '.cache'), 'aicontrol');
}

function warn(message) {
  process.stderr.write(`[aicontrol-browser] postinstall warning: ${message}\n`);
}

function fail(message) {
  warn(message);
  warn('The Aicontrol browser binary was not found.');
  warn('Set AICONTROL_EXECUTABLE to an Aicontrol bundle before starting the server.');
  process.exit(0);
}

export function externalExecutableFromEnv(env = process.env) {
  for (const name of EXTERNAL_EXECUTABLE_ENV_VARS) {
    const value = (env[name] || '').trim();
    if (value) return { name, value };
  }
  return null;
}

function assertExternalExecutable(path) {
  if (!existsSync(path)) fail(`external Aicontrol executable does not exist: ${path}`);
  const stat = statSync(path);
  if (!stat.isFile()) fail(`external Aicontrol executable is not a file: ${path}`);
  if (platform() !== 'win32') {
    try {
      accessSync(path, constants.X_OK);
    } catch {
      fail(`external Aicontrol executable is not executable: ${path}`);
    }
  }
}

export async function main() {
  const externalExecutable = externalExecutableFromEnv();
  if (externalExecutable) {
    assertExternalExecutable(externalExecutable.value);
    process.stdout.write(
      `[aicontrol-browser] postinstall: ${externalExecutable.name} is set; external Aicontrol bundle will be used.\n`
    );
    return;
  }

  const versionFile = join(aicontrolCacheDir(), 'version.json');
  if (existsSync(versionFile)) {
    process.stdout.write('[aicontrol-browser] postinstall: Aicontrol bundle already prepared in cache.\n');
    return;
  }

  fail('No external Aicontrol executable configured (AICONTROL_EXECUTABLE is not set).');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch(() => process.exit(0));
}
