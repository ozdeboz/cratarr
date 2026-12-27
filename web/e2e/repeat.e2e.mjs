// e2e: real server (it plays the fixture library's own sound: the stand-in has no streams)
// Repeat in a real browser, on a real stream (MORE-8, MORE-9; decision 0033, amended 2026-12-21): an album of six tracks of three
// seconds goes round, its next round waiting marked, and the round played goes from the queue under the music: the element plays on
// without a stop, a new address or a wait. Chosen in More music, said on its button; a clear asks first.
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { device, inModule, signIn } from './browser.mjs';

const PLAYER = '/src/lib/playing/localPlayer.svelte.ts';
const TRACKS = 6;
let d;
before(async () => {
  d = await device(['--autoplay-policy=no-user-gesture-required']);
  await signIn(d.page, 'ann');
});
after(async () => {
  assert.deepEqual(d.errors, [], 'the page threw nothing');
  await d.browser.close();
});

const state = () => inModule(d.page, PLAYER, (m) => ({ index: m.local.index, repeat: m.local.repeat, paused: m.local.paused, names: m.local.queue.map((t) => (t.lane === 'repeat' ? `${t.name}*` : t.name)) }));

/** Tide Tables from its first track, what the element does meanwhile written down (`window.heard`). */
async function plays() {
  const tracks = await d.page.evaluate(async () => {
    const get = (at) => fetch(at).then((r) => r.json());
    const [record] = (await get('/api/search?q=tide%20tables&kinds=album')).groups.album.items;
    const id = record.subject.split('/').at(-1);
    const view = await get(`/api/albums/cratarr/${id}`);
    return view.rows.map((t) => ({ source: 'cratarr', id: t.id, name: t.name, artist: t.artist ?? null, album: 'Tide Tables', album_id: id, duration_secs: t.duration_secs ?? null }));
  });
  assert.equal(tracks.length, TRACKS);
  await inModule(
    d.page,
    PLAYER,
    (m, tracks) => {
      const el = m.engineAudio();
      window.heard = { loads: 0, waits: 0, pauses: 0, order: [] };
      el.addEventListener('emptied', () => window.heard.loads++);
      el.addEventListener('waiting', () => window.heard.waits++);
      el.addEventListener('pause', () => window.heard.pauses++);
      m.playQueue(tracks, 0, 'Tide Tables');
      setInterval(() => {
        const now = m.local.queue[m.local.index]?.name;
        if (now && window.heard.order.at(-1) !== now) window.heard.order.push(now);
      }, 100);
    },
    tracks,
  );
  return tracks.map((t) => t.name);
}

test('an album goes round under the music: its next round marked, the one played gone, nothing loaded again', async () => {
  const names = await plays();
  await d.page.waitForFunction(() => window.heard.order.length >= 1, null, { timeout: 15_000 });
  await inModule(d.page, PLAYER, (m) => m.setRepeat('all'));
  const from = await d.page.evaluate(() => ({ ...window.heard, order: undefined }));
  // Into the third round: two seams.
  await d.page.waitForFunction((n) => window.heard.order.length >= n, 2 * TRACKS + 2, { timeout: 60_000 });
  const { order, loads, waits, pauses } = await d.page.evaluate(() => window.heard);
  assert.deepEqual(order.slice(0, 2 * TRACKS + 2), [...names, ...names, ...names.slice(0, 2)], 'every track in turn');
  assert.deepEqual({ loads, pauses }, { loads: from.loads, pauses: from.pauses }, 'one stream throughout, never stopped');
  assert.ok(waits - from.waits <= 1, `no wait at a seam: ${waits - from.waits}`);
  const now = await state();
  assert.ok(now.index < TRACKS, `its place in the album: ${now.index}`);
  assert.ok(now.names.length <= 2 * TRACKS, `a round and the next at most: ${now.names.length}`);
  assert.equal(now.paused, false);
});

test('More music has it beside Stop, and its button says so', async () => {
  await inModule(d.page, PLAYER, (m) => m.setRepeat('off'));
  await inModule(d.page, '/src/lib/core/live.svelte.ts', (m) => void (m.player.full = true));
  const button = d.page.getByRole('button', { name: 'More music', exact: true });
  await button.waitFor({ state: 'visible', timeout: 15_000 });
  await button.click();
  const autoplay = d.page.getByRole('radiogroup', { name: 'Autoplay' }).or(d.page.getByLabel('Autoplay')).first();
  await autoplay.getByText('Repeat', { exact: true }).click();
  assert.equal((await state()).repeat, 'all');
  if (process.env.E2E_SHOTS) await d.page.screenshot({ path: `${process.env.E2E_SHOTS}/repeat-more-music.png` });
  await d.page.keyboard.press('Escape');
  assert.equal(await button.getAttribute('aria-pressed'), 'true');
});

test('a clear asks first: Stop after this track turns repeat off, and the playing track is the last', async () => {
  await inModule(d.page, PLAYER, (m) => m.setRepeat('all'));
  await inModule(d.page, '/src/lib/playing/fillAsk.svelte.ts', (m) => m.clearQueue());
  const stop = d.page.getByRole('menuitem', { name: 'Stop after this track' });
  await stop.waitFor({ state: 'visible', timeout: 10_000 });
  if (process.env.E2E_SHOTS) await d.page.screenshot({ path: `${process.env.E2E_SHOTS}/repeat-asks.png` });
  await stop.click();
  const now = await state();
  assert.deepEqual([now.repeat, now.names.length], ['off', now.index + 1]);
});
