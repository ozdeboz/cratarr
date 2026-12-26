// e2e: both (the real server's run and the stand-in's)
// Leaving the player's full window or full screen puts back exactly what was there (0.19.1, the owner, 2026-12-08; 12-04: "the
// panel never inherits the player's"): the panel beside the page, its width, its view, and the browser's (or the window's) full
// screen as it was before the player took it. Seen on the desktop app on 0.19.0: the player made full screen, then minimised, left
// the panel in full screen. Both ways in (Over the page, Full screen), both ways out (the chevron, Esc). A record's panel, the
// player on a queue kept on the device, as e2e/player-over-panel.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { inModule } from './browser.mjs';
import { LATE_TRAIN, playerAndPanel, where as whereIs } from './views.mjs';

const d = playerAndPanel(LATE_TRAIN);
const where = () => whereIs(d.page);

/** The player brought into the panel beside the page, over the record it shows. */
async function playerBeside() {
  // Each case from the same start: not in full screen (one before may have left it on).
  if (await d.page.evaluate(() => !!document.fullscreenElement)) {
    await d.page.evaluate(() => document.exitFullscreen());
    await d.page.waitForTimeout(500);
  }
  await inModule(d.page, '/src/lib/core/panel.svelte.ts', (m, s) => m.viewOver(s), `album:cratarr/${LATE_TRAIN.id}`);
  await d.page.waitForFunction(() => [...document.querySelectorAll('aside.player-side li')].some((li) => li.textContent?.includes('Noon')), null, { timeout: 20_000 });
  await d.page.evaluate(() => (window.__row = [...document.querySelectorAll('aside.player-side li')].find((li) => li.textContent?.includes('Noon'))));
  const was = await where();
  if (!was.playerBeside) await d.page.locator('.mini-dock [aria-label^="Open the player"]').first().click();
  await d.page.locator('aside.player-side .player.in-sidebar').waitFor({ state: 'visible', timeout: 10_000 });
  // The mini-player's tap eats the click that follows it for half a second (lib/playing/MiniPlayer).
  await d.page.waitForTimeout(700);
  return was;
}

for (const into of ['Over the page', 'Full screen'])
  for (const out of ['the chevron', 'Esc'])
    test(`made full by ${into}, left by ${out}: the panel beside the page and the full screen as before`, async () => {
      const was = await playerBeside();
      const screenBefore = await d.page.evaluate(() => document.fullscreenElement?.tagName ?? null);
      await d.page.locator(`aside.player-side .player.in-sidebar button[aria-label="${into}"]`).click();
      await d.page.waitForTimeout(800);
      const full = await where();
      assert.equal(full.over, true, 'the player full window');
      if (into === 'Full screen') assert.equal(await d.page.evaluate(() => document.fullscreenElement?.tagName ?? null), 'HTML', 'the browser full screen');
      if (out === 'Esc') await d.page.keyboard.press('Escape');
      else await d.page.locator('.player:not(.in-sidebar) button[aria-label="Close the player"]').click();
      await d.page.waitForTimeout(1000);
      const back = await where();
      assert.deepEqual({ beside: back.beside, width: back.width, over: back.over, same: back.same }, { beside: 'Playlist', width: was.width, over: false, same: true }, 'the panel beside the page, its width, its view as before');
      assert.equal(await d.page.evaluate(() => document.fullscreenElement?.tagName ?? null), screenBefore, 'the full screen as before');
    });
