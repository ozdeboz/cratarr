// What the browser tests that open a record or an artist bring with them: the stand-in (e2e/standin.mjs) lists no records of
// its own (its /api/albums is empty), so a test opens what the device keeps (the index it serves, read with Cratarr gone, as
// e2e/offline does), or answers the few asks a view makes itself (page.route).
import { fileDevice, inModule, PAGE, signedInPage } from './browser.mjs';

/** The stand-in gone (`down`: every ask of it fails, as Cratarr out of reach) or back (`up`). */
export const standin = (page, what) => page.evaluate((w) => fetch(`/api/standin/${w}`).then((r) => r.json()), what);

/** `ask()` again every 250 ms until `ok`; past `ms`, a failure saying `what` and the last answer. */
export async function until(ask, ok, what, ms = 45_000) {
  const end = Date.now() + ms;
  for (;;) {
    const now = await ask().catch((e) => e);
    if (ok(now)) return now;
    if (Date.now() > end) throw new Error(`${what}: ${JSON.stringify(now)}`);
    await new Promise((go) => setTimeout(go, 250));
  }
}

/** The Library as the device keeps it: the stand-in's index read in, then Cratarr gone, so its records are the index's.
 *  Each record's tile or row: `li[data-subject]` with its `View <title>` button. Bring the stand-in back (`standin(page,
 *  'up')`) when done: the next test shares it. */
export async function libraryFromIndex(page, { beforeDown } = {}) {
  await until(() => inModule(page, '/src/lib/core/deviceSync.svelte.ts', (m) => [m.indexSync.rev, m.indexSync.covers]), ([index, covers]) => index !== null && index === covers, 'the index', 60_000);
  await page.goto(`${PAGE}/#/library`);
  await page.reload();
  // `beforeDown`: what a test sets up in the page just before Cratarr goes (a watch on what it says then).
  if (beforeDown) await beforeDown(page);
  await standin(page, 'down');
  await page.locator('li[data-subject] button[aria-label^="View "]').first().waitFor({ state: 'visible', timeout: 45_000 });
}

/** An artist of one track on another's record, as Cratarr answers their panel: no records of their own, the one they appear
 *  on, and their list's profile (the filter's answer), so the panel shows their facts. Answered here (page.route). */
export async function oneTrackArtist(page, name) {
  const record = { id: 'al-9001', title: 'Late Train OST', artist: 'Various Artists', year: 2005, added: null, path: null, tracks: 1, format: 'MP3', bitrate_kbps: 320, tags: [] };
  const row = { entry: 'e-9001', file: 'Signal Box.mp3', id: 'tr-9001', name: 'Signal Box', artist: name, album: record.title, duration_secs: 200, missing: false, album_id: record.id };
  await page.route(/\/api\/artists\/cratarr\?/, (route) => route.fulfill({ json: { source: 'cratarr', name, albums: [], appears_on: [record], rows: [row], favorite: false } }));
  await page.route(/\/api\/filter(\?|$)/, async (route) => {
    const body = route.request().postDataJSON?.() ?? null;
    if (body?.list?.kind !== 'artist') return route.continue();
    const profile = {
      tracks: 1,
      heard: 0,
      styles: ['House'],
      artists: [],
      numbers: [{ key: 'year', lo: 2005, hi: 2005, bins: [1], q1: 2005, mid: 2005, q3: 2005, one: 2005 }],
      moods: [],
    };
    await route.fulfill({ json: { source: 'cratarr', items: 'tracks', keys: ['tr-9001'], passed: 1, total: 1, axes: [], tempo: { bands: [], with_tempo: 0, total: 1 }, profile, reasons: [], all_back: 0 } });
  });
}

/** A track kept on this device as the page keeps it (lib/offline: its list entry, its stream in the service worker's cache), so
 *  it plays with Cratarr gone (as e2e/offline keeps one). */
