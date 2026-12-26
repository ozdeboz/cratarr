// The search opened before its page shows (APP-7): its words are the search's own from there. The page before's go as it opens, or
// back's come, and the page showing later takes nothing of what was typed. The real lib/core/navStep and lib/lists/searchScope on
// stand-ins; that its button takes the tap by then is e2e/search-first's.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { effects } from '../harness/pageGlobals.ts';
import '../harness/pageWindow.ts';

const { leaveOnArrival, navPlace, searchOpens } = (await import('../../src/lib/core/navStep.svelte.ts')) as Record<string, any>;
const { pageView } = (await import('../../src/lib/lists/pageView.svelte.ts')) as Record<string, any>;
await import('../../src/lib/lists/searchScope.svelte.ts');

/** App's page asked, or shown: what watches them run. */
function place(at: { page?: string; shownPage?: string }) {
  Object.assign(navPlace, at);
  for (const run of effects) run();
}
/** On the Library with `words`, Home asked and not shown yet, with what the step there leaves. */
function toHome(words: string, leave: Record<string, unknown>) {
  place({ page: 'library', shownPage: 'library' });
  pageView.query = words;
  navPlace.page = 'home';
  leaveOnArrival(leave, true);
  assert.equal(pageView.query, words, 'the page not shown: its words are as they were');
}

test("the page before's words go as the search opens, and what is typed stays when the page shows", () => {
  toHome('noon', { search: 'clear' });
  searchOpens?.();
  assert.equal(pageView.query, '', 'opened empty');
  pageView.query = 'late';
  place({ shownPage: 'home' });
  assert.equal(pageView.query, 'late');
});

test("back to a search opened before its page shows: that search's words, and what is made of them stays", () => {
  toHome('', { restore: { q: 'bosco', scope: 'page' } });
  searchOpens?.();
  assert.equal(pageView.query, 'bosco');
  pageView.query = 'bosco noon';
  place({ shownPage: 'home' });
  assert.equal(pageView.query, 'bosco noon');
});

test('the search not opened: the words go once the page shows, as ever', () => {
  toHome('noon', { search: 'clear' });
  place({ shownPage: 'home' });
  assert.equal(pageView.query, '');
});
