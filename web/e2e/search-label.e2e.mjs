// e2e: both (the real server's run and the stand-in's)
// A label the search finds that Cratarr has no page of yet (LBL.3: named by the records' kept facts, `label-open:<source>/<id>`)
// opens its page: Cratarr finds or makes it by that reference first, as the sheets' Go to label does (LBL.4). Cratarr's answers are
// the test's (context.route; service workers blocked).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileDevice, inModule, PAGE, signedInPage } from './browser.mjs';

const HIT = { kind: 'label', subject: 'label-open:discogs/660', title: 'Night Harbour', score: 1, matched: [] };

/** What the page sent to open a label, and whether Cratarr can. */
const sent = [];
let answers = true;
const d = fileDevice(undefined, async (device) => {
  const { context, page } = await signedInPage(device, { viewport: { width: 1280, height: 900 }, serviceWorkers: 'block' }, 'ann');
  device.page = page;
  await context.route(/\/api\/search\?/, (route) => {
    const q = new URL(route.request().url()).searchParams.get('q');
    return route.fulfill({ json: { q, groups: { label: { total: 1, items: [HIT] } }, top: [HIT] } });
  });
  await context.route(/\/api\/labels\/open$/, (route) => {
    sent.push(route.request().postDataJSON());
    return answers ? route.fulfill({ json: { id: 'la-9001', task: null } }) : route.fulfill({ status: 503, json: { error: 'Discogs is busy.' } });
  });
});

const viewed = () => inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed);

/** From Home, the label searched for and its row tapped. */
async function tapped() {
  const { page } = d;
  await page.goto(`${PAGE}/#/home`);
  await page.locator('.page-row button.lens').first().click({ timeout: 20_000 });
  await page.keyboard.type('night');
  const row = page.getByRole('button', { name: `Open ${HIT.title}` }).first();
  await row.waitFor({ state: 'visible', timeout: 20_000 });
  assert.equal(await viewed(), null, 'no panel open before the tap');
  await row.click();
  await page.waitForTimeout(1500);
}

test("a label found that can't be opened now says so, and opens nothing", async () => {
  answers = false;
  await tapped();
  assert.equal(await viewed(), null);
  assert.deepEqual(sent.splice(0), [{ source: 'discogs', id: '660', name: 'Night Harbour' }]);
  assert.equal(await d.page.getByText('Discogs is busy.').count(), 1, "said once, in the server's words");
});

test('a label found by its reference alone opens its own page', async () => {
  answers = true;
  await tapped();
  assert.equal(await viewed(), 'label:la-9001');
  assert.deepEqual(sent.splice(0), [{ source: 'discogs', id: '660', name: 'Night Harbour' }]);
});