export const keepStream = (page, who, id, album) =>
  page.evaluate(
    async ({ who, id, album }) => {
      const list = `cratarr-offline-index-2@${who}`;
      const kept = JSON.parse(localStorage.getItem(list) ?? '{}');
      kept[`cratarr/${id}`] = { source: 'cratarr', id, name: id, artist: null, album: null, album_id: album, duration_secs: 1, bytes: 1, at: 1 };
      localStorage.setItem(list, JSON.stringify(kept));
      await (await caches.open('cratarr-offline-2')).put(`/api/stream/cratarr/${id}`, new Response('sound'));
    },
    { who, id, album },
  );

/** A record of Cratarr's own found by one of its tracks, as Cratarr answers (page.route; with service workers blocked, so
 *  they reach the stubs): the Library's one record, Late Train OST (three tracks, one of them Noon), the server's search
 *  finding it by that track, and its own view. */
export async function recordFoundByTrack(page) {
  const id = 'al-9001';
  const record = { id, title: 'Late Train OST', artist: 'Various Artists', year: 2005, added: null, path: null, tracks: 3, format: 'MP3', bitrate_kbps: 320, tags: [] };
  const titles = ['Signal Box', 'Noon', 'Night Freight'];
  const rows = titles.map((t, k) => ({ entry: `e-${k}`, file: `${t}.mp3`, id: `tr-90${k}`, name: t, artist: 'Orbit Lane', album: record.title, duration_secs: 200, missing: false, album_id: id }));
  await page.route(/\/api\/albums(\?|$)/, (route) =>
    route.fulfill({ json: { whose: 'ann', albums: [], sources: [{ id: 'cratarr', label: 'Cratarr', supported: true, albums: [record], error: null, as_of: 1, library_info: [] }], trash_days: 14, music: null } }),
  );
  await page.route(/\/api\/search\?/, (route) => {
    const q = new URL(route.request().url()).searchParams.get('q') ?? '';
    const hit = /noon/i.test(q);
    const item = { kind: 'album', subject: `album:cratarr/${id}`, title: record.title, artist: record.artist, score: 1, matched: [{ on: 'track', text: 'Noon' }] };
    return route.fulfill({ json: { q, groups: hit ? { album: { total: 1, items: [item] } } : {}, top: hit ? [item] : [] } });
  });
  await page.route(new RegExp(`/api/albums/cratarr/${id}(\\?|$)`), (route) =>
    route.fulfill({ json: { source: 'cratarr', id, title: record.title, artist: record.artist, year: 2005, genres: [], format: 'MP3', bitrate_kbps: 320, rows } }),
  );
  return { record, titles };
}

/** Discover's Alike with one card, as Cratarr answers (page.route; service workers blocked): a record suggested as like one the
 *  account plays, its menu the sheet a tap on the card opens. Its mode set to Alike. */
export async function discoverAlike(page) {
  const card = {
    key: 'k-late-train', album: 'Late Train OST', artist: 'Various Artists', artist_key: 'various artists', year: 2005, release_group: null, cover: null,
    links: [], new_artist: false, why: ['Like Kite Theory'], mode: 'alike', alike: [{ seed: 'Kite Theory', value: 0.9 }], genres: ['House'], score: 1,
  };
  const view = { found: { at: 1, albums: [card], notes: [] }, services: { listenbrainz: true, lastfm: false }, lidarr: false, may_request: true, requests: {}, favourite_artists: [] };
  await page.route(/\/api\/discover(\/open)?(\?|$)/, (route) => route.fulfill({ json: view }));
  await inModule(page, '/src/lib/core/prefs.svelte.ts', (m) => void (m.prefs.discoverMode = 'alike'));
  return card;
}

/** The Library is the test's own `records` (the shape of the album list's), each with its one track; the rest of Cratarr answers as
 *  it is. */
