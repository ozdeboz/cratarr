// The flaky tests a server run met, by name (0.20's flakes tracked; decision 0114: a retry is reported as flaky, never
// hidden). nextest's ci profile retries a failed test and fails it when a retry passes (server/.config/nextest.toml); its
// JUnit report keeps one testcase a test, a try that failed before a pass as a <flakyFailure> or <flakyError> in it, and a
// test that failed every try with <rerunFailure> or <rerunError> alone: that one is failing, not flaky.
//
//   node scripts/gate/flaky.mjs <folder>   each junit-*.xml in it: `flaky: <n>`, then `  flaky <suite> <test>` a test

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** XML's five escaped characters read back, `&amp;` last so an escape is never read twice. */
function unescaped(text) {
  return text.replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&quot;', '"').replaceAll('&apos;', "'").replaceAll('&amp;', '&');
}

/** One attribute's value in a tag's attributes, read back; none where the tag has none. */
export function attribute(attrs, name) {
  const m = attrs.match(new RegExp(`(?:^|\\s)${name}="([^"]*)"`));
  return m ? unescaped(m[1]) : undefined;
}

/** The flaky tests in a JUnit report, each `<suite> <test>`, in the report's order: a testcase holding a failed try
 * before a pass (<flakyFailure> or <flakyError>), named once however many tries failed. */
export function flakyOf(xml) {
  const found = [];
  for (const m of xml.matchAll(/<testcase\b([^>]*?)(?:\/>|>([\s\S]*?)<\/testcase>)/g)) {
    if (!/<flaky(?:Failure|Error)\b/.test(m[2] ?? '')) continue;
    found.push(`${attribute(m[1], 'classname') ?? ''} ${attribute(m[1], 'name') ?? ''}`);
  }
  return found;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const folder = process.argv[2] ?? '.';
  const reports = readdirSync(folder).filter((f) => /^junit-.+\.xml$/.test(f)).sort();
  const found = reports.flatMap((f) => flakyOf(readFileSync(join(folder, f), 'utf8')));
  console.log(`flaky: ${found.length}`);
  for (const test of found) console.log(`  flaky ${test}`);
}
