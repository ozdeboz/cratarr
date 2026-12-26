// What the browser end-to-end tests share (scripts/browser-e2e.sh starts what they need and names it): the page's
// address (E2E_PAGE), the invented accounts' file (E2E_ACCOUNTS: `name password` a line, never printed), and a
// Chromium: CHROMIUM's where set, else the headless shell playwright-core pins (the gate's runs: always that one, checked
// first by scripts/gate/browser.mjs pinned; playwright-core downloads none).
//
// Gotcha: while the visuals draw (lib/visuals, software rendering here), Playwright's own waits never answer, though the page
// does: a locator's waitFor and click, and waitForFunction even polled on a timer, time out while page.evaluate answers at
// once. A test with the visuals open waits by its own evaluate poll and clicks in the page (e2e/player-over-panel's `seen`).
// They are heavy too: run such a test where the machine can take a minute of full load.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { after, before } from 'node:test';
import { chromium } from 'playwright-core';
import { guarded } from './signinGuard.mjs';

export const PAGE = process.env.E2E_PAGE ?? 'http://127.0.0.1:5400';
const passwords = process.env.E2E_ACCOUNTS
  ? Object.fromEntries(
      readFileSync(process.env.E2E_ACCOUNTS, 'utf8')
        .trim()
        .split('\n')
        .map((l) => l.trim().split(' ')),
    )
  : {};

/** A file's one device: opened before its tests, then `first` (in the one hook: a file's hooks don't wait for each other); after
 *  them `last` (the stand-in brought back up, say), then the page's errors none, and its browser closed. Filled in place, so the
 *  file reads `d.page` throughout. */
export function fileDevice(last = async () => {}, first = async () => {}) {
  const d = {};
  before(async () => {
    Object.assign(d, await device());
    await first(d);
  });
  after(async () => {
    await last(d);
    assert.deepEqual(d.errors, [], 'the page threw nothing');
    await d.browser.close();
  });
  return d;
}

/** One browser and one page in it: one device. Errors the page throws are kept, for the test to say. `args`: the
 *  browser's own (sound without a press, say). */
export async function device(args = []) {
  const browser = await chromium.launch({ args, ...(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}) });
  // Every file a page loads kept in its list, in every context this browser makes (a test's own too): the browser keeps 250, fewer
  // than the page's modules, and `inModule` finds a module's own address there; past the 250 it would import a second copy, its
  // state not the page's (0.18.11's gate).
  const newContext = browser.newContext.bind(browser);
  browser.newContext = async (options) => {
    const context = await newContext(options);
    await context.addInitScript(() => performance.setResourceTimingBufferSize(100_000));
    return context;
  };
  const page = await (await browser.newContext()).newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  return { browser, page, errors };
}

/** `user` signs in through Cratarr's own sign-in page. `at`: the address gone to first: the page finds out it has no session;
 *  the sign-in page itself, as a server sends one there with no page run at all. */
export const signInOnly = (page, user, at = '/') => guarded(process.env.E2E_BROKEN, () => signInOnce(page, user, at));

async function signInOnce(page, user, at) {
  await page.goto(`${PAGE}${at}`);
  await page.waitForURL(/\/signin/, { timeout: 20_000 });
  await page.fill('input[name=username]', user);
  await page.fill('input[name=password]', passwords[user]);
  await Promise.all([page.waitForURL((u) => !u.pathname.startsWith('/signin'), { timeout: 20_000 }), page.press('input[name=password]', 'Enter')]);
}

/** And the page has learnt whose it is (lib/core/account). */
export async function signIn(page, user, at = '/') {
  await signInOnly(page, user, at);
  await page.waitForFunction((u) => localStorage.getItem('cratarr-who') === JSON.stringify(u), user, { timeout: 20_000 });
}

/** Sign out as Settings › Account's does (lib/signOut), wherever it goes on to. */
/** A page in a context of its own on a device, the page's errors kept with the device's, signed in as `user`. `options`: the
 *  context's (its viewport, say). */
export async function signedInPage(d, options, user) {
  const context = await d.browser.newContext(options);
  const page = await context.newPage();
  page.on('pageerror', (e) => d.errors.push(String(e)));
  await signIn(page, user);
  return { context, page };
}

export const askSignOut = (page) => inModule(page, '/src/lib/core/signOut.svelte.ts', (m) => void m.signOut(false));

/** Signs out, to Cratarr's sign-in page. */
export async function signOut(page) {
  await Promise.all([page.waitForURL(/\/signin/, { timeout: 20_000 }), askSignOut(page)]);
}

/** A page module's live copy (as the page loaded it, never a second one) does `fn(module, arg)` in the page. */
export function inModule(page, path, fn, arg) {
  return page.evaluate(
    async ({ path, fn, arg }) => {
      const url = performance.getEntriesByType('resource').map((e) => e.name).find((n) => new URL(n).pathname === path) ?? path;
      const m = await import(url);
      return new Function('m', 'arg', `return (${fn})(m, arg)`)(m, arg);
    },
    { path, fn: fn.toString(), arg },
  );
}

/** This browser's localStorage, every key with its value. */
export const storage = (page) => page.evaluate(() => Object.fromEntries(Object.keys(localStorage).map((k) => [k, localStorage.getItem(k)])));
