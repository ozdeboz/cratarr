// display.js: the display an Electron check runs on (hidden.test.js's). Where there is one, or off Linux, Electron runs as it
// is. On Linux without one (a CI runner), a virtual X display (Xvfb) with a window manager on it: a bare virtual display has
// none, and a window there cannot be minimized. Without either the check refuses with what to install: skipped for want of a
// display, it would pass on nothing. Test support: the app never loads it.
'use strict';

const { spawn } = require('node:child_process');

/** The window managers a virtual display may take, the first found. */
const WINDOW_MANAGERS = ['metacity', 'openbox', 'fluxbox', 'xfwm4'];

/** How long a window manager has to take the display before the check starts. */
const SETTLE_MS = 1500;

/** `{ server, wm }` for a virtual display, or null where Electron runs as it is. `found(command)`: whether it is on
 *  the PATH. */
function displayPlan({ platform, env, found }) {
  if (platform !== 'linux' || env.DISPLAY || env.WAYLAND_DISPLAY) return null;
  if (!found('Xvfb')) {
    throw new Error('no display, and no Xvfb to make one: install xvfb (apt install xvfb), or run with a display');
  }
  const wm = WINDOW_MANAGERS.find(found);
  if (!wm) {
    throw new Error(
      `no display, and no window manager for a virtual one (${WINDOW_MANAGERS.join(', ')}): ` +
        'install one (apt install metacity), or run with a display',
    );
  }
  return { server: 'Xvfb', wm };
}

/** Starts the plan's display: Xvfb on a free number (it writes the number to fd 3), then the window manager on it. Gives
 *  `{ env, stop }`: the environment to run Electron in, and what ends both. */
function startDisplay(plan, env) {
  return new Promise((resolve, reject) => {
    const server = spawn(plan.server, ['-displayfd', '3', '-screen', '0', '1280x800x24', '-nolisten', 'tcp'], {
      stdio: ['ignore', 'ignore', 'pipe', 'pipe'],
    });
    let said = '';
    let errors = '';
    server.stderr.on('data', (d) => (errors += d));
    server.on('error', reject);
    const early = (code) => reject(new Error(`${plan.server} ended (${code}) before its display was up: ${errors.trim()}`));
    server.on('exit', early);
    server.stdio[3].on('data', (d) => {
      said += d;
      if (!said.includes('\n')) return;
      const shown = { ...env, DISPLAY: `:${said.trim()}` };
      delete shown.WAYLAND_DISPLAY;
      const wm = spawn(plan.wm, [], { env: shown, stdio: 'ignore' });
      const stop = () => {
        wm.kill();
        server.off('exit', early);
        server.kill();
      };
      wm.on('error', (e) => (stop(), reject(e)));
      setTimeout(() => {
        if (wm.exitCode === null) return resolve({ env: shown, stop });
        stop();
        reject(new Error(`${plan.wm} ended (${wm.exitCode}) before the check`));
      }, SETTLE_MS);
    });
  });
}

module.exports = { displayPlan, startDisplay, WINDOW_MANAGERS };
