// A page's window beside pageGlobals' stand-ins (which leave `window` out), for the isolated tests whose page starts as in a
// browser: `window` itself, so the account kept here is known at the first line (lib/core/account); the screen and the media
// queries, read as the page's modules load; a navigator online, with a service worker; and the page's pollers, which start
// once there is a window, as timers that let a test end. A test whose browser differs says so after it. Import it after
// pageGlobals, before any of the page's modules.
import './pageScreen.ts';

const g = globalThis as Record<string, unknown>;
const every = setInterval;
g.setInterval = (...args: Parameters<typeof setInterval>) => every(...args).unref();
Object.defineProperty(globalThis, 'navigator', { value: { onLine: true, serviceWorker: { addEventListener() {} } }, configurable: true });
