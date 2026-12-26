// 0.18.12 (the owner 2026-12-07): a Bandcamp album no record holds (a row of its artist's Bandcamp list: Wonder Waltz (LCD57))
// offered Want in its sheet (lib/records/BandcampAlbumMenu's Discover group, lib/discover/DiscoverEntries) but not in its page's action row, beside
// Play, Shuffle, Play next and Add to queue: the row's Want came only from a catalogue record's entity (barActions' not-had rule).
// One path: the sheet's Want and the row's from one source (lib/bandcampWant), one rule for what it offers (wantPath's wantEntry).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { libText as read } from './harness/lib.ts';

test("a Bandcamp album's Want, or Requested, is one entry: a Discover suggestion's first, else its album's", async () => {
  const path = (await import('../src/lib/requests/wantPath.ts')) as Record<string, unknown>;
  assert.equal(typeof path.wantEntry, 'function', 'wantPath gives the entry');
  const wantEntry = path.wantEntry as (s: { asked: boolean; may: boolean } | null, o: { asked: boolean; may: boolean } | null) => unknown;
  assert.equal(wantEntry(null, null), null, 'neither known yet: none');
  assert.deepEqual(wantEntry(null, { asked: false, may: true }), { asked: false, may: true, of: 'album' });
  assert.deepEqual(wantEntry(null, { asked: false, may: false }), { asked: false, may: false, of: 'album' }, 'not allowed: shown, disabled');
  assert.deepEqual(wantEntry({ asked: true, may: true }, { asked: false, may: true }), { asked: true, may: true, of: 'suggestion' }, 'a suggestion first');
});

test("a Bandcamp album's action row takes its Want from the one source its sheet does", () => {
  const view = read('playlists/PlaylistView.svelte');
  assert.match(view, /bandcampWant\(/, 'the page asks the one source');
  const bar = view.split('const barActions')[1]?.split('\n  });')[0] ?? '';
  assert.match(bar, /bandcampWanted\.entry/, "the row's Want is the source's entry");
  assert.match(bar, /label: 'Want'/, 'Want in the row');
  const entries = read('discover/DiscoverEntries.svelte');
  assert.match(entries, /bandcampWant\(/, "the sheet's Discover group asks the same source");
  assert.doesNotMatch(entries, /getDiscover\(|albumView\(/, 'never a reading of its own beside it');
  assert.match(read('requests/bandcampWant.svelte.ts'), /wantEntry\(/, 'the one rule');
});
