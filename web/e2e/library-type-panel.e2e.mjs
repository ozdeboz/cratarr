// e2e: stand-in (its Library is its own, one Classical record answered by context.route; a real Cratarr answers the rest with its own)
// The Library's type kept as a panel closes (0.19-review.1; the owner, 2026-12-04: on Classical with a panel open, closing it put the
// Library back on Records). A type picked is a step of the history (lib/listFilter filterStep); picked while a panel is open, that
// step is taken over the panel's own (lib/panel's guard), and the panel closing took its step back, the pick's with it. Each way
// a panel closes keeps the type: its ✕, its Back where it is the panel's first level, the browser's Back. The Library's one record
// is the test's, a Classical one (context.route; service workers blocked); its type is asked as a tap on the picker (lib/library/RecordsPicker's
// onchoose).
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { inModule, PAGE } from './browser.mjs';
import { recordsPage } from './views.mjs';

const ID = 'al-9001';
const RECORD = { id: ID, title: 'Late Train OST', artist: 'Various Artists', year: 2005, added: null, path: null, tracks: 1, format: 'MP3', bitrate_kbps: 320, tags: [] };

const d = recordsPage([RECORD], async ({ context }) => {
  // The Library's filter: its one record is Classical (the server says which records pass; no composers listed, so the records show).
  await context.route(/\/api\/filter(\?|$)/, async (route) => {
    const body = route.request().postDataJSON?.() ?? null;
    if (body?.list?.kind !== 'library') return route.continue();
    const axes = [{ key: 'type', label: 'Type', kind: 'values', values: ['Classical'], counts: [1], known: 1 }];
    await route.fulfill({ json: { source: 'cratarr', items: 'albums', keys: [ID], passed: 1, total: 1, axes, reasons: [], all_back: 0 } });
  });
});

// Each test leaves the Library on Records, saved: the account's prefs, which the next page reads, are shared by the tests.
afterEach(async () => {
  await inModule(d.page, '/src/lib/library/recordTypes.svelte.ts', (m) => m.chooseType(m.ALL, false));
  await d.page.waitForTimeout(1500);
});

/** The Library afresh on Records, its record's panel closed: a page of its own, so no test's history is another's. */
async function library() {
  await d.page.close();
  d.page = await d.context.newPage();
  d.page.on('pageerror', (e) => d.errors.push(String(e)));
  await d.page.goto(`${PAGE}/#/library`);
  await inModule(d.page, '/src/lib/library/recordTypes.svelte.ts', (m) => m.chooseType(m.ALL, false));
  await d.page.locator('li[data-subject] button[aria-label^="View "]').first().waitFor({ state: 'visible', timeout: 20_000 });
}
const pick = async (type) => {
  await inModule(d.page, '/src/lib/library/recordTypes.svelte.ts', (m, t) => m.typeGestured(t, 'tap'), type);
  await d.page.waitForTimeout(500);
};
const openRecord = async () => {
  await d.page.locator('li[data-subject] button[aria-label^="View "]').first().waitFor({ state: 'visible', timeout: 20_000 });
  await d.page.evaluate(() => document.querySelector('li[data-subject] button[aria-label^="View "]').click());
  await d.page.waitForFunction(() => /view=/.test(location.hash), null, { timeout: 10_000 });
  await d.page.waitForTimeout(500);
};
/** The Library's type, the address, and whether a panel shows. */
const now = async () => ({
  type: await inModule(d.page, '/src/lib/library/recordTypes.svelte.ts', (m) => m.typeNow()),
  hash: await d.page.evaluate(() => location.hash),
  panel: await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed),
});
const closed = async (how) => {
  await d.page.waitForFunction(() => !/view=/.test(location.hash), null, { timeout: 10_000 }).catch(() => {});
  await d.page.waitForTimeout(800);
  assert.deepEqual(await now(), { type: 'Classical', hash: '#/library', panel: null }, `${how}: the panel closed, the Library still on Classical`);
};
const CLOSES = {
  "its ✕": () => d.page.locator('button[title="Close"]').first().click(),
  "its Back, at its first level": () => inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.backOne()),
  "the browser's Back": () => d.page.goBack(),
};

for (const [how, close] of Object.entries(CLOSES)) {
  test(`Classical picked, then a record's panel: ${how} keeps Classical`, async () => {
    await library();
    await pick('Classical');
    await openRecord();
    await close();
    await closed(how);
  });
}

for (const [how, close] of Object.entries(CLOSES).filter(([h]) => h !== "the browser's Back")) {
  test(`a record's panel open, then Classical picked: ${how} keeps Classical`, async () => {
    await library();
    await openRecord();
    await pick('Classical');
    assert.deepEqual(await now(), { type: 'Classical', hash: `#/library?view=album%3Acratarr%2F${ID}`, panel: `album:cratarr/${ID}` }, 'picked, the panel still open');
    await close();
    await closed(how);
  });
}

test("a record's panel open, then Classical picked: the browser's Back takes the pick back, the panel still open", async () => {
  await library();
  await openRecord();
  await pick('Classical');
  // At once: a Back right after a pick, the account's copy of the pick still on its way (lib/accountPrefs), takes it back too.
  await d.page.goBack();
  await d.page.waitForTimeout(800);
  const n = await now();
  assert.equal(n.type, "all", `Back: Records again, as before the pick (${JSON.stringify(n)})`);
  assert.equal(n.panel, `album:cratarr/${ID}`, 'the panel as it was');
});

test("a record's panel open, then Classical picked: the panel's Back closes it, the next Back takes the pick back, the panel still closed", async () => {
  await library();
  await openRecord();
  await pick('Classical');
  await CLOSES["its Back, at its first level"]();
  await closed("its Back, at its first level");
  await d.page.goBack();
  await d.page.waitForTimeout(800);
  assert.deepEqual(await now(), { type: 'all', hash: '#/library', panel: null }, 'one Back, the page alone');
});
