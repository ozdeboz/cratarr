// A link pasted in search opens what it names (the owner, 2026-12-26: "pasting discogs url should open like bandcamp"): a Bandcamp
// album's view as since 0.19.7; a Discogs release's or master's record, by its number alone. One here opens at once. For one that is
// not, the server asks Discogs in a job: the page says so, follows it and opens the record it names, but only while the link is still
// what stands in the field. What goes wrong is said, nothing opens, and the words stay.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import '../harness/pageGlobals.ts';

const albums = (await import('../../src/lib/library/albums.svelte.ts')) as { openPasted?: (text: string, still: () => boolean) => Promise<boolean> };
const { panel, albumSubject } = await import('../../src/lib/core/panel.svelte.ts');
const { toast } = await import('../../src/lib/core/toast.svelte.ts');
const { emit } = await import('../../src/lib/core/events.svelte.ts');
const { albumIdOf } = await import('../../src/lib/playing/bandcampPreview.ts');

const LINK = 'https://www.discogs.com/release/4711-Kite-Theory-Night-Ferry';
const task = (id: number, more: object = {}) => ({ id, kind: 'record:open', preview: false, started: 1, finished: null, step: null, error: null, result: null, ...more });
const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

/** The server answers an open so; the opens asked of it. */
function server(status: number, open: unknown): unknown[] {
  const asked: unknown[] = [];
  (globalThis as { fetch: unknown }).fetch = async (path: string, init?: { body?: string }) => {
    if (path !== '/api/records/open') return json(200, path === '/api/tasks' ? { tasks: [] } : {});
    asked.push(JSON.parse(init?.body ?? '{}'));
    return json(status, open);
  };
  toast.dismiss();
  panel.viewed = null;
  return asked;
}
const open = (text: string, still = () => true) => {
  assert.ok(albums.openPasted, 'a pasted link is opened by one function, whatever it names');
  return albums.openPasted(text, still);
};
const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((r) => setTimeout(r, 0));
};

test('a Bandcamp album opens as its view, and words open nothing', async () => {
  const page = 'https://thieverycorporation.bandcamp.com/album/the-mirror-conspiracy';
  const asked = server(200, {});
  assert.equal(await open(`${page}?from=search`), true);
  assert.equal(panel.viewed, albumSubject('bandcamp', albumIdOf(page)));
  panel.viewed = null;
  for (const words of ['night ferry', '', 'https://www.discogs.com/artist/31-Kite-Theory']) assert.equal(await open(words), false, words);
  assert.deepEqual([panel.viewed, asked], [null, []]);
});

test('a Discogs release that is here opens at once, by its number, no name guessed from the link', async () => {
  const asked = server(200, { record: 'al-7', task: null });
  assert.equal(await open(LINK), true);
  assert.equal(panel.viewed, albumSubject('cratarr', 'al-7'));
  assert.deepEqual(asked, [{ discogs_release: 4711, title: '', artist: '' }]);
  assert.equal(toast.current, null, 'nothing to say');
});

test('one that is not is asked of Discogs, said so, and opens once Discogs answered', async () => {
  server(200, { record: null, task: task(41) });
  const opened = open('discogs.com/de/master/900');
  await settle();
  assert.deepEqual([panel.viewed, toast.current?.text], [null, 'Asking Discogs about it']);
  emit('task', task(41, { finished: 2, result: { record: 'al-8' } }));
  assert.equal(await opened, true);
  assert.equal(panel.viewed, albumSubject('cratarr', 'al-8'));
});

test('an answer that comes when the words are others opens nothing', async () => {
  server(200, { record: null, task: task(42) });
  let field = LINK;
  const opened = open(LINK, () => field === LINK);
  await settle();
  field = 'night ferry';
  emit('task', task(42, { finished: 2, result: { record: 'al-9' } }));
  assert.equal(await opened, false);
  assert.equal(panel.viewed, null);
});

test("what Discogs doesn't have, or can't say, is said and opens nothing", async () => {
  server(200, { record: null, task: task(43, { finished: 2, error: 'Discogs has no such release' }) });
  assert.equal(await open(LINK), false);
  assert.deepEqual([panel.viewed, toast.current?.text, toast.current?.tone], [null, 'Discogs has no such release', 'error']);
  server(409, { error: 'Discogs is switched off' });
  assert.equal(await open(LINK), false);
  assert.deepEqual([panel.viewed, toast.current?.text], [null, 'Discogs is switched off']);
});

test('the page reads a pasted link as the server does', async () => {
  const cases: { text: string; names: [string, string, string] | null }[] = JSON.parse(readFileSync(new URL('../../../server/rules/tests/vectors/pasted_links.json', import.meta.url), 'utf8'));
  const { pastedLink } = await import('../../src/lib/library/pastedLink.ts');
  for (const { text, names } of cases) {
    const link = names && (names[0] === 'bandcamp' ? { bandcamp: names[2] } : { [`discogs_${names[1]}`]: Number(names[2]) });
    assert.deepEqual(pastedLink(text), link, text);
  }
});
