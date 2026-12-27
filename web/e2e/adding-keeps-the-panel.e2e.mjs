// e2e: both (the real server's run and the stand-in's)
// A record added to Music keeps its panel (CPY-8): its copy moves in the Library's list at once, and whatever the server says of it
// until its library is built again, no such record in the list, no such record asked by its id, the panel stays on it and shows it
// again. Cratarr's answers are the test's (context.route; service workers blocked).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileDevice, inModule, PAGE, signedInPage } from './browser.mjs';

const ID = 'al-9001';
const [INCOMING, MUSIC] = ['/in', '/music'];
const library = (id, name, kind) => ({ id, name, kind, fetcher: null, owner: null, mine: false, colour: null, quality: 'cd', seen: true, seen_why: null, naming: null });
const LIBRARIES = [library(MUSIC, 'Music', 'main'), library(INCOMING, 'Incoming', 'incoming')];
const copy = (at) => ({ library: at, format: 'MP3', kbps: 320, bits: null, rate: null, deletable: true, keepable: at === INCOMING, keep_to: null, lacks: [], plays: true, added: null, size: 1, tracks: 1, job: null });
const record = (at) => ({ id: ID, title: 'Earth Is Begging', artist: 'Orbit Lane', year: 2005, added: null, path: null, tracks: 1, format: 'MP3', bitrate_kbps: 320, tags: [], library: at, copies: [copy(at)] });
const ROWS = [{ entry: 'e-0', file: 'Noon.mp3', id: 'tr-900', name: 'Noon', artist: 'Orbit Lane', album: 'Earth Is Begging', duration_secs: 200, missing: false, album_id: ID }];

/** What the server has the record as now: in this library, or `null` while its library is built again. */
let at = INCOMING;
const d = fileDevice(undefined, async (device) => {
  const { context, page } = await signedInPage(device, { viewport: { width: 1280, height: 900 }, serviceWorkers: 'block' }, 'ann');
  device.page = page;
  await context.route(/\/api\/albums(\?|$)/, (route) =>
    route.fulfill({ json: { whose: 'ann', albums: [], sources: [{ id: 'cratarr', label: 'Cratarr', supported: true, albums: at ? [record(at)] : [], error: null, as_of: 1, library_info: LIBRARIES }], trash_days: 14, music: null } }),
  );
  await context.route(new RegExp(`/api/albums/cratarr/${ID}(\\?|$)`), (route) =>
    at
      ? route.fulfill({ json: { source: 'cratarr', id: ID, title: 'Earth Is Begging', artist: 'Orbit Lane', year: 2005, genres: [], format: 'MP3', bitrate_kbps: 320, rows: ROWS } })
      : route.fulfill({ status: 404, json: { error: 'That record is not in the library.' } }),
  );
});

/** The library the page's list has the record in; none where the list has no such record. */
const listed = () => inModule(d.page, '/src/lib/library/albums.svelte.ts', (m, id) => m.listedAlbum('cratarr', id)?.a.copies[0].library ?? null, ID);
const viewed = () => inModule(d.page, '/src/lib/core/panel.svelte.ts', (m) => m.panel.viewed);
const readAgain = () => inModule(d.page, '/src/lib/library/albums.svelte.ts', (m) => m.readLibrary(true).then(() => {}, () => {}));

test("a record added to Music while its panel is open: the panel stays on it, also while the server's library is built again", async () => {
  const { page } = d;
  await page.goto(`${PAGE}/#/library`);
  await page.locator('section, main').first().waitFor({ state: 'visible', timeout: 20_000 });
  await inModule(page, '/src/lib/core/panel.svelte.ts', (m, s) => m.viewPlaylist(s), `album:cratarr/${ID}`);
  const panel = page.locator('aside').filter({ hasText: 'Noon' }).first();
  await panel.waitFor({ state: 'visible', timeout: 20_000 });

  // Added: the copy moved in the list, as the tap's answer has it (lib/records/sheet/Record).
  await inModule(page, '/src/lib/library/albums.svelte.ts', (m, went) => m.copiesMoved([went]), { source: 'cratarr', id: ID, from: INCOMING, to: MUSIC });
  assert.deepEqual([await listed(), await viewed()], [MUSIC, `album:cratarr/${ID}`], 'at the tap');
  at = null;
  await readAgain();
  await page.waitForTimeout(1500);
  assert.deepEqual([await listed(), await viewed()], [null, `album:cratarr/${ID}`], "the server's list without it, its library being built");
  assert.ok(await panel.isVisible(), 'its tracks still shown');
  at = MUSIC;
  await readAgain();
  await page.waitForTimeout(1500);
  assert.deepEqual([await listed(), await viewed()], [MUSIC, `album:cratarr/${ID}`], 'in Music');
  assert.ok(await panel.isVisible());
});
