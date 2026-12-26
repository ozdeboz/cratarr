// The panels' one frame (lib/lists/PanelFrame; the owner, 2026-12-16, by question: "One frame, two panels"): one look for
// every panel drawn in it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');

test("every panel's list ends with the same room under it, none of a panel's own", () => {
  // Settings left 96 px for its Save bar, gone since 2026-11-02 (it saves as it goes): nothing covers that room, and the
  // mini player has its own (the owner, 2026-12-16, by question: "Shrink to 16 px").
  const frame = src('lib/lists/PanelFrame.svelte');
  assert.match(frame, /\n {2}\.scroll \{[^}]*\n {4}padding: 16px clamp\(12px, 2vw, 24px\) calc\(var\(--mini-h, 0px\) \+ 16px\);/, "the list's room: the mini player's, then 16 px");
  assert.doesNotMatch(frame, /\.scroll\.foot|foot\?: boolean|class:foot/, "no foot of a panel's own");
  assert.doesNotMatch(src('lib/settings/SettingsPanel.svelte'), /^ {2}foot$/m, 'Settings asks for none');
});
