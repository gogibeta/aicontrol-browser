import { sampleWebGL, getPossiblePairs } from '../../lib/aicontrol-js/webgl/sample.js';
import { LOW_RAM_PREFS } from '../../lib/aicontrol-js/utils.js';

describe('Performance & footprint optimizations', () => {
  test('sampleWebGL loads from pre-exported JSON without native sqlite', async () => {
    const sample = await sampleWebGL('lin');
    expect(sample).toBeDefined();
    expect(typeof sample).toBe('object');
    const pairs = await getPossiblePairs();
    expect(Array.isArray(pairs.lin)).toBe(true);
    expect(pairs.lin.length).toBeGreaterThan(0);
  });

  test('LOW_RAM_PREFS caps Gecko content processes and memory caches', () => {
    expect(LOW_RAM_PREFS['dom.ipc.processCount']).toBe(2);
    expect(LOW_RAM_PREFS['browser.sessionhistory.max_total_viewers']).toBe(0);
    expect(LOW_RAM_PREFS['browser.cache.memory.capacity']).toBe(32768);
    expect(LOW_RAM_PREFS['image.mem.discardable']).toBe(true);
  });
});
