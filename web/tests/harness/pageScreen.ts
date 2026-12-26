// A page's `window` and screen beside pageGlobals' stand-ins (which leave `window` out): `window` itself, so the account
// kept here is known at the first line (lib/core/account), and the screen and the media queries, read as the page's
// modules load. Nothing else of a browser: a test that needs a navigator or the page's pollers says so after it, or takes
// pageWindow. Import it after pageGlobals, before any of the page's modules.
const g = globalThis as Record<string, unknown>;
g.window = globalThis;
g.matchMedia = () => ({ matches: false, addEventListener() {} });
g.screen = { width: 1000, height: 800 };
