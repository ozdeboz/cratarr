import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { enterCloses } from './lib/ui/enterCloses';
import { markGpu } from './lib/core/gpu';
import { provideSomethingPlays } from './lib/core/live.svelte';
// The 0075 spike's switch: the brake's rules from the WebAssembly where this browser asks for them.
import './lib/playing/brake';
// The visuals opening by themselves where this device says so (lib/visualsAuto).
import './lib/visuals/visualsAuto.svelte';
import { inputWay } from './lib/core/inputWay';
import { watchForUpdates } from './lib/core/update.svelte';
import { crossings, local } from './lib/playing/localPlayer.svelte';
import { reportLeaving } from './lib/playing/playOnTarget.svelte';
import { playsHere, somethingPlays } from './lib/playing/output.svelte';
import { reopenAfterReload } from './lib/playing/shown.svelte';

markGpu();
// Whether something plays, the player's to say, for core/live's rule on the panel beside the page: handed in before App
// mounts, as it reads the rule while it draws.
provideSomethingPlays(somethingPlays);
export default mount(App, { target: document.getElementById('app')! });
// The page has started: its own loaders from here on (index.html's still mark only covered the code coming in).
document.getElementById('boot')?.remove();

enterCloses();
inputWay();

// A new Cratarr live while this page is open: the page reloads itself when nothing would be lost. In a browser not while
// music it plays itself goes on (the app's own player goes on through a reload); the visuals, open, open again after it.
watchForUpdates({
  playsHere,
  playing: () => local.index >= 0 && !local.paused,
  onCrossing: (at) => crossings.add(at),
  leave: reportLeaving,
  beforeReload: reopenAfterReload,
});

// Installable app (PWA). Browsers only allow service workers on HTTPS or localhost; over plain http the page
// still works, it just cannot be installed.
if ('serviceWorker' in navigator && window.isSecureContext) {
  navigator.serviceWorker.register('/sw.js').catch((e) => console.warn('Service worker not registered', e));
  // What the page keeps on the device (the service worker's copy of the app and its data, the shelf, the covers; from
  // 0.16 the library's index) kept for good where the browser allows it, not let go when its space runs short (the
  // desktop app grants it, 2026-11-04; a browser decides by itself, or asks once).
  void navigator.storage?.persisted?.().then((kept) => kept || navigator.storage.persist()).catch(() => {});
}
