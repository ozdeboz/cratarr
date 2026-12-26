// The browser suite's sign-in, failed once, fails every later one at once (the owner, 2026-12-11: "there is also not a fast
// failure, which we should most definitely have"). 47 tests each waited out their own 20 s on one cause the first had shown. The
// first failure is written to a file the run names (E2E_BROKEN, scripts/browser-e2e.sh), as each test file is its own process.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

/** `fn` run, unless a sign-in in this run failed before: then at once, naming that failure. A failure of `fn` is kept in `marker`
 *  for the next. No `marker`: `fn` alone. */
export async function guarded(marker, fn) {
  if (marker && existsSync(marker)) throw new Error(`sign-in failed earlier in this run, so not tried: ${readFileSync(marker, 'utf8')}`);
  try {
    return await fn();
  } catch (e) {
    if (marker) writeFileSync(marker, String(e?.message ?? e).split('\n')[0]);
    throw e;
  }
}
