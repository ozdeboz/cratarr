// Home gives way to a search (APP-7): its asks (lib/core/viewAsks GivingWay) are let go of while there are words, and asked again
// after; whoever asked waits and hears of no failure. The page before's words, not gone yet, are no search of Home's: it would
// wait for itself. In a real browser, with its few connections: e2e/search-first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import '../harness/pageWindow.ts';

const { GivingWay } = (await import('../../src/lib/core/viewAsks.ts')) as Record<string, any>;
const { navPlace } = (await import('../../src/lib/core/navStep.svelte.ts')) as Record<string, any>;
const { pageView } = (await import('../../src/lib/lists/pageView.svelte.ts')) as Record<string, any>;
const { pageSearched } = (await import('../../src/lib/lists/searchScope.svelte.ts')) as Record<string, any>;
const soon = () => new Promise((go) => setImmediate(go));

/** A view's asks, and a server that answers when told: `out` the asks on their way. */
function view() {
  assert.ok(GivingWay, 'a view can let go of its asks and ask them again');
  const asks = new GivingWay();
  const out: { answer: (v: unknown) => void; fail: (e: unknown) => void; signal: AbortSignal }[] = [];
  const ask = (signal: AbortSignal) =>
    new Promise((answer, fail) => {
      out.push({ answer, fail, signal });
      signal.addEventListener('abort', () => fail(signal.reason));
    });
  const said: unknown[] = [];
  const read = () => asks.ask(ask).then((v: unknown) => said.push(v), (e: unknown) => said.push(e));
  return { asks, out, said, read };
}

test('let go of while it gives way, asked again after: who asked hears the answer alone', async () => {
  const { asks, out, said, read } = view();
  void read();
  assert.equal(out.length, 1, 'asked at once');
  asks.give(true);
  await soon();
  assert.equal(out[0].signal.aborted, true, 'let go of, its connection with it');
  assert.deepEqual([out.length, said], [1, []], 'not asked again yet, and no failure said');
  asks.give(false);
  await soon();
  assert.equal(out.length, 2);
  out[1].answer('Home');
  await soon();
  assert.deepEqual(said, ['Home']);
});

test('none starts while it gives way; over and back again before it could start, still none', async () => {
  const { asks, out, read } = view();
  asks.give(true);
  void read();
  await soon();
  assert.equal(out.length, 0);
  asks.give(false);
  asks.give(true);
  await soon();
  assert.equal(out.length, 0);
  asks.give(false);
  await soon();
  assert.equal(out.length, 1);
});

test("the server's failure is said, not asked again", async () => {
  const { out, said, read } = view();
  void read();
  out[0].fail('no');
  await soon();
  assert.deepEqual([out.length, said], [1, ['no']]);
});

test("words are a page's search once they are its own", () => {
  assert.ok(pageSearched, 'said by one rule');
  Object.assign(navPlace, { page: 'home', shownPage: 'library', wordsGo: true });
  pageView.query = 'noon';
  assert.equal(pageSearched(), false, "the Library's words, which go once Home shows");
  navPlace.wordsGo = false;
  assert.equal(pageSearched(), true, 'typed for Home, before it shows');
  Object.assign(navPlace, { shownPage: 'home', wordsGo: true });
  assert.equal(pageSearched(), true, 'a result opened: the results stay till it shows');
  pageView.query = ' ';
  assert.equal(pageSearched(), false);
});
