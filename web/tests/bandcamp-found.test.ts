// BCA.5, BCA.8 (the owner, 2026-12-11, by question): how a Bandcamp album's lookup found an artist is said in their About sources
// alone; a shared name's line offers Choose again among its candidates, a pick kept for every account and the picked artist opened.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const { foundLine, choosesAgain } = await import('../src/lib/records/bandcampFoundBy.ts');
const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
const PAGE = 'https://quay.bandcamp.com/album/tidewater';
const c = (mbid: string) => ({ mbid, name: 'Quay', disambiguation: null, kind: null, country: null, years: null });
const two = [c('00000000-0000-4000-8000-000000000611'), c('00000000-0000-4000-8000-000000000612')];
const found = (how: 'bandcamp_link' | 'album_link' | 'name' | 'picked', candidates = [] as typeof two) => ({ page: PAGE, credit: 'Quay', how, candidates });

test('each way of finding them, said', () => {
  assert.equal(foundLine(found('bandcamp_link')), 'From Bandcamp as “Quay” · their page linked');
  assert.equal(foundLine(found('album_link')), 'From Bandcamp as “Quay” · the album linked');
  assert.equal(foundLine(found('name')), 'From Bandcamp as “Quay” · only one of that name');
  assert.equal(foundLine(found('picked', two)), 'From Bandcamp as “Quay” · picked');
});

test('Choose again: a shared name only', () => {
  assert.equal(choosesAgain(found('picked', two)), true);
  assert.equal(choosesAgain(found('bandcamp_link')), false);
  assert.equal(choosesAgain(found('picked', two.slice(0, 1))), false);
});

test("the artist's About asks, says and offers it; a pick is sent, then the one picked opened", () => {
  const api = source('lib/records/calls.ts');
  assert.match(api, /export const bandcampFound = \(mbid: string\) => quietly<BandcampFoundBy\[\]>\(withQuery\(route\('\/api\/artists\/bandcamp-found'\), `\?mbid=\$\{encodeURIComponent\(mbid\)\}`\)\)/);
  assert.match(api, /export const pickCredit = \(page: string, mbid: string\) => post<void>\(route\('\/api\/albums\/\{source\}\/\{album\}\/credit', 'bandcamp', albumIdOf\(page\)\), \{ mbid \}\)/);
  const body = source('lib/records/ArtistBody.svelte');
  assert.match(body, /\{#each foundBy as f \(f\.page\)\}<small class="credit">\{foundLine\(f\)\}\{#if choosesAgain\(f\)\} <button class="link" onclick=\{\(\) => \(choosing = f\)\}>Choose again<\/button>\{\/if\}<\/small>\{\/each\}/);
  assert.match(body, /<CreditChoices candidates=\{f\.candidates\} page=\{f\.page\} chosen=\{mbid\} onpicked=\{\(\) => \(choosing = null\)\} \/>/);
  // One list of the choices for both places (records/CreditChoices): the one tapped kept, then opened.
  assert.match(source('lib/records/CreditChoices.svelte'), /pickCredit\(page, c\.mbid\)\s*\.then\(\(\) => openArtistPage\(\{ mbid: c\.mbid, name: c\.name \}\)\)/);
});

test("a candidate picked from a Bandcamp view's chip is kept too, then opened", () => {
  const view = source('lib/playlists/PlaylistView.svelte');
  assert.match(view, /<CreditChoices candidates=\{bandcampCandidates\} page=\{previewPage\(album\.id\) \?\? ''\} onpicked=\{\(\) => \(bandcampCandidates = null\)\} \/>/);
});
