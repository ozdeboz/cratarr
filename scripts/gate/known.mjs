// Known failures (0.20's flakes tracked, the browser half; the owner, 2026-12-11, by question): a failed step's log read
// against scripts/gate/known-failures.json, each match named in the step's failure lines and the tree's note, so a failure
// met before is never met as new.
//
//   node scripts/gate/known.mjs <step> <log> [list, scripts/gate/known-failures.json]
//                                   each entry matched: `  known <id> <cause>: <what to do>`; always exit 0

import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** The causes a failure is put down to (GitLab's quarantine types). */
export const CAUSES = ['test', 'product', 'environment'];

/** The list's entries, each checked: an id, the steps it reads, its signs as regular expressions, a cause and what to do. An
 *  entry out of shape throws, naming it. */
export function entriesOf(list) {
  const seen = new Set();
  return (list.known ?? []).map((e) => {
    if (seen.has(e.id)) throw new Error(`${e.id}: twice`);
    seen.add(e.id);
    if (!e.signs?.length) throw new Error(`${e.id}: no sign`);
    if (!CAUSES.includes(e.cause)) throw new Error(`${e.id}: cause ${e.cause}, not one of ${CAUSES.join(', ')}`);
    const signs = e.signs.map((s) => {
      try {
        return new RegExp(s, 'm');
      } catch {
        throw new Error(`${e.id}: a sign is no regular expression: ${s}`);
      }
    });
    return { ...e, signs };
  });
}

/** The entries `log` of `step` matches: every sign found (Windows' line ends read as one). */
export function matching(entries, step, log) {
  const text = log.replaceAll('\r\n', '\n');
  return entries.filter((e) => e.steps.includes(step) && e.signs.every((s) => s.test(text)));
}

/** A match's line in the summary, indented as the step's other lines. */
export const lineOf = (e) => `  known ${e.id} ${e.cause}: ${e.do}`;

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [step, log, list = new URL('./known-failures.json', import.meta.url)] = process.argv.slice(2);
  try {
    const entries = entriesOf(JSON.parse(readFileSync(list, 'utf8')));
    for (const e of matching(entries, step, readFileSync(log, 'utf8'))) console.log(lineOf(e));
  } catch (e) {
    // The list unread names no match: the step's own failure stands as it is.
    console.error(`known failures not read: ${e.message}`);
  }
}
