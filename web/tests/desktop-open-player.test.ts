// The owner, 2026-12-17, by question (0.19.7): the house's "show music" opens the full player over the page in the desktop
// app, whatever the window's width, as the player's corner button does; not the screen's full screen. The app tells the page
// by CratarrDesktop.onOpenPlayer (desktop/player.js, preload.js); one rule puts the player over the page for both.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { srcText as source } from './harness/pageSource.ts';

test("the desktop app's word opens the player over the page, by the corner button's own rule", () => {
  assert.match(source('lib/core/desktop.ts'), /onOpenPlayer\?: \(f: \(\) => void\) => void/, "the app's word, absent in an app from before");
  const live = source('lib/core/live.svelte.ts');
  assert.match(live, /export function playerOverPage\(\) \{\n  panel\.playerTop = false;\n  player\.full = true;\n\}/, 'one rule');
  const now = source('lib/playing/NowPlaying.svelte');
  assert.match(now, /aria-label="Over the page" onclick=\{playerOverPage\}/, 'the corner button by it');
  assert.doesNotMatch(now, /function maximise\(\)/, 'no second copy');
  assert.match(source('App.svelte'), /desktop\?\.onOpenPlayer\?\.\(playerOverPage\)/, "the app's word by it");
});
