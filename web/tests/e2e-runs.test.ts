// Each browser test file names its run on its first line (0.20's tiers and gaps, plans.md): the real server's alone, the
// stand-in's alone, or both. The gate's landing tier runs both (its browser step); a file naming none fails here, so none is
// run where it was never meant to be, nor left out of a run by its silence.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const mod = await import('../e2e/standinFiles.mjs');
const WEB = fileURLToPath(new URL('..', import.meta.url));
const read = (file: string) => readFileSync(join(WEB, file), 'utf8');
const files = () =>
  readdirSync(join(WEB, 'e2e'))
    .filter((f) => f.endsWith('.e2e.mjs'))
    .map((f) => `e2e/${f}`);
const first = (file: string) => read(file).split('\n')[0];

test('every e2e file names its run on its first line: real server, stand-in or both', () => {
  assert.equal(mod.BOTH, '// e2e: both', 'BOTH');
  const marks = [mod.REAL_SERVER, mod.STANDIN, mod.BOTH];
  const unnamed = files().filter((f) => !marks.some((m) => first(f).startsWith(m)));
  assert.deepEqual(unnamed, [], 'files naming no run');
});

test('a file naming both is in both runs', () => {
  const both = files().filter((f) => first(f).startsWith(mod.BOTH));
  assert.ok(both.length > 0, 'some file runs on both');
  for (const f of both) {
    assert.ok(mod.realServerFiles().includes(f), `${f}: the real server's run`);
    assert.ok(mod.standinFiles().includes(f), `${f}: the stand-in's run`);
  }
});
