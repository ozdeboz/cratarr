// The complexity ratchet (0.19, decision 0114): the server's functions' cognitive complexity, as Clippy scores it (the
// Dockerfile's complexity-report stage writes its report), read against complexity.txt. The page's and Android's are their
// tools' own since decision 0117 (ESLint's bulk suppressions, `pnpm complexity`'s exit; detekt's baseline, judged here from
// the same stage's report); the server's follow after B1b, and this script retires. A function over the limit that the list
// does not name fails, as does a listed one scoring higher than its line; a listed one scoring lower or no longer over fails
// too, until the list is shrunk to it, so the list only shrinks and never keeps room to grow back into.
//
//   node scripts/gate/complexity.mjs check|start|shrink <reports folder> [list, complexity.txt]
//   node scripts/gate/complexity.mjs move <list> <from> <to> [<from> <to>...]
//
// check: the answer above, every function worse and every one better named, with both totals. start: writes the list from the reports, once, while it names nothing (its starting list is the
// tools', never typed). shrink: writes the list's lines at their scores now, dropping those no longer over; it refuses while
// anything is new or worse. Run from the repository's root: a function is its codebase, its file from the root, its name
// (the tool's own word for it; `name#2` for a file's second of that name, in line order) and its score. move: the list's
// lines following moved functions, at their scores (the owner, 2026-12-16, by question: rows follow the move, as the other
// lists' do): a `from` that is a file takes every line of that file to `to`; `<file>#<name>` takes that function's line
// alone. A move that would make two lines one refuses, writing nothing.

import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

const LIMIT = 15;
const [mode, reports, list = 'complexity.txt'] = process.argv.slice(2);
if (mode === 'move') process.exit(move(process.argv.slice(3)));
if (!['check', 'start', 'shrink'].includes(mode) || !reports) {
  console.error('check|start|shrink <reports folder> [list]');
  process.exit(2);
}

const failures = [];
const read = (name) => readFileSync(join(reports, name), 'utf8');
const status = (name) => (existsSync(join(reports, name)) ? read(name).trim() : 'missing');
const slash = (path) => path.replaceAll('\\', '/');

// The server's: Clippy's JSON lines, cognitive_complexity's alone; the span is the function's name. The status is cargo's:
// anything but 0 is a failed type check, its errors shown.
function server() {
  const found = [];
  for (const line of read('server.json').split('\n')) {
    if (!line.startsWith('{')) continue;
    const { reason, message } = JSON.parse(line);
    if (reason !== 'compiler-message') continue;
    if (message.level === 'error') failures.push(message.rendered.trimEnd());
    if (message.code?.code !== 'clippy::cognitive_complexity') continue;
    const span = message.spans.find((s) => s.is_primary) ?? message.spans[0];
    // A vendored dependency's own code (vendor/*/VENDORED.md) is not the server's to score: Clippy lints path
    // dependencies too.
    if (/(^|\/)vendor\//.test(slash(span.file_name))) continue;
    const text = span.text[0];
    const name = text ? text.text.slice(text.highlight_start - 1, text.highlight_end - 1) : `line ${span.line_start}`;
    const score = Number(/\((\d+)\/\d+\)/.exec(message.message)?.[1]);
    found.push({ codebase: 'server', file: `server/${slash(span.file_name)}`, line: span.line_start, name, score });
  }
  if (status('server-status') !== '0') failures.push(`the server's type check: cargo clippy's status ${status('server-status')}`);
  return found;
}

// Android's (decision 0117): detekt's own rules, its old findings its baseline's (android/detekt-baseline.xml), never this
// list's. Exit 2 is a finding past the baseline: each fails, named. A baseline entry a fresh baseline lacks (the stage's
// --create-baseline beside it) fails too, so the baseline only shrinks, as the page's suppressions do. Anything but 0 or 2
// is detekt's failure.
function android() {
  const BASELINE = 'android/detekt-baseline.xml';
  for (const run of JSON.parse(read('android.sarif')).runs) {
    for (const r of run.results ?? []) {
      const at = r.locations[0].physicalLocation;
      const uri = slash(decodeURIComponent(at.artifactLocation.uri));
      const name = /function (\S+)/.exec(r.message.text)?.[1] ?? `line ${at.region.startLine}`;
      failures.push(`past detekt's baseline (${BASELINE}): ${uri.slice(uri.indexOf('android/'))} ${name}: ${r.message.text}`);
    }
  }
  const s = status('android-status');
  if (!['0', '2'].includes(s)) failures.push(`detekt's status ${s}`);
  const ids = (name) => new Set([...read(name).matchAll(/<ID>([^<]*)<\/ID>/g)].map((m) => m[1]));
  const fresh = ids('android-baseline-fresh.xml');
  for (const id of ids('android-baseline.xml')) {
    if (!fresh.has(id)) failures.push(`no longer found, so out of ${BASELINE}: ${id} (write it again with detekt's --create-baseline)`);
  }
}

// One line a function: a tool scoring a file twice (Clippy's library and its tests) keeps one, the second of a name in a
// file is `name#2`.
function functions(found) {
  const once = new Map();
  for (const f of found) {
    if (!Number.isFinite(f.score)) throw new Error(`no score read for ${f.file}:${f.line} ${f.name}`);
    const at = `${f.codebase}\t${f.file}\t${f.line}\t${f.name}`;
    if ((once.get(at)?.score ?? -1) < f.score) once.set(at, f);
  }
  const seen = new Map();
  const named = new Map();
  for (const f of [...once.values()].sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line)) {
    const base = `${f.codebase}\t${f.file}\t${f.name}`;
    const n = (seen.get(base) ?? 0) + 1;
    seen.set(base, n);
    named.set(n === 1 ? base : `${base}#${n}`, f.score);
  }
  return named;
}

