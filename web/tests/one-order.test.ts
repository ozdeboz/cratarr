// One list is ordered one way wherever it shows (LK5, T-DC1b-16; the audit of 2026-12-24, item 6): case and accents aside, numbers in
// number order, a leading "The" aside, what is not known last whichever way round. The page ordered by six ways of its own: a crate
// without years put them first, turned round last, and "The Bellwether" stood under T in one list and under B in the next. Red first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import './harness/orderRules.ts';

const { arranged } = await import('../src/lib/wasm/order.ts');
const { orderRecords, recordsOf } = await import('../src/lib/crates/crateRecords.ts');
const { orderAlbums } = await import('../src/lib/downloads/shelf.ts');
const lists = await import('../src/lib/lists/playlistOrder.ts');
const { composersInOrder } = await import('../src/lib/library/composers.ts');
const { moreFrom } = await import('../src/lib/records/albumMore.ts');

const names = ['The Bellwether', 'Beckon', 'Émile Roux', 'Emil Rose', '10,000 Nights', '2 Rivers'];
const inOrder = ['2 Rivers', '10,000 Nights', 'Beckon', 'The Bellwether', 'Emil Rose', 'Émile Roux'];

test('names: "The" aside, accents and case aside, numbers in number order', () => {
  const recs = recordsOf(names.map((artist, i) => ({ r: { album_id: `al-${i}`, album: 'A', artist, year: undefined, added: undefined }, i })));
  assert.deepEqual(orderRecords(recs, 'artist', false).map((r) => r.artist), inOrder, 'a crate as records');
  const shelf = names.map((artist, i) => ({ album_id: `al-${i}`, title: 'A', artist, year: null, added: i, tracks: [], genres: [] }));
  assert.deepEqual(orderAlbums(shelf as never, 'artist').map((a) => a.artist), inOrder, 'the downloads');
  const playlists = names.map((name, i) => ({ id: `p-${i}`, name, count: 1 }));
  assert.deepEqual(lists.orderPlaylists(playlists, 'name', false).map((p) => p.name), inOrder, 'the playlists');
});

test('what is not known is last, whichever way round', () => {
  const recs = recordsOf([1990, undefined, 1975].map((year, i) => ({ r: { album_id: `al-${i}`, album: `A${i}`, artist: 'X', year, added: undefined }, i })));
  assert.deepEqual(orderRecords(recs, 'year', false).map((r) => r.year), [1975, 1990, null]);
  assert.deepEqual(orderRecords(recs, 'year', true).map((r) => r.year), [1990, 1975, null]);
});

test('every case of the shared vectors, as the page asks it', () => {
  type Case = { items: Record<string, never>[]; orders: { field: string; down: boolean; ids: string[] }[] };
  const { cases } = JSON.parse(readFileSync(new URL('../../shared/order-vectors.json', import.meta.url), 'utf8')) as { cases: Case[] };
  const value: Record<string, string> = { albumArtist: 'album_artist', lastPlayed: 'played', newWeek: 'new_week', track: 'number' };
  let asked = 0;
  for (const c of cases)
    for (const o of c.orders) {
      const by = o.field === 'artist' ? 'artist' : o.field === 'title' || o.field === 'name' ? 'title' : 'value';
      const got = arranged(c.items, by, o.down, (f) => ({ id: f.id, artist: f.artist, title: f.title, year: f.year, value: f[value[o.field] ?? o.field] }));
      assert.deepEqual(got.map((f) => f.id), o.ids, `${o.field} ${o.down ? 'down' : 'up'}`);
      asked++;
    }
  assert.ok(asked > 10, `cases: ${asked}`);
});

test('no list of the page has a collation of its own', () => {
  // What compares names itself, and why it is no list of music in an order one chose.
  const own: Record<string, string> = {
    'lib/downloads/shelf.ts': "a record's tracks by their place, a name only between two of one place",
    'lib/health/healthThrough.ts': "a problem's albums worked through, the most missing first",
    'lib/library/works.ts': "a composer's works, the most recorded first",
    'lib/core/deviceMusic.svelte.ts': "a record's tracks by their place, a name only between two of one place",
    'lib/listening/InsightsMap.svelte': 'the genres a place on the map is named by',
    'lib/listening/territories.ts': "a territory's genres, the largest share first",
    'lib/settings/ImportPart.svelte': 'the albums missing from an import, the most tracks first',
    'lib/settings/PlayersSettings.svelte': 'devices, no music',
    'lib/visuals/patchgraph.ts': "a patch's parts, no music",
  };
  const root = new URL('../src/', import.meta.url);
  const files = readdirSync(root, { recursive: true, encoding: 'utf8' }).map((f) => f.replaceAll('\\', '/')).filter((f) => /\.(ts|svelte)$/.test(f));
  const found = files.filter((f) => /localeCompare|Intl\.Collator/.test(readFileSync(new URL(f, root), 'utf8')));
  assert.deepEqual(found.sort(), Object.keys(own).sort());
  // The device's artists are a list; only its tracks' places compare names there.
  assert.equal(readFileSync(new URL('lib/core/deviceMusic.svelte.ts', root), 'utf8').match(/localeCompare/g)?.length, 1, "the device's artists");
});

test('composers and the records more of an artist: the same order, as many or as new by name', () => {
  const composers = names.map((name, i) => ({ key: `c-${i}`, name, records: 1 }));
  assert.deepEqual(composersInOrder(composers, 'name', false).map((c) => c.name), inOrder);
  assert.deepEqual(composersInOrder(composers, 'records', true).map((c) => c.name), inOrder, 'as many: by name, whichever way round');
  const by = { artist: 'X', artists: [{ name: 'X' }] };
  const records = [...names.map((title, i) => ({ id: `al-${i}`, title, year: 2001, ...by })), { id: 'al-n', title: 'A', year: null, ...by }];
  assert.deepEqual(moreFrom(records as never, 'al-z', { ask: 'X', label: 'X' } as never).map((r: { title: string }) => r.title), [...inOrder, 'A']);
});
