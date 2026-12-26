// A test's read that turns a missing file into an empty text: every assertion over it that a text lacks something passes
// on nothing, so a file moved or gone leaves the test green and empty (APP-5's moves). A read throws instead.
//
//   node scripts/gate/reads.mjs check <folder>...

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const EMPTY = /^return\s*(?:''|""|``)\s*;?$/;
const CAUGHT = /\breadFile\w*\([^;\n]*\)\s*\.catch\(\s*(?:\(\s*\w*\s*\)|\w+)\s*=>\s*(?:''|""|``)\s*\)/g;

/** The text between the brace at `open` and its match, and the index after it. */
function block(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) return { body: text.slice(open + 1, i), end: i + 1 };
  }
  return { body: text.slice(open + 1), end: text.length };
}

const lineAt = (text, at) => text.slice(0, at).split('\n').length;

/** The lines (1-based) of the reads in a file's text whose failure is swallowed into an empty text: a `try` reading a
 * file whose `catch` returns '', or a read's promise caught into ''. */
export function swallowed(text) {
  const lines = new Set();
  for (const m of text.matchAll(/\btry\s*\{/g)) {
    const tried = block(text, m.index + m[0].length - 1);
    const caught = /^\s*catch\s*(?:\([^)]*\))?\s*\{/.exec(text.slice(tried.end));
    if (!caught || !/\breadFile\w*\(/.test(tried.body)) continue;
    const handler = block(text, tried.end + caught[0].length - 1);
    if (EMPTY.test(handler.body.trim())) lines.add(lineAt(text, m.index));
  }
  for (const m of text.matchAll(CAUGHT)) lines.add(lineAt(text, m.index));
  return [...lines].sort((a, b) => a - b);
}

function filesUnder(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? (e.name === 'node_modules' ? [] : filesUnder(join(dir, e.name))) : [join(dir, e.name)],
  );
}

function main() {
  const [mode, ...dirs] = process.argv.slice(2);
  if (mode !== 'check' || !dirs.length) {
    console.error('check <folder>...');
    return 2;
  }
  const found = dirs.flatMap(filesUnder).filter((f) => /\.(ts|mjs|js)$/.test(f))
    .flatMap((f) => swallowed(readFileSync(f, 'utf8')).map((n) => `${f.replaceAll('\\', '/')}:${n}`));
  for (const f of found) console.error(`${f}: a read whose failure is an empty text; an assertion over it passes on nothing, let it throw`);
  if (found.length) return 1;
  console.log(`reads: no read swallowed into an empty text in ${dirs.join(', ')}`);
  return 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