// A generated file (.gitattributes' linguist-generated, the attribute GitHub's own reading of a repository uses) is no one's
// to simplify: its functions are not scored.
function generated(files) {
  if (!files.length) return new Set();
  const out = execFileSync('git', ['check-attr', '-z', 'linguist-generated', '--', ...files], { encoding: 'utf8' }).split('\0');
  const set = new Set();
  for (let i = 0; i + 2 < out.length; i += 3) if (out[i + 2] === 'set' || out[i + 2] === 'true') set.add(out[i]);
  return set;
}
android();
const over = server().filter((f) => f.score > LIMIT);
const made = generated([...new Set(over.map((f) => f.file))]);
const now = functions(over.filter((f) => !made.has(f.file)));
const text = readFileSync(list, 'utf8').replaceAll('\r', '');
const header = text.split('\n').filter((l) => l.startsWith('#'));
const listed = new Map(
  text.split('\n').filter((l) => l.trim() && !l.startsWith('#')).map((l) => {
    const at = l.lastIndexOf('\t');
    return [l.slice(0, at), Number(l.slice(at + 1))];
  }),
);
const write = (entries) =>
  writeFileSync(list, [...header, ...[...entries].sort(([a], [b]) => a.localeCompare(b)).map(([k, s]) => `${k}\t${s}`)].join('\n') + '\n');

const grown = [];
for (const [key, score] of now) {
  if (!listed.has(key)) grown.push(`new over ${LIMIT}: ${key.replaceAll('\t', ' ')} scores ${score}`);
  else if (score > listed.get(key)) grown.push(`worse: ${key.replaceAll('\t', ' ')} scores ${score}, listed at ${listed.get(key)}`);
}
const fallen = [...listed].filter(([key, score]) => (now.get(key) ?? 0) < score);

if (failures.length) {
  console.error(failures.join('\n'));
  process.exit(1);
}
if (mode === 'start') {
  if (listed.size) {
    console.error(`${list} names ${listed.size} functions already: start writes a list only while it is empty`);
    process.exit(1);
  }
  write(now);
  console.log(`${list}: ${now.size} functions over ${LIMIT}, as the tools score them`);
  process.exit(0);
}
if (grown.length) console.error(grown.join('\n'));
if (mode === 'check' && (grown.length || fallen.length)) {
  const total = (of) => [...of.values()].reduce((sum, n) => sum + n, 0);
  for (const [key, score] of fallen) console.error(`better: ${key.replaceAll('\t', ' ')} scores ${now.get(key) ?? `${LIMIT} or less`}, listed at ${score}`);
  console.error(`complexity: ${total(now)} in all now, ${total(listed)} listed`);
}
if (grown.length) process.exit(1);
if (mode === 'shrink') {
  write([...listed].filter(([key]) => now.has(key)).map(([key]) => [key, now.get(key)]));
  console.log(`${list}: ${fallen.length} lines lowered or gone, ${now.size} functions over ${LIMIT}`);
  process.exit(0);
}
if (fallen.length) {
  console.error(`the list only shrinks: \`scripts/gate.sh ratchet shrink\` writes it`);
  process.exit(1);
}
console.log(`complexity: ${now.size} functions over ${LIMIT}, none new, none worse`);

/** move: `<list> <from> <to> [...]`, the list's lines following moved functions, written back; nothing written where the
 * move refuses. Its exit code. A line is `<codebase>\t<file>\t<name>\t<score>`. */
function move([file, ...pairs]) {
  if (!file || !pairs.length || pairs.length % 2) {
    console.error('move <list> <from> <to> [<from> <to>...]');
    return 2;
  }
  const moves = [];
  for (let i = 0; i < pairs.length; i += 2) moves.push([pairs[i].replaceAll('\\', '/'), pairs[i + 1].replaceAll('\\', '/')]);
  const lines = readFileSync(file, 'utf8').replaceAll('\r', '').split('\n');
  const out = [];
  const seen = new Set();
  let changed = 0;
  for (const line of lines) {
    if (!line.trim() || line.startsWith('#')) {
      out.push(line);
      continue;
    }
    const [codebase, path, name, score] = line.split('\t');
    const to = moves.find(([from]) => from === path || from === `${path}#${name}`)?.[1] ?? path;
    const key = [codebase, to, name].join('\t');
    if (seen.has(key)) {
      console.error(`${file}: two lines would be one: ${key.replaceAll('\t', ' ')}: nothing written`);
      return 1;
    }
    seen.add(key);
    if (to !== path) changed += 1;
    out.push([codebase, to, name, score].join('\t'));
  }
  const kept = out.filter((l) => l.trim() && !l.startsWith('#'));
  const header = out.filter((l) => l.startsWith('#'));
  kept.sort((a, b) => a.slice(0, a.lastIndexOf('\t')).localeCompare(b.slice(0, b.lastIndexOf('\t'))));
  writeFileSync(file, [...header, ...kept].join('\n') + '\n');
  console.log(`${file}: ${changed} lines moved`);
  return 0;
}
