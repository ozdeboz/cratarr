// e2e: stand-in (it has Cratarr sit on Home's answers: /api/standin/hold)
// The search opens before its page shows, and Home gives way to it (APP-7), in a real browser with its real service worker: the
// few connections it keeps to one server are the browser's own, and an ask let go of frees one only if the worker lets go too.
// What each part does by itself: tests/isolated/search-before-page, home-gives-way and worker-lets-go.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileDevice, inModule, signIn } from './browser.mjs';
import { until } from './views.mjs';

const HOME = ['/api/home/', '/api/health/report'];
const HIT = { kind: 'album', subject: 'album:cratarr/al-9001', title: 'Late Train', artist: 'Orbit Lane', score: 1, matched: [] };
const FINDS = { groups: { album: { total: 1, items: [HIT] } }, top: [HIT] };

/** Cratarr sits on `paths` from here on; with none, it answers all it sat on. */
const hold = (page, paths) => page.evaluate((v) => fetch('/api/standin/hold', { method: 'POST', body: JSON.stringify(v) }).then((r) => r.ok), paths ? { paths, search: FINDS } : {});
/** The asks Cratarr still sits on: those whose connection lasts. */
const waiting = () => fetch(`${process.env.E2E_PAGE}/api/standin/held`).then((r) => r.json());

const d = fileDevice((x) => hold(x.page).catch(() => {}));

const seen = (page) =>
  page.evaluate(() => {
    const field = document.querySelector('.page-row input[type=search]');
    return {
      holding: !!document.querySelector('.page .hold.holding'),
      words: field?.value ?? null,
      typedIn: !!field && document.activeElement === field,
      found: [...document.querySelectorAll('section.global')].some((s) => s.innerText.includes('Late Train') && s.getBoundingClientRect().height > 0),
      sign: [...document.querySelectorAll('.hold-sign')].some((s) => s.getBoundingClientRect().height > 0),
      scroll: Math.round(scrollY),
    };
  });
const lens = (page) => page.locator('.page-row button.lens').first();

/** The Library showing, nothing of Home seen yet in this page, and Cratarr sitting on `paths`. */
async function onLibrary(page, paths = HOME) {
  await hold(page);
  await page.evaluate(() => void (location.hash = '#/library'));
  await page.reload();
  await lens(page).waitFor({ state: 'visible', timeout: 20_000 });
  await until(() => seen(page), (s) => !s.holding, 'the Library shown', 20_000);
  await hold(page, paths);
}

test('a page getting ready says so after a moment', async () => {
  const { page } = d;
  await signIn(page, 'ann');
  await onLibrary(page);
  await page.evaluate(() => void (location.hash = '#/home'));
  const said = await until(() => seen(page), (s) => s.holding && s.sign, 'the loading sign over Home', 4_000);
  assert.equal(said.found, false);
});

test('the search opens while Home loads, and finds: Home lets go of what it waited for', async () => {
  const { page } = d;
  await onLibrary(page);
  await page.getByRole('link', { name: 'Home' }).first().click();
  await until(waiting, (w) => w.filter((p) => p.startsWith('/api/home/')).length >= 3, 'Home asking', 5_000);
  assert.equal((await seen(page)).holding, true, 'Home is not shown yet');
  assert.equal(await page.locator('.page-row button[aria-label="Back"]').first().evaluate((b) => !!b.closest('[inert]')), true, 'Back waits for it');
  await lens(page).click({ timeout: 1_500 });
  await page.keyboard.type('late');
  await until(() => seen(page), (s) => s.found, 'the results, Home still unanswered', 5_000);
  assert.deepEqual(await waiting(), [], "none of Home's asks holds a connection");
  assert.equal((await seen(page)).sign, false, 'no loading sign over them');
});

