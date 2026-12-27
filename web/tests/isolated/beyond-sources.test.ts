// What Beyond says of its sources (the owner, 2026-12-26: "if this bug is not found, it's a dark number"): the rows of the one that
// answered show at once, saying whom it still asks; one that failed in the end is named, with Try again, and its half answer is never
// kept for the words. A source switched off is a choice: nothing is said of it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';

type Said = { asking: string } | { missing: string } | null;
const search = (await import('../../src/lib/search/globalSearch.svelte.ts')) as unknown as {
  globalSearch: { beyond: { q: string; albums: { title: string }[] } | null; beyondFailed: string | null };
  beyondTry?: () => void;
  moreBeyond: () => Promise<void>;
  beyondSaid?: () => Said;
  globalGroups: () => { kind: string; items: { title: string; matched: { on: string; text: string }[] }[] }[];
};
const { pageView } = await import('../../src/lib/lists/pageView.svelte.ts');
const { emit } = await import('../../src/lib/core/events.svelte.ts');
const { globalSearch } = search;

const album = (title: string, source: string) => ({ title, artist: 'Tarn', year: 2001, cover: null, sources: [source] });
const task = (id: number, finished: number | null, result: unknown) => ({ id, kind: 'search', preview: false, started: 1, finished, step: null, error: null, result });
const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
let sent = 0;
/** The server keeps nothing for the words: each search is a job, numbered from `first`. */
function server(first: number) {
  sent = 0;
  (globalThis as { fetch: unknown }).fetch = async (path: string, init?: { method?: string }) => {
    if (path === '/api/tasks') return json(200, { tasks: [] });
    return init?.method === 'POST' ? json(202, { task: task(first + sent++, null, null) }) : json(404, {});
  };
}
const settle = async () => {
  for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
};
/** The words asked, as the page asks them once they settle. */
async function asked(q: string) {
  assert.ok(search.beyondTry && search.beyondSaid, 'Beyond says how its sources stand, and can be asked again');
  pageView.query = q;
  search.beyondTry();
  await settle();
}
const titles = () => globalSearch.beyond?.albums.map((a) => a.title);

test('the first to answer shows at once, saying whom it still asks', async () => {
  server(51);
  await asked('tarn nlx');
  emit('task', task(51, null, { albums: [album('NLX', 'discogs')], artists: [], asking: ['musicbrainz'] }));
  assert.deepEqual([titles(), search.beyondSaid!()], [['NLX'], { asking: 'Still asking MusicBrainz' }]);
  emit('task', task(51, 2, { albums: [album('NLX', 'musicbrainz'), album('NLX', 'discogs')], artists: [] }));
  await settle();
  assert.deepEqual([titles(), search.beyondSaid!()], [['NLX', 'NLX'], null]);
});

test("the next page begins where each source's last one ended, not after the rows of both", async () => {
  const from: (string | null)[] = [];
  const page = (n: number) => ({ q: 'tarn hills', artists: [], albums: Array.from({ length: 40 }, (_, i) => ({ ...album(`${n}-${i}`, i % 2 ? 'discogs' : 'musicbrainz'), discogs: 1000 * n + i })) });
  (globalThis as { fetch: unknown }).fetch = async (path: string) => {
    if (path === '/api/tasks') return json(200, { tasks: [] });
    from.push(new URL(path, 'http://c').searchParams.get('offset'));
    return json(200, page(from.length));
  };
  await asked('tarn hills');
  await search.moreBeyond();
  await search.moreBeyond();
  assert.deepEqual([from, globalSearch.beyond?.albums.length], [[null, '20', '40'], 120]);
});

test('one that failed is named, and Try again asks it again', async () => {
  server(61);
  await asked('tarn cairns');
  emit('task', task(61, 2, { albums: [album('Cairns', 'discogs')], artists: [], no_list: [{ source: 'musicbrainz', said: 'unanswered' }] }));
  await settle();
  assert.deepEqual([titles(), search.beyondSaid!()], [['Cairns'], { missing: "MusicBrainz didn't answer: what it has is missing here" }]);
  await asked('tarn cairns');
  assert.equal(sent, 2, 'not kept: asked again');
  emit('task', task(62, 3, { albums: [album('Cairns', 'musicbrainz')], artists: [] }));
  await settle();
  assert.deepEqual([titles(), search.beyondSaid!()], [['Cairns'], null]);
});

test('a record found by a track on it says which', async () => {
  server(91);
  await asked('slow lantern');
  emit('task', task(91, 2, { albums: [{ ...album('Tidewater', 'discogs'), discogs: 902, track: 'Slow Lantern' }, { ...album('Volume 1', 'discogs'), discogs: 1 }], artists: [] }));
  await settle();
  const rows = search.globalGroups().find((g) => g.kind === 'beyond')?.items.map((i) => [i.title, i.matched]);
  assert.deepEqual(rows, [['Tidewater', [{ on: 'track', text: 'Slow Lantern' }]], ['Volume 1', []]]);
});

test('a source switched off is a choice, not a failure', async () => {
  server(71);
  await asked('tarn peaks');
  emit('task', task(71, 2, { albums: [album('Peaks', 'discogs')], artists: [], no_list: [{ source: 'musicbrainz', said: 'off' }] }));
  await settle();
  assert.equal(search.beyondSaid!(), null);
});

test('a search that fails whole says so, never nothing', async () => {
  (globalThis as { fetch: unknown }).fetch = async (path: string) => (path === '/api/tasks' ? json(200, { tasks: [] }) : json(500, {}));
  globalSearch.beyond = null;
  await asked('tarn tides');
  assert.deepEqual(search.beyondSaid!(), { missing: 'The search could not be asked' });
});
