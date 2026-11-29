import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const read = file => readFileSync(path.join(rootDir, file), 'utf8');

function capture(source, pattern, file) {
  const match = source.match(pattern);
  assert.ok(match, `Could not find Aicontrol version in ${file}`);
  return match[1];
}

describe('Aicontrol release defaults', () => {
  test('match across Dockerfile, Dockerfile.ci, Makefile and build.ps1', () => {
    // External-only build: there is no bundled download module any more, so
    // the pinned browser version lives in these four files and they must all
    // agree with each other.
    const defaults = [
      ['Dockerfile', /ARG AICONTROL_VERSION=([^\s]+)/, /ARG AICONTROL_RELEASE=([^\s]+)/],
      ['Dockerfile.ci', /ARG AICONTROL_VERSION=([^\s]+)/, /ARG AICONTROL_RELEASE=([^\s]+)/],
      ['Makefile', /^VERSION\s*\?=\s*([^\s]+)/m, /^RELEASE\s*\?=\s*([^\s]+)/m],
      [
        'build.ps1',
        /\$AicontrolVersion\s*=\s*'([^']+)'/,
        /\$AicontrolRelease\s*=\s*'([^']+)'/,
      ],
    ];

    let version;
    let release;
    for (const [file, versionPattern, releasePattern] of defaults) {
      const source = read(file);
      const fileVersion = capture(source, versionPattern, file);
      const fileRelease = capture(source, releasePattern, file);
      if (version === undefined) {
        version = fileVersion;
        release = fileRelease;
      } else {
        assert.equal(fileVersion, version, `${file} version`);
        assert.equal(fileRelease, release, `${file} release`);
      }
    }
  });
});
