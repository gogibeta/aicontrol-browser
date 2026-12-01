import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sampleWebGL } from '../../lib/aicontrol-js/webgl/sample.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const pkg = JSON.parse(readFileSync(join(__dirname, '..', '..', 'package.json'), 'utf8'));

describe('Zero native SQLite/XML runtime bindings', () => {
  test('package.json does not require better-sqlite3 or xml2js at runtime', () => {
    expect(pkg.dependencies['better-sqlite3']).toBeUndefined();
    expect(pkg.dependencies['xml2js']).toBeUndefined();
    expect(pkg.dependencies['swagger-jsdoc']).toBeUndefined();
  });

  test('sampleWebGL resolves cleanly from pre-exported JSON across OS targets', async () => {
    for (const os of ['lin', 'win', 'mac']) {
      const sample = await sampleWebGL(os);
      expect(sample).toBeDefined();
      expect(typeof sample).toBe('object');
    }
  });
});
