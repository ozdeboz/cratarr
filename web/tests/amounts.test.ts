// A track's length and a file's size are written one way wherever they show (0.20.2, the audit of 2026-12-24; lib/core/amounts): one
// track read 2:59, 2:60 or 2:00 by where it was shown, and one file 8 MB, 8.0 MB or 8.4 MB. Red first: each place its own way.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';

const { clockText, sizeText } = await import('../src/lib/core/amounts.ts');

test('a length is its whole seconds: never 2:60, never a minute short', () => {
  const said: [number, string][] = [[0, '0:00'], [59.9, '0:59'], [179.6, '2:59'], [180, '3:00'], [3599.7, '59:59'], [3661, '1:01:01'], [36_000, '10:00:00']];
  for (const [secs, text] of said) assert.equal(clockText(secs), text, String(secs));
});

test('a size goes in steps of a thousand, one decimal under a hundred', () => {
  const said: [number, string][] = [[0, '0 kB'], [400, '1 kB'], [48_300, '48.3 kB'], [8_400_000, '8.4 MB'], [34_000_000, '34 MB'], [239_400_000, '239 MB'], [999_960_000, '1 GB'], [9.4e9, '9.4 GB'], [1.25e12, '1.3 TB'], [4000e12, '4000 TB']];
  for (const [bytes, text] of said) assert.equal(sizeText(bytes), text, String(bytes));
});

test('no page writes a length or a size its own way', () => {
  const root = new URL('../src/', import.meta.url);
  const files = readdirSync(root, { recursive: true, encoding: 'utf8' }).filter((f) => /\.(ts|svelte)$/.test(f) && !/lib[\\/](core[\\/]amounts\.ts|visuals|wasm|generated)/.test(f));
  assert.ok(files.length > 300, `the page's files: ${files.length}`);
  const own = /% ?60\)?\)?\.?.{0,12}padStart|1048576|\/ ?1e(6|9|12)\)\.toFixed|\/ ?1e(6|9|12)\)\} ?[MGT]B/;
  const found = files.flatMap((f) => readFileSync(new URL(f.replaceAll('\\', '/'), root), 'utf8').split('\n').flatMap((l, i) => (own.test(l) ? [`${f}:${i + 1} ${l.trim().slice(0, 120)}`] : [])));
  assert.deepEqual(found, []);
});
