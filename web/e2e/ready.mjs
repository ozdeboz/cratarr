// The browser suite's readiness (scripts/browser-e2e.sh, before the suite): one account signs in through the page and its proxy,
// as every test's first step does. A failure here stops the run in seconds, with the page's and the server's logs, instead of
// each test waiting out its own sign-in (the owner, 2026-12-11).
import { device, signIn } from './browser.mjs';

const user = process.argv[2];
const { browser, page, errors } = await device();
try {
  await signIn(page, user);
  console.log(`ready: ${user} signed in through the page`);
} catch (e) {
  console.log(`not ready: ${user} could not sign in through the page (${String(e?.message ?? e).split('\n')[0]}); at ${page.url()}`);
  for (const x of errors) console.log(`page error: ${x}`);
  process.exitCode = 1;
} finally {
  await browser.close();
}
