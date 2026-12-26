// APP-6: each Back changes one place. With a panel open, the device's Back and the panel's own take the panel's steps first and
// change nothing in the page; the one that takes its first level closes it, and brings back the search a result was opened from;
// then Back walks the page's own steps, newest first. On a touch device the browser's Back is the device's and does the same; on a
// computer it follows its history as it is. The real lib/panel,
// searchScope and listFilter on tests/harness/pageGlobals, with a history that keeps its entries (tests/harness/pageHistory); what
// App does with the rule's answer (lib/ui/deviceBack) is done here the same way.
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import { history, visit } from '../harness/pageHistory.ts';

const { backOne, closePlaylist, pageStep, panel, panelBack, panelHasStep, setBeside, setTouchBack, upToPage, viewOver, viewPlaylist } = await import('../../src/lib/core/panel.svelte.ts');
const { pageHere } = await import('../../src/lib/core/addresses.ts');
const { chooseScope, homeLeavesSearch, leaveSearch, searchScope } = await import('../../src/lib/lists/searchScope.svelte.ts');
const { pageView } = await import('../../src/lib/lists/pageView.svelte.ts');
const { filterStep, setConditions } = await import('../../src/lib/lists/listFilter.svelte.ts');
const { backDoes, overThePage, ownStep } = await import('../../src/lib/ui/deviceBack.ts');

const [RECORD, OTHER, ARTIST] = ['album:cratarr/al-1', 'album:cratarr/al-2', 'artist:cratarr/ar-2'];
const state = () => (history.state ?? {}) as Record<string, unknown>;

/** The device's Back, as App runs it. */
function deviceBack() {
  const does = backDoes({ sheet: false, over: overThePage(state()), panel: panelHasStep(), own: ownStep(state()), navAt: 1, searchAll: false, page: pageHere() });
  if (does === 'panel') panelBack();
  else if (does === 'history') history.back();
}
/** The Backs that take the panel first: the app's and the page's own button, on a computer and on a touch device, and a touch
 *  device's in its browser. */
const BACKS: [string, boolean, () => void][] = [
  ["the page's own button on a computer", false, deviceBack],
  ["the app's on a touch device", true, deviceBack],
  ["a touch device's in its browser", true, () => history.back()],
];
let back = deviceBack;
/** One test for each of them. */
function eachBack(name: string, run: () => void, of = BACKS) {
  for (const [whose, touch, does] of of)
    test(`${name} (${whose})`, () => {
      setTouchBack(touch);
      back = does;
      assert.equal(panel.viewed, null, 'begins with the panel closed');
      run();
    });
}
/** A search's result opened in the panel: its words go once the result shows (lib/core/navStep). */
function found(subject: string) {
  leaveSearch(subject);
  viewOver(subject);
  pageView.query = '';
  searchScope.scope = 'page';
}
function searching(q: string, scope: 'page' | 'everywhere' = 'everywhere') {
  pageView.query = q;
  searchScope.scope = scope;
}
/** Classical picked in the Library's filter, as its picker does; and whether the step shown has it. */
const pick = () => filterStep('library', () => setConditions('library', [{ axis: 'type', values: ['Classical'] }] as never));
const picked = () => JSON.stringify((state().filters as Record<string, unknown> | undefined)?.library ?? null).includes('Classical');

beforeEach(() => {
  setBeside(true);
  pageView.query = '';
  setConditions('library', []);
  if (panel.viewed) closePlaylist(() => {});
  setTouchBack(false);
  back = deviceBack;
  visit('#/home');
  visit('#/library');
});

eachBack("a search's result and two steps in the panel: the panel's steps, then the panel closed with the search back, then the page", () => {
  searching('bosco');
  found(RECORD);
  viewOver(ARTIST);
  viewOver(OTHER);
  back();
  assert.deepEqual([panel.viewed, pageView.query, pageHere()], [ARTIST, '', 'library'], 'the first: the panel alone');
  back();
  assert.deepEqual([panel.viewed, pageView.query, pageHere()], [RECORD, '', 'library'], 'the second: the panel alone');
  back();
  assert.deepEqual([panel.viewed, pageView.query, searchScope.scope, pageHere()], [null, 'bosco', 'everywhere', 'library'], 'the third: closed, the search back');
  back();
  assert.deepEqual([panel.viewed, pageHere()], [null, 'home'], 'the fourth: the page');
});

eachBack('Classical picked with an artist open: the panel stays, Back closes it, the next takes Classical off', () => {
  viewPlaylist(ARTIST);
  pick();
  assert.deepEqual([panel.viewed, picked()], [ARTIST, true], 'the pick leaves the panel as it is');
  back();
  assert.deepEqual([panel.viewed, picked()], [null, true], 'the panel closed, Classical kept');
  back();
  assert.deepEqual([panel.viewed, picked(), pageHere()], [null, false, 'library'], 'Classical off, the panel still closed');
  back();
  assert.equal(pageHere(), 'home', 'no Back in between that changes nothing');
});

