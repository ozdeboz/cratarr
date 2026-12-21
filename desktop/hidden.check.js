// hidden.check.js: run by Electron (hidden.test.js): a window as the app's (window.js' page settings, in the taskbar: a window
// out of it is never minimized as one), shown without focus, then hidden as the tray hides it, shown, then minimized. Prints what its page read each time, as one JSON line.
'use strict';

const { app, BrowserWindow } = require('electron');
const { WEB_PREFERENCES } = require('./window');

// The page: what it reads of its visibility, and how many frames it draws (a requestAnimationFrame loop, as the page's
// animations run).
const PAGE = `<!doctype html><title>hidden</title><script>
  window.frames_ = 0;
  const loop = () => { window.frames_++; requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
</script>`;

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** Whether `win` says `event` within `ms`. */
const said = (win, event, ms) =>
  new Promise((resolve) => {
    const done = () => {
      clearTimeout(late);
      resolve(true);
    };
    const late = setTimeout(() => {
      win.off(event, done);
      resolve(false);
    }, ms);
    win.once(event, done);
  });

/** The page's state over `ms`: its visibility at the end, and the frames drawn meanwhile. */
async function over(win, ms) {
  const before = await win.webContents.executeJavaScript('window.frames_');
  await wait(ms);
  const [after, state] = await win.webContents.executeJavaScript('[window.frames_, document.visibilityState]');
  return { state, frames: after - before };
}

app.whenReady().then(async () => {
  const win = new BrowserWindow({ width: 240, height: 160, show: false, webPreferences: { ...WEB_PREFERENCES } });
  await win.loadURL(`data:text/html,${encodeURIComponent(PAGE)}`);
  win.showInactive();
  await wait(300);
  const shown = await over(win, 500);
  win.hide();
  await wait(300);
  const hidden = await over(win, 700);
  win.showInactive();
  await wait(300);
  // Minimized when the window says so, never after a fixed wait: on X11 the window manager minimizes it some 300-500 ms after
  // it is asked (more when busy), and the window draws until then (the Studio's measure, 2026-12-21: from 'minimize' on, 0
  // frames). Then a moment for a frame already begun.
  const minimizing = said(win, 'minimize', 5000);
  win.minimize();
  const done = await minimizing;
  await wait(200);
  const minimized = { ...(await over(win, 700)), done };
  process.stdout.write(`${JSON.stringify({ shown, hidden, minimized })}\n`);
  app.exit(0);
});
