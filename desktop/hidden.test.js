// hidden.test.js: the page hidden when its window is (`npm test`): Electron runs hidden.check.js, a window with the
// app's own page settings, and says what its page read shown, hidden to the tray and minimized. It needs a display: on
// Linux without one, a virtual one with a window manager (display.js).
'use strict';

const assert = require('node:assert/strict');
const { execFile, spawnSync } = require('node:child_process');
const path = require('node:path');
const test = require('node:test');
const { promisify } = require('node:util');
const { displayPlan, startDisplay } = require('./display');

/** Whether `command` is on the PATH. */
const found = (command) => spawnSync('sh', ['-c', `command -v ${command}`]).status === 0;

/** What hidden.check.js's page read: `{ shown, hidden, minimized }`, each `{ state, frames }`; Chromium's compositing
 *  (`gpu`), its processes that ended (`gone`), and the last of Electron's own error lines (`log`), which say why a window
 *  drew nothing where the readings cannot. */
async function read() {
  // As an app, never as Node (a test runner's own environment may say so).
  const env = { ...process.env };
  delete env.ELECTRON_RUN_AS_NODE;
  const plan = displayPlan({ platform: process.platform, env, found });
  const display = plan ? await startDisplay(plan, env) : { env, stop: () => {} };
  try {
    const run = { encoding: 'utf8', timeout: 60_000, env: display.env };
    const { stdout, stderr } = await promisify(execFile)(require('electron'), [path.join(__dirname, 'hidden.check.js')], run);
    const log = stderr.split('\n').filter((line) => /error|gpu|gl|x11|xlib/i.test(line)).slice(-8);
    return { ...JSON.parse(stdout.trim().split('\n').at(-1)), log };
  } finally {
    display.stop();
  }
}

// Whether a minimized window's page is hidden: so on Linux (this check's first green) and, by Electron's docs, on macOS.
// Electron on Windows keeps it visible and drawing (45.7.0 on Windows 11, 0.19.2's proof, 2026-12-10): neither the
// page's settings, Chromium's occlusion switch (--enable-features=CalculateNativeWinOcclusion) nor the content view
// hidden on 'minimize' changes it, the last leaving the page hidden once shown again. There the claim is only that a
// page read hidden draws nothing.
const MINIMIZED_HIDES = process.platform !== 'win32';

// 0.19.2 (the owner, 2026-12-10; seen 2026-12-07): hidden to the tray, the page still read "visible" and kept drawing,
// ~16 % CPU with music playing. Hidden, or minimized where the platform hides it, a page is hidden, its frames stopped,
// as in a browser.
test('hidden to the tray or minimized, the page is hidden and draws nothing; shown, it is visible and draws', async (t) => {
  const read_ = await read();
  const { shown, hidden, minimized } = read_;
  // What the page read, kept in the test's output: on a machine where this fails, the frames and the waits say why.
  t.diagnostic(JSON.stringify(read_));
  // The same in each failure's message: the gate shows a failed step's last lines, which the diagnostic may miss.
  const said = (what) => `${what}: ${JSON.stringify(read_)}`;
  assert.equal(shown.state, 'visible', said('shown, visible'));
  assert.notEqual(shown.after, null, said('shown, it began drawing within 30 s (a cold start: hidden.check.js)'));
  assert.ok(shown.frames > 0, said('shown, it draws'));
  assert.equal(hidden.state, 'hidden', said('hidden to the tray'));
  assert.equal(hidden.frames, 0, said('hidden, no frame drawn'));
  // Minimized at all: on Linux a window manager does it, which a bare virtual display has none of (run one on it).
  assert.ok(minimized.done, said('the window was minimized within 5 s (no window manager minimized it: run under one)'));
  if (MINIMIZED_HIDES) assert.equal(minimized.state, 'hidden', said('minimized'));
  if (minimized.state === 'hidden') assert.equal(minimized.frames, 0, said('minimized, no frame drawn'));
});
