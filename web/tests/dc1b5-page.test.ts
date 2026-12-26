// DC1b.5's page half left to the page lane (DC1b-5-REPORT.md): LK9's remaining dead list paths. Red first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const SRC = new URL('../src/', import.meta.url);
const read = (f: string) => readFileSync(new URL(f, SRC), 'utf8').replace(/\r\n/g, '\n');

test('LK9: the dead list paths left go; the fixed crate filter is live and stays', () => {
  assert.match(read('lib/lists/listFilter.svelte.ts'), /const STEPPED = \['library', 'playlists'\];/, 'Downloads has no filter: no step for one');
  const prefs = read('lib/core/prefs.svelte.ts');
  assert.doesNotMatch(prefs, /downloadsOrder|downloadsDown/, 'an order kept and read nowhere');
  // Not dead (SCENARIOS-DC1b LK9 said so): a fixed crate's panel opens the Filter sheet with its kind `crate`, which writes
  // `filters.crate`, and its conditions go to the server with the crate's rows.
  assert.match(read('lib/playlists/PlaylistView.svelte'), /conditionsFor\('crate'\)/);
});
