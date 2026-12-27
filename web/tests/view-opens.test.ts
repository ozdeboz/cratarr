// 0.18.4: viewing a record's page is its open (RV12, RN2.2): the server begins what is due of it (its release's facts, its group's,
// Discogs' facts by its link), once while they are fresh, as jobs; never a GET. Through 0.18.3 only a record not had opened by its
// references was opened, so a library album's Discogs link waited for the scheduled pass (the owner 2026-12-02: "Why no label?
// Discogs is listed but not its label": al-1011's release 8003509 never read, ~1,460 such records).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { apiSource } from './api-source.ts';

const { opensOnView, opensOnce } = await import('../src/lib/records/recordPage.ts');

test("a record of Cratarr's is opened as its page is viewed; nothing else is", () => {
  assert.equal(opensOnView('cratarr', 'al-1011'), true, 'a library album');
  assert.equal(opensOnView('cratarr', 'al-5'), true, 'a record not had, by its id');
  assert.equal(opensOnView('cratarr', 'undefined'), false, 'no id, no open');
  assert.equal(opensOnView('bandcamp', 'abc'), false, "a Bandcamp album's page: no record");
  assert.equal(opensOnView('jellyfin', 'x1'), false, "another server's album");
});

test('a card of a record waiting in Incoming opens the record, once', () => {
  const card = readFileSync(new URL('../src/lib/health/HealthIncoming.svelte', import.meta.url), 'utf8');
  assert.match(card, /const opens = opensOnce\(\);\s*\$effect\(\(\) => \{\s*if \(opens\(source, album\)\) openRecordById\(album\)/);
});

test('the page opens its record once per view, by its id, and reads again what the read learns', () => {
  const page = readFileSync(new URL('../src/lib/playlists/PlaylistView.svelte', import.meta.url), 'utf8');
  assert.match(page, /!opens\(a\.source, a\.id\)/);
  const opens = opensOnce();
  assert.deepEqual([opens('cratarr', 'al-7'), opens('cratarr', 'al-7'), opens('cratarr', 'al-8'), opens('bandcamp', 'x')], [true, false, true, false]);
  assert.match(page, /openRecordById\(a\.id\)/);
  const api = apiSource();
  assert.match(api, /export const openRecordById = \(record: string\) =>\s*post<[^>]*>\(route\('\/api\/records\/open'\), \{ record \}\)/);
});
