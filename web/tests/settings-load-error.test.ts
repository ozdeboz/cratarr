// 0.19.4 (the owner, 2026-12-11, a tablet's Account: "Cannot reach the Cratarr server" under "Connected to Cratarr"): the
// server's settings read once failed (the app starting), and its error stood for good. The read's next answer never cleared it
// (lib/settings/editor's load), and its notice stood over every part of Settings, the device's and the account's own too, which
// read nothing of the server's settings. The error lasts until an answer comes; it is said only over the parts that read those
// settings, with Try again.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { libText as read } from './harness/lib.ts';

test("the server's settings read answering clears its last failure", () => {
  const editor = read('settings/editor.svelte.ts');
  const load = editor.slice(editor.indexOf('load = () => {'), editor.indexOf('fill = (next'));
  const answered = load.slice(load.indexOf('getSettings()'), load.indexOf('.catch('));
  assert.ok(answered.includes('this.loadError = null'), 'an answer clears the error');
});

test("the server's settings' failure is said only over the parts that read them, with Try again", () => {
  const panel = read('settings/SettingsPanel.svelte');
  const notice = panel.indexOf('<Notice text={ed.loadError}');
  assert.ok(notice > 0, 'the notice is there');
  assert.equal(panel.indexOf('<Notice text={ed.loadError}', notice + 1), -1, 'once');
  const own = panel.indexOf("{:else if section === 'diagnostics'}");
  const settingsParts = panel.indexOf("{:else if section === 'connections'}");
  assert.ok(own > 0 && notice > own && notice < settingsParts, "after the device's and the account's own parts, over the server's");
  const line = panel.slice(notice, panel.indexOf('\n', notice));
  assert.ok(line.includes('onretry={() => ed.load()}'), 'Try again reads them again');
});