test('Home showing takes nothing: the words, the results, the field and the place stay', async () => {
  const { page } = d;
  const after = await until(() => seen(page), (s) => !s.holding, 'the hold given up', 15_000);
  await page.waitForTimeout(500);
  assert.deepEqual(await seen(page), { ...after, holding: false, words: 'late', typedIn: true, found: true, sign: false, scroll: 0 });
  assert.deepEqual(await waiting(), [], 'and it asks nothing while it is searched');
});

test('the search over, Home asks again and shows', async () => {
  const { page } = d;
  await page.locator('.page-row button[aria-label="Clear the search"]').first().click();
  await until(waiting, (w) => w.includes('/api/home/new'), 'Home asking again', 5_000);
  assert.equal(await page.locator('.home .failed').count(), 0, 'nothing let go of is said to have failed');
  await hold(page);
  await until(waiting, (w) => !w.length, 'answered', 5_000);
});

test('a picture not in yet frees its connection too, and is asked again after', async () => {
  const { page } = d;
  await hold(page, ['/api/albums/cratarr/']);
  await page.evaluate(() => {
    const place = Object.assign(document.createElement('div'), { id: 'late-pictures' });
    place.append(Object.assign(new Image(), { src: '/api/albums/cratarr/al-9001/cover?size=300' }));
    document.body.append(place);
  });
  await until(waiting, (w) => w.length === 1, 'the picture asked', 5_000);
  await inModule(page, '/src/lib/ui/letGoPictures.ts', (m) => void (window.picturesBack = m.letGoOfPictures(document.querySelector('#late-pictures'))));
  assert.deepEqual(await until(waiting, (w) => !w.length, 'let go of', 5_000), []);
  await page.evaluate(() => window.picturesBack());
  await until(waiting, (w) => w.length === 1, 'asked again', 5_000);
  await page.evaluate(() => document.querySelector('#late-pictures').remove());
  await hold(page);
});

test("the page before's words are gone when the search opens, and what is typed stays when the page shows", async () => {
  const { page } = d;
  await onLibrary(page);
  await lens(page).click();
  await page.keyboard.type('noon');
  await page.evaluate(() => void (location.hash = '#/home'));
  await until(waiting, (w) => w.length >= 3, "Home asking: the page before's words are not its search", 5_000);
  await lens(page).click({ timeout: 1_500 });
  assert.equal((await seen(page)).words, '', "opened empty, not with the Library's words");
  await page.keyboard.type('late');
  await until(() => seen(page), (s) => s.found, 'the results', 5_000);
  await until(() => seen(page), (s) => !s.holding, 'Home shown', 15_000);
  assert.equal((await seen(page)).words, 'late');
});

test('the app opened on Home, its answers still out: a search is asked and finds', async () => {
  const { page } = d;
  await hold(page, HOME);
  await page.evaluate(() => void (location.hash = '#/home'));
  await page.reload({ waitUntil: 'commit' });
  await lens(page).click({ timeout: 20_000 });
  await until(waiting, (w) => w.length >= 3, 'Home asking', 10_000);
  await page.keyboard.type('late');
  const said = await until(() => seen(page), (s) => s.found, 'the results', 6_000);
  assert.equal(said.words, 'late');
  assert.deepEqual(await waiting(), [], "none of Home's asks holds a connection");
});

test('any other page the same: words typed before Discover shows are there when it does', async () => {
  const { page } = d;
  await hold(page);
  await page.evaluate(() => void (location.hash = '#/home'));
  await page.reload();
  await until(() => seen(page), (s) => !s.holding, 'Home shown', 20_000);
  await page.evaluate(() => void (location.hash = '#/discover'));
  await hold(page, ['/api/discover']);
  await lens(page).click({ timeout: 1_500 });
  await page.keyboard.type('late');
  await hold(page);
  await until(() => seen(page), (s) => !s.holding, 'the page shown', 15_000);
  assert.equal(await inModule(page, '/src/lib/lists/pageView.svelte.ts', (m) => m.pageView.query), 'late');
});
