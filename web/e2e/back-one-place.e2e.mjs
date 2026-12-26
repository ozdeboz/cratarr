// e2e: both (the real server's run and the stand-in's)
// Each Back changes one place (APP-6), by the page's own Back button, which runs what the device's Back runs in the app (App's
// runBack): a search's result opened in the panel beside the page, two more steps in the panel, then four Backs. The rule with every
// order of steps is tests/isolated/back-one-place's. Cratarr's answers are the test's (context.route; service workers blocked).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { inModule, PAGE, signedInPage } from './browser.mjs';
import { recordsPage, searchFinds } from './views.mjs';

const RECORDS = ['al-9001', 'al-9002', 'al-9003'].map((id, i) => ({ id, title: `Late Train ${i + 1}`, artist: 'Orbit Lane', year: 2005, added: null, path: null, tracks: 1, format: 'MP3', bitrate_kbps: 320, tags: [] }));
const subject = (r) => `album:cratarr/${r.id}`;

const d = recordsPage(RECORDS, ({ context }) => searchFinds(context, RECORDS[0]));

const now = async () => ({
  page: (await d.page.evaluate(() => location.hash)).split('?')[0],
  panel: await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed),
  words: await inModule(d.page, '/src/lib/lists/pageView.svelte.ts', (m) => m.pageView.query),
});
const back = async () => {
  await d.page.locator('.page-row button[aria-label="Back"]').first().click();
  await d.page.waitForTimeout(900);
};

/** Home, a page on from the Library, its search (everywhere's, with no step of the globe's) on "late", and the first record found
 *  opened in the panel beside it. */
async function found() {
  await d.page.goto('about:blank');
  await d.page.goto(`${PAGE}/#/library`);
  await d.page.locator('section, main').first().waitFor({ state: 'visible', timeout: 20_000 });
  await d.page.evaluate(() => void (location.hash = '#/home'));
  await d.page.waitForTimeout(800);
  await inModule(d.page, '/src/lib/lists/pageView.svelte.ts', (m) => void (m.pageView.query = 'late'));
  await d.page.locator('section.global button[aria-label="Open Late Train 1"]').first().click({ timeout: 20_000 });
  await d.page.waitForFunction(() => /view=/.test(location.hash), null, { timeout: 10_000 });
  await d.page.waitForTimeout(1200);
  assert.deepEqual(await now(), { page: '#/home', panel: subject(RECORDS[0]), words: '' }, 'the result in the panel, the words gone');
}

test("a search's result opened: Back closes the panel with the search back, the next moves the page", async () => {
  await found();
  await back();
  assert.deepEqual(await now(), { page: '#/home', panel: null, words: 'late' }, 'closed, the search back');
  await back();
  assert.equal((await now()).page, '#/library');
});

test("a search's result and two steps in the panel: two Backs in the panel, the third closes it with the search back, the fourth moves the page", async () => {
  await found();
  for (const r of RECORDS.slice(1)) await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m, s) => m.viewOver(s), subject(r));
  await d.page.waitForTimeout(800);
  await back();
  assert.deepEqual(await now(), { page: '#/home', panel: subject(RECORDS[1]), words: '' }, 'the first');
  await back();
  assert.deepEqual(await now(), { page: '#/home', panel: subject(RECORDS[0]), words: '' }, 'the second');
  await back();
  assert.deepEqual(await now(), { page: '#/home', panel: null, words: 'late' }, 'the third');
  assert.ok(await d.page.locator('section.global').first().isVisible(), "everywhere's results show again");
  await back();
  assert.equal((await now()).page, '#/library', 'the fourth');
});

test("a touch device's browser: its own Back closes the panel first, then takes off what the page opened meanwhile", async () => {
  const { context: touch, page: tablet } = await signedInPage(d, { viewport: { width: 1280, height: 900 }, serviceWorkers: 'block', hasTouch: true, isMobile: true }, 'ann');
  await tablet.goto(`${PAGE}/#/library`);
  await tablet.locator('section, main').first().waitFor({ state: 'visible', timeout: 20_000 });
  await inModule(tablet, '/src/lib/core/panel.svelte.ts', (m, s) => m.viewPlaylist(s), 'crate:unlisted');
  await tablet.waitForTimeout(500);
  await inModule(tablet, '/src/lib/search/globalSearch.svelte.ts', (m) => m.showAll('album'));
  const shown = async () => ({
    all: await inModule(tablet, '/src/lib/search/globalSearch.svelte.ts', (m) => m.globalSearch.all),
    panel: await inModule(tablet, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed),
  });
  assert.deepEqual(await shown(), { all: 'album', panel: 'crate:unlisted' });
  await tablet.goBack();
  await tablet.waitForTimeout(800);
  assert.deepEqual(await shown(), { all: 'album', panel: null }, 'the panel alone');
  await tablet.goBack();
  await tablet.waitForTimeout(800);
  assert.deepEqual(await shown(), { all: null, panel: null }, 'then the page');
  await touch.close();
});