export async function onlyRecords(context, records) {
  await context.route(/\/api\/albums(\?|$)/, (route) =>
    route.fulfill({ json: { whose: 'ann', albums: [], sources: [{ id: 'cratarr', label: 'Cratarr', supported: true, albums: records, error: null, as_of: 1, library_info: [] }], trash_days: 14, music: null } }),
  );
  await context.route(/\/api\/albums\/cratarr\/[^/?]+(\?|$)/, (route) => {
    const r = records.find((x) => new URL(route.request().url()).pathname.endsWith(`/${x.id}`));
    if (!r) return route.continue();
    const rows = [{ entry: 'e-0', file: 'Noon.mp3', id: `tr-${r.id}`, name: 'Noon', artist: 'Orbit Lane', album: r.title, duration_secs: 200, missing: false, album_id: r.id }];
    return route.fulfill({ json: { source: 'cratarr', id: r.id, title: r.title, artist: r.artist, year: r.year, genres: [], format: r.format, bitrate_kbps: r.bitrate_kbps, rows } });
  });
}

/** Every search finds `record` alone, nothing beyond the library. */
export async function searchFinds(context, record) {
  const hit = { kind: 'album', subject: `album:cratarr/${record.id}`, title: record.title, artist: record.artist, score: 1, matched: [] };
  await context.route(/\/api\/search\?/, (route) => {
    const q = new URL(route.request().url()).searchParams.get('q') ?? '';
    return route.fulfill({ json: { q, groups: { album: { total: 1, items: [hit] } }, top: [hit] } });
  });
  await context.route(/\/api\/search\/beyond(\?|$)/, (route) => route.fulfill({ json: { albums: [], artists: [] } }));
}

/** A record of one track, Noon, for a test that needs any record. */
export const LATE_TRAIN = { id: 'al-9001', title: 'Late Train OST', artist: 'Orbit Lane', year: 2005, added: null, path: null, tracks: 1, format: 'MP3', bitrate_kbps: 320, tags: [] };

/** A file's one page, signed in, its Library the test's own `records`: the file's device (browser.mjs), its `context` and `page`
 *  that page's; `then` what else the file needs before its tests. */
export const recordsPage = (records, then = async () => {}, width = 1280) =>
  fileDevice(undefined, async (d) => {
    Object.assign(d, await signedInPage(d, { viewport: { width, height: 900 }, serviceWorkers: 'block' }, 'ann'));
    await onlyRecords(d.context, records);
    await then(d);
  });

/** A queue kept on the device: two songs, paused at the first. */
const song = (id) => ({ entry: `e-${id}`, source: 'cratarr', id, name: `Song ${id}`, artist: 'Orbit Lane', album: null, album_id: null, duration_secs: 200 });
const QUEUE = { id: 'q-kept', name: 'On the road', renamed: false, updated: 1, tracks: [song('a'), song('b')], index: 0, position: 42, playing: false, shuffled: false, repeat: 'off', radio: false, radioBy: 'track', radioCount: 5, skipFavourites: false, autoplay: null, ahead: true };
/** `recordsPage` on a wide window, the panel beside the Library and the player on a queue kept on the device. */
export const playerAndPanel = (record) =>
  recordsPage(
    [record],
    async ({ page }) => {
      await page.evaluate((q) => localStorage.setItem('cratarr-queue-now@ann', JSON.stringify(q)), QUEUE);
      await page.goto(`${PAGE}/#/library`);
      await page.reload();
      await page.locator('aside.player-side').waitFor({ state: 'visible', timeout: 20_000 });
    },
    1400,
  );

/** Where things are: the panel beside the page (its label, its width), over it (its layer), the mini-player, the player over
 *  everything, and whether the panel's track row marked at the start is still the one shown (never drawn again). */
export const where = (page) =>
  page.evaluate(() => {
    const side = document.querySelector('aside.player-side');
    const row = [...document.querySelectorAll('aside.player-side li, .playlist-layer li')].find((li) => li.textContent?.includes('Noon'));
    return {
      beside: side ? side.getAttribute('aria-label') : null,
      width: side ? Math.round(side.getBoundingClientRect().width) : null,
      layer: !!document.querySelector('.playlist-layer'),
      mini: !!document.querySelector('.mini-dock'),
      over: [...document.querySelectorAll('.player')].some((p) => !p.classList.contains('in-sidebar') && p.getBoundingClientRect().width > 0),
      playerBeside: !!document.querySelector('aside.player-side .player.in-sidebar'),
      same: !!row && row === window.__row && row.isConnected,
    };
  });