eachBack("two steps of the page over a panel two deep: the panel's, then the page's, newest first", () => {
  viewPlaylist(RECORD);
  viewOver(ARTIST);
  pageStep({ searchAll: 'album' });
  pageStep({ searchAll: 'track' });
  const now = () => [panel.viewed, state().searchAll ?? null, pageHere()];
  const seen = [now()];
  for (let i = 0; i < 5; i++) back(), seen.push(now());
  assert.deepEqual(seen, [
    [ARTIST, 'track', 'library'],
    [RECORD, 'track', 'library'],
    [null, 'track', 'library'],
    [null, 'album', 'library'],
    [null, null, 'library'],
    [null, null, 'home'],
  ]);
});

eachBack('a result opened in a panel already open: the search comes back when the panel closes, not a level before', () => {
  viewPlaylist(ARTIST);
  searching('bosco', 'page');
  found(RECORD);
  back();
  assert.deepEqual([panel.viewed, pageView.query], [ARTIST, ''], 'the panel one step back, no search yet');
  back();
  assert.deepEqual([panel.viewed, pageView.query, searchScope.scope], [null, 'bosco', 'page']);
});

test("the panel's own Back and its \u2715 bring the search back too; the browser's as well", () => {
  for (const close of [backOne, () => closePlaylist(), () => history.back()]) {
    searching('bosco');
    found(RECORD);
    close();
    assert.deepEqual([panel.viewed, pageView.query], [null, 'bosco'], String(close));
    pageView.query = '';
  }
});

eachBack('a search is brought back once: not by a panel opened later from the list, nor over words typed since', () => {
  searching('bosco');
  found(RECORD);
  back();
  pageView.query = '';
  viewPlaylist(OTHER);
  back();
  assert.deepEqual([panel.viewed, pageView.query], [null, ''], 'opened from the list: no old search');
  searching('bosco');
  found(RECORD);
  pageView.query = 'typed since';
  back();
  assert.deepEqual([panel.viewed, pageView.query], [null, 'typed since']);
});

test("a page gone to from the panel, and Home's button, bring no search back", () => {
  searching('bosco');
  found(RECORD);
  upToPage('library');
  assert.deepEqual([panel.viewed, pageView.query], [null, ''], "a breadcrumb's page is that page");
  searching('bosco');
  found(RECORD);
  homeLeavesSearch();
  closePlaylist();
  assert.deepEqual([panel.viewed, pageView.query], [null, ''], 'Home undoes a search');
});

test('the full player closed over a record brings no search back over it', () => {
  searching('bosco');
  found(RECORD);
  (globalThis.history as History).pushState({ ...state(), player: true }, '');
  back();
  assert.deepEqual([panel.viewed, pageView.query], [RECORD, ''], 'the player closed, the record as it was');
  back();
  assert.deepEqual([panel.viewed, pageView.query], [null, 'bosco']);
});

eachBack('a pick made after a search\'s result was opened: the panel closed, then the pick with the search back', () => {
  searching('bosco');
  found(RECORD);
  pick();
  back();
  assert.deepEqual([panel.viewed, picked(), pageView.query], [null, true, ''], 'the panel closed, the pick kept');
  back();
  assert.deepEqual([panel.viewed, picked(), pageView.query, pageHere()], [null, false, 'bosco', 'library'], 'the page as it was when the result was opened');
  back();
  assert.equal(pageHere(), 'home');
});

eachBack('a panel kept to another page gives no search back there', () => {
  searching('bosco');
  found(RECORD);
  visit(`#/playlists?view=${encodeURIComponent(RECORD)}`);
  assert.deepEqual([panel.viewed, pageHere()], [RECORD, 'playlists'], 'the panel went along');
  back();
  assert.deepEqual([panel.viewed, pageView.query, pageHere()], [null, '', 'playlists']);
});

// On a computer the globe's step lies on top, and off is Back from it (globe-step.test.ts).
eachBack('the globe switched on and off over an open panel: Back closes the panel and changes nothing else', () => {
  viewPlaylist(ARTIST);
  searching('bosco', 'page');
  chooseScope('everywhere');
  chooseScope('page');
  assert.deepEqual([panel.viewed, searchScope.scope], [ARTIST, 'page'], 'the globe leaves the panel as it is');
  back();
  assert.deepEqual([panel.viewed, pageView.query, searchScope.scope], [null, 'bosco', 'page']);
}, BACKS.filter(([, touch]) => touch));

test("a computer's browser follows its history: a pick made over the panel first, then the panel", () => {
  viewPlaylist(ARTIST);
  pick();
  history.back();
  assert.deepEqual([panel.viewed, picked()], [ARTIST, false], 'the pick, the panel as it was');
  history.back();
  assert.deepEqual([panel.viewed, pageHere()], [null, 'library']);
});
