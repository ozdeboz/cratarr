// display.test.js: where the hidden check's Electron runs (`npm test`). On Linux without a display, a virtual X display with a
// window manager on it: xvfb-run's bare display has none, so a window there cannot be minimized and the check's minimized
// step read the page "visible" on nothing it could hold. Without the two, the check refuses, naming what to install:
// skipped for want of a display, it would pass on nothing.
'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const { displayPlan, WINDOW_MANAGERS } = require('./display');

const has = (...names) => (command) => names.includes(command);

test('with a display, or off Linux, Electron runs as it is', () => {
  assert.equal(displayPlan({ platform: 'linux', env: { DISPLAY: ':0' }, found: has() }), null);
  assert.equal(displayPlan({ platform: 'linux', env: { WAYLAND_DISPLAY: 'wayland-0' }, found: has() }), null);
  assert.equal(displayPlan({ platform: 'win32', env: {}, found: has() }), null);
  assert.equal(displayPlan({ platform: 'darwin', env: {}, found: has() }), null);
});

test('on Linux without a display: Xvfb, and the first window manager found on it', () => {
  assert.deepEqual(displayPlan({ platform: 'linux', env: {}, found: has('Xvfb', 'fluxbox', 'openbox') }), { server: 'Xvfb', wm: 'openbox' });
  assert.deepEqual(displayPlan({ platform: 'linux', env: {}, found: has('Xvfb', ...WINDOW_MANAGERS) }), { server: 'Xvfb', wm: WINDOW_MANAGERS[0] });
  assert.deepEqual(WINDOW_MANAGERS, ['metacity', 'openbox', 'fluxbox', 'xfwm4']);
});

test('without Xvfb or a window manager, it refuses with the install line, never skips', () => {
  assert.throws(() => displayPlan({ platform: 'linux', env: {}, found: has('metacity') }), /apt install xvfb/);
  assert.throws(() => displayPlan({ platform: 'linux', env: {}, found: has('Xvfb') }), /metacity, openbox, fluxbox, xfwm4[^]*apt install metacity/);
});

test('the hidden check runs on that display, not on a bare xvfb-run', () => {
  const check = fs.readFileSync(path.join(__dirname, 'hidden.test.js'), 'utf8');
  assert.match(check, /require\('\.\/display'\)/);
  assert.doesNotMatch(check, /xvfb-run/);
});
