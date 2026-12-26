// e2e: both (the real server's run and the stand-in's)
// Global search's Show all kept as a panel closes (the Library's type's rule, e2e/library-type-panel): Show all is a step of the
// history (lib/globalSearch showAll); taken while a panel is open it is over the panel's own step (lib/panel's guard), and the panel
// closing must close on it, not step back over it (which took Show all back, and left the panel's view in the address). Cratarr's
// answers are the test's (context.route; service workers blocked): a record, and a search finding it.
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { inModule, PAGE } from './browser.mjs';
import { LATE_TRAIN, recordsPage, searchFinds } from './views.mjs';

const d = recordsPage([LATE_TRAIN], ({ context }) => searchFinds(context, LATE_TRAIN));
afterEach(async () => {
  await inModule(d.page, '/src/lib/lists/pageView.svelte.ts', (m) => void (m.pageView.query = ''));
});

/** Home, its record's panel open beside it, global search's words found, and its records' group opened whole (Show all). */
async function shownAllOverPanel() {
  await d.page.close();
  d.page = await d.context.newPage();
  d.page.on('pageerror', (e) => d.errors.push(String(e)));
  await d.page.goto(`${PAGE}/#/home`);
  await d.page.locator('section, main').first().waitFor({ state: 'visible', timeout: 20_000 });
  await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m, s) => m.viewOver(s), `album:cratarr/${LATE_TRAIN.id}`);
  await d.page.waitForFunction(() => /view=/.test(location.hash), null, { timeout: 10_000 });
  await d.page.waitForTimeout(800);
  await inModule(d.page, '/src/lib/lists/pageView.svelte.ts', (m) => void (m.pageView.query = 'orbit'));
  await d.page.locator('section.global button.head').first().waitFor({ state: 'visible', timeout: 20_000 });
  await inModule(d.page, '/src/lib/search/globalSearch.svelte.ts', (m) => m.showAll('album'));
  await d.page.waitForTimeout(800);
  assert.equal(await all(), 'album', 'shown all, the panel still open');
}
const all = () => inModule(d.page, '/src/lib/search/globalSearch.svelte.ts', (m) => m.globalSearch.all);
const now = async () => ({ all: await all(), hash: (await d.page.evaluate(() => location.hash)).split('?')[0], view: await d.page.evaluate(() => /view=/.test(location.hash)), panel: await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed) });

for (const [how, close] of Object.entries({
  "its ✕": () => d.page.locator('button[title="Close"]').first().click(),
  "its Back, at its first level": () => inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.backOne()),
})) {
  test(`a record's panel open, then Show all: ${how} keeps Show all`, async () => {
    await shownAllOverPanel();
    await close();
    await d.page.waitForTimeout(1200);
    assert.deepEqual(await now(), { all: 'album', hash: '#/home', view: false, panel: null }, `${how}: the panel closed, Show all kept`);
  });
}
