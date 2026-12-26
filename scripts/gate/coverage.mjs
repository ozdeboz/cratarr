// The coverage map (plans 0.20, "Coverage as a map, not a gate"): the files no test reaches, read from the three tools'
// reports (the server's by cargo llvm-cov over nextest and the page's by vitest's v8 coverage, both as LCOV; Android's by
// Kover, as its XML). A map, never a gate: no percentage is said, and nothing it finds fails; the weekly set (`gate.sh
// scheduled`) runs it. Only a report missing or unreadable fails, so a map is never drawn from nothing.
//
//   node scripts/gate/coverage.mjs <reports folder>   server.lcov, page.lcov, page-files.txt, android.xml in it
//
// Out: one line a file no test reaches, `<codebase>\t<path>\t<n> lines`, the server's and the page's paths from the
// repository's root, Android's from its source root (Kover's package and file); then the count by codebase. Node's
// coverage names only the files a test loads, so the page's sources (page-files.txt, one path a line) each missing from
// its LCOV are listed too, `page\t<path>\tno test loads it`; its components among them apart, under their own heading
// (the browser suite runs them, unmeasured). A server-skipped.txt (the GB free) in place of server.lcov is said in one
// line, `server: not measured, <n> GB free`.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const [dir] = process.argv.slice(2);
if (!dir) {
  console.error('node scripts/gate/coverage.mjs <reports folder>');
  process.exit(2);
}
const problems = [];

/** A report's text, or a problem said and nothing. */
function read(name) {
  const path = join(dir, name);
  if (!existsSync(path)) {
    problems.push(`${name}: no report`);
    return null;
  }
  return readFileSync(path, 'utf8');
}

/** LCOV's records: each file's path cut to the repository's (from its first `<root>/`; one written from inside the root,
 * as node's are from web/, under it) and its lines' hit counts, a file several runs recorded joined (a line reached in
 * any). */
function lcov(name, root) {
  const text = read(name);
  if (text === null) return [];
  const files = new Map();
  let hits = null;
  for (const line of text.split('\n')) {
    if (line.startsWith('SF:')) {
      const path = line.slice(3).trim().replaceAll('\\', '/');
      const at = path.indexOf(`${root}/`);
      const repo = at >= 0 ? path.slice(at) : path.startsWith('/') ? path : `${root}/${path}`;
      if (!files.has(repo)) files.set(repo, new Map());
      hits = files.get(repo);
    } else if (line.startsWith('DA:') && hits) {
      const [n, h] = line.slice(3).split(',').map(Number);
      hits.set(n, Math.max(hits.get(n) ?? 0, h));
    } else if (line.trim() === 'end_of_record') {
      hits = null;
    }
  }
  if (files.size === 0) problems.push(`${name}: no file recorded in it, not LCOV`);
  return [...files].map(([path, h]) => ({ path, lines: h.size, reached: [...h.values()].filter((x) => x > 0).length }));
}

/** Kover's XML (JaCoCo's form): each source file's LINE counter, under its package. */
function kover(name) {
  const text = read(name);
  if (text === null) return [];
  if (!/<report\b/.test(text)) {
    problems.push(`${name}: no <report>, not Kover's XML`);
    return [];
  }
  const files = [];
  for (const pkg of text.matchAll(/<package name="([^"]*)">([\s\S]*?)<\/package>/g)) {
    for (const f of pkg[2].matchAll(/<sourcefile name="([^"]*)">([\s\S]*?)<\/sourcefile>/g)) {
      const c = /<counter type="LINE" missed="(\d+)" covered="(\d+)"\/>/.exec(f[2]);
      if (!c) continue;
      const [missed, covered] = [Number(c[1]), Number(c[2])];
      files.push({ path: pkg[1] ? `${pkg[1]}/${f[1]}` : f[1], lines: missed + covered, reached: covered });
    }
  }
  return files;
}

// What the codebases' own tools leave out, and so the map, in one list: the page's generated types (knip.jsonc's ignore)
// and declarations (.d.ts, no code to run); Android's generated bridge to the rules (android/detekt.yml's exclude).
const LEFT_OUT = [
  (p) => p.startsWith('web/src/lib/generated/'),
  (p) => p.endsWith('.d.ts'),
  (p) => p.endsWith('/cratarr_rules_ffi.kt'),
];
const kept = (f) => !LEFT_OUT.some((out) => out(f.path));
// The server not measured (the coverage stage's room for an instrumented build too little): its line, never a failure.
const skipped = existsSync(join(dir, 'server-skipped.txt')) ? read('server-skipped.txt').trim() : null;
const server = skipped === null ? lcov('server.lcov', 'server') : [];
const page = lcov('page.lcov', 'web').filter(kept);
const pageFiles = (read('page-files.txt') ?? '')
  .split('\n')
  .map((l) => l.trim())
  .filter((path) => path && kept({ path }));
const loaded = new Set(page.map((f) => f.path));
const codebases = [
  ['server', server],
  ['page', [...page, ...pageFiles.filter((p) => !loaded.has(p)).map((path) => ({ path, lines: null, reached: 0 }))]],
  ['android', kover('android.xml').filter(kept)],
];
if (problems.length) {
  for (const p of problems) console.error(`coverage: ${p}`);
  process.exit(1);
}
const counts = [];
let total = 0;
// The page's components no node test loads, apart: the browser suite runs them, and its coverage is not measured.
let components = [];
if (skipped !== null) console.log(`server: not measured, ${skipped} GB free`);
for (const [codebase, files] of codebases) {
  let unreached = files.filter((f) => f.lines !== 0 && f.reached === 0).sort((a, b) => a.path.localeCompare(b.path));
  if (codebase === 'page') {
    components = unreached.filter((f) => f.path.endsWith('.svelte') && f.lines === null);
    unreached = unreached.filter((f) => !components.includes(f));
  }
  for (const f of unreached) {
    console.log(`${codebase}\t${f.path}\t${f.lines === null ? 'no test loads it' : `${f.lines} lines`}`);
  }
  counts.push(codebase === 'server' && skipped !== null ? 'server not measured' : `${codebase} ${unreached.length}`);
  total += unreached.length;
}
if (components.length) {
  console.log(`components no node test loads (the browser suite runs them, unmeasured): ${components.length}`);
  for (const f of components) console.log(`page\t${f.path}`);
}
const apart = components.length ? `; ${components.length} components apart` : '';
console.log(`coverage: ${total} files no test reaches (${counts.join(', ')})${apart}`);
