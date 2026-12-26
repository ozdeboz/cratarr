// APP-5's mover: one owner's files into its folder, a landing at a time (the owner's ruling: moves by script, then the hub
// splits). The files the owner map gives the owner move under src/lib/<owner>/; every import into or out of them is
// rewritten, and every path written out (tests, e2e, scripts, server tests, the gate's lists); the owner's map lines go.
// What it cannot rewrite safely (a glob, a path built at run time) it names for a hand check. Each map line says why (its
// third field: what the file means to its owner, never who reads it; the page meaning check, meaning.mjs): the mover
// refuses a move with none, or one by its readers, and writes each move's why into the placements' record
// (page-placements.txt), the moved files' lines following them.
//
//   node scripts/gate/moves.mjs <owner> [repository] [--dry]
//
// Moves with git mv and writes the files; --dry only counts. The import check (imports.mjs) then judges the tree: the moves
// leave its list as it is.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { pathToFileURL } from 'node:url';
import { SPEC, mapOf, resolve, specifiers } from './imports.mjs';
import { moved } from './lists.mjs';
import { recordAfter, refusals, whysOf } from './meaning.mjs';

const LIB = 'src/lib/';
/** `new URL('./…', import.meta.url)`: a worker's or a worklet's file, named beside the file that starts it. */
const URL_OF = /new URL\(\s*(['"])(\.{1,2}\/[^'"\n]+)\1\s*,\s*import\.meta\.url/dg;
const GLOB = /import\.meta\.glob\(\s*(\[[^\]]*\]|(['"])[^'"\n]*\2)/g;
/** The extensions an import may leave off (resolve()'s candidates). */
const LEFT_OFF = /\.(ts|js|svelte)$/;
/** A relative import written escaped, as in a regex over a file's source: `\.\/Name\.svelte`, `\.\.\/api`. */
const ESCAPED = /(?:\\\.){1,2}\\\/(?:[\w$-]|\\[./])+/g;
/** A test's own helper reading the lib's files: `const src = (f: string) => readFileSync(new URL(`../src/lib/${f}`, …))`,
 * or one putting `lib/` before a name over a base at src/: `const lib = (f: string) => read(`lib/${f}`)`. */
/** A test's own base at the lib, a URL or a path: `const LIB = new URL('../src/lib/', import.meta.url)`. */
const BASE = /\bconst\s+(\w+)\s*=[^;\n]*?(['"`])(?:\.\.\/)+src\/lib\/?\2/g;
/** An array literal of strings alone (one line or several), and a string in it. */
const STRINGS = /\[\s*(?:(['"`])[^'"`\n]*\1\s*,\s*)*(['"`])[^'"`\n]*\2\s*,?\s*\]/g;
const STRING = /(['"`])([^'"`\n]*)\1/g;
const HELPER = /\b(\w+)\s*=\s*\(\s*(\w+)\s*(?::\s*string\s*)?\)\s*=>[^\n]*?`(?:(?:\.\.\/)+src\/)?lib\/\$\{\2\}`/g;

/** Where the owner's files go, paths under web/: `files` old to new, `folders` (a map line's folder, whole) old to new.
 * Refuses a move onto a file that is there, or two onto one path. */
export function movesFor(map, owner, files) {
  const into = `${LIB}${owner}/`;
  const moved = new Map();
  const folders = new Map();
  for (const [key, to] of map) {
    if (to !== owner) continue;
    if (key.endsWith('/')) {
      const folder = into + posix.basename(key);
      folders.set(key.slice(0, -1), folder);
      for (const f of files) if (f.startsWith(key)) moved.set(f, `${folder}/${f.slice(key.length)}`);
    } else if (files.includes(key)) {
      moved.set(key, into + posix.basename(key));
    }
  }
  const there = new Set(files);
  const onto = new Set();
  for (const to of moved.values()) {
    if ((there.has(to) && !moved.has(to)) || onto.has(to)) throw new Error(`a move onto ${to}, which is taken`);
    onto.add(to);
  }
  return { files: moved, folders };
}

/** A file's text with its relative imports (and `new URL('./…', import.meta.url)`) rewritten for the moves; `from` is the
 * file's path before them, `has` which files are there before them. Notes name what is left for a hand check. */
export function rewriteImports(text, from, moves, has) {
  const now = moves.get(from) ?? from;
  const respec = (spec) => {
    const [path, ...query] = spec.split('?');
    const target = resolve(from, spec, has);
    const goes = moves.get(target) ?? target;
    if (now === from && goes === target) return spec;
    const base = posix.normalize(posix.join(posix.dirname(from), path));
    const left = target.startsWith(base) ? target.slice(base.length) : '';
    const stem = goes.slice(0, goes.length - left.length);
    // A target named as a folder beside it (search.ts and the owner folder search/): from inside that folder the relative
    // path collapses to the folder itself; it goes up to the name, and the clash is named.
    const named = posix.relative(posix.dirname(now), stem) || `../${posix.basename(stem)}`;
    const written = (named.startsWith('.') ? named : `./${named}`) + (query.length ? `?${query.join('?')}` : '');
    if (left && [...moves.values()].some((p) => p.startsWith(`${stem}/`))) {
      clashes.add(`${from}: '${written}' names ${goes} beside the folder ${stem}/; check it reaches the file`);
    }
    return written;
  };
  const clashes = new Set();
  const edits = [];
  for (const m of text.matchAll(new RegExp(SPEC.source, 'dg'))) if (m[2].startsWith('.')) edits.push([m.indices[2], m[2]]);
  for (const m of text.matchAll(URL_OF)) edits.push([m.indices[2], m[2]]);
  let out = text;
  for (const [[start, end], spec] of edits.sort((a, b) => b[0][0] - a[0][0])) {
    out = out.slice(0, start) + respec(spec) + out.slice(end);
  }
  const notes = [...clashes];
  for (const m of text.matchAll(GLOB)) {
    const patterns = [...m[1].matchAll(/(['"])([^'"\n]*)\1/g)].map((p) => p[2]);
    const reach = patterns.some((p) => {
      const rx = globRegex(posix.normalize(posix.join(posix.dirname(from), p)));
      return [...moves.keys()].some((f) => rx.test(f));
    });
    if (now !== from || reach) notes.push(`${from}: import.meta.glob(${m[1]}) reaches moved files; check it by hand`);
  }
  return { text: out, notes };
}

/** A text with the lib's paths written out (`src/lib/…`, with its extension or without, or a moved folder, or a name
 * given as written to a test's own helper over the lib) rewritten for the moves; `name` is the file's, for its notes. */
/** The gate's lists naming files, by their path in the repository: their lines follow a move as lists.mjs's moved() writes
 * them (a clone's pair sorted again, the lines in order; two lines a move would make one refused, nothing written). */
const LISTS = new Map([
  ['clones.txt', 'clones'],
  ['knip.txt', 'knip'],
  ['page-meaning.txt', 'placements'],
]);

export function rewritePaths(text, moves, name) {
  const list = LISTS.get(name);
  if (list) return { text: moved(text, list, [...moves.files].map(([old, now]) => [`web/${old}`, `web/${now}`])).text, notes: [] };
  const helpers = [...text.matchAll(HELPER)].map((m) => m[1]);
  const notes = text.split('src/lib/${').length - 1 > helpers.length ? [`${name}: \`src/lib/\${\` builds a path at run time; check it by hand`] : [];
  const inLib = new Map([...moves.files].map(([old, now]) => [old.slice(LIB.length), now.slice(LIB.length)]));
  // Beside a helper or a base at the lib, a lib file's name written as a literal is one it reads (passed as written, or from a list it loops
  // over): rewritten. A call with a name made at run time is a hand check only where the text names a moving file.
  const moving = [...moves.files.keys()].map(bare);
  const names = (t) => moving.some((n) => new RegExp(`(?<![\\w$])${escape(n)}(?![\\w$])`).test(t));
  const bases = [...text.matchAll(BASE)].map((m) => m[1]);
  const top = [...moves.files.keys()].some((f) => !f.slice(LIB.length).includes('/'));
  for (const b of bases) {
    // A recursive listing keeps a moved file; only the top folder's loses it.
    if (top && new RegExp(`readdirSync\\(\\s*${b}\\b(?![^)]*recursive:\\s*true)`).test(text)) {
      notes.push(`${name}: readdirSync(${b}) lists the lib's top folder, which a moved file leaves; check it by hand`);
    }
  }
  const to = new Map();
  const ends = new Map();
  for (const [old, now] of moves.files) {
    to.set(old, now);
    ends.set(old, '(?![\\w.$/-])');
    if (LEFT_OFF.test(old)) {
      to.set(old.replace(LEFT_OFF, ''), now.replace(LEFT_OFF, ''));
      ends.set(old.replace(LEFT_OFF, ''), '(?![\\w.$/-])');
    }
  }
  for (const [old, now] of moves.folders) {
    to.set(old, now);
    ends.set(old, '(?![\\w.$-])');
  }
  // The same paths written from the lib's parent (`lib/…`, a guard naming a file), never inside a longer path.
  for (const [old, now] of [...to]) {
    to.set(old.slice('src/'.length), now.slice('src/'.length));
    ends.set(old.slice('src/'.length), ends.get(old));
  }
  // A path from the lib's parent stands alone, or opens a string as `/lib/…` (a hook keyed on a URL's end).
  const before = (k) => (k.startsWith('src/') ? '(?<![\\w-])' : '(?:(?<=[\'"`]\\/)|(?<![\\w/.-]))');
  const keys = [...to.keys()].sort((a, b) => b.length - a.length);
  const any = to.size ? new RegExp(keys.map((k) => before(k) + escape(k) + ends.get(k)).join('|'), 'g') : null;
  const literals = (t) =>
    helpers.length || bases.length
      ? t.replace(/(['"])([\w./$-]+\.(?:ts|js|svelte))\1/g, (lit, q, file) => (inLib.has(file) ? `${q}${inLib.get(file)}${q}` : lit))
      : t;
  const paths = (t) => (any ? t.replace(any, (k) => to.get(k)) : t);
  // A list of paths that was sorted (a test's deep-equal of a sorted list) is sorted again when a rewrite breaks its
  // order, in its own slots and layout; one that was not, or a tuple of other strings, keeps its order.
  text = text.replace(STRINGS, (list) => {
    const was = [...list.matchAll(STRING)];
    const now = was.map((m) => paths(literals(m[0])));
    const inner = (lit) => lit.slice(1, -1);
    const pathLike = (x) => x.includes('/') || /\.(?:ts|js|mjs|svelte)$/.test(x);
    if (!was.every((m) => pathLike(m[2])) || !ordered(was.map((m) => m[2])) || ordered(now.map(inner))) return list;
    const sorted = [...now].sort((x, y) => (inner(x) < inner(y) ? -1 : inner(x) > inner(y) ? 1 : 0));
    let i = 0;
    return list.replace(STRING, () => sorted[i++]);
  });
  text = literals(text);
  for (const h of helpers) {
    text = text.replace(new RegExp(`\\b${h}\\(\\s*(['"])([^'"\\n]+)\\1`, 'g'), (call, q, file) =>
      inLib.has(file) ? call.replace(`${q}${file}${q}`, `${q}${inLib.get(file)}${q}`) : call,
    );
    if (!names(text)) continue;
    for (const m of text.matchAll(new RegExp(`\\b${h}\\(\\s*([^'"\\s)][^)]*)\\)`, 'g'))) {
      notes.push(`${name}: ${h}(${m[1]}) names a lib file at run time; check it by hand`);
    }
  }
  return { text: paths(text), notes };
}

/** Imports written escaped in a text (a test's regex over a file's source: `\\.\\/Name\\.svelte`) that this move touches: one
 * naming a moving file, or one naming a file `importers` maps to its moving importers where the text names one of those (the
 * file the regex reads). Others' escaped imports were checked on their own owner's move. */
export function escapedNotes(text, moving, file, importers = new Map()) {
  const notes = [];
  const names = (n) => new RegExp(`(?<![\\w$])${escape(n)}\\.(?:svelte|ts|js)\\b`).test(text);
  for (const m of text.matchAll(ESCAPED)) {
    const spec = m[0].replaceAll('\\', '');
    const name = bare(spec);
    const touched = moving.has(name) || [...(importers.get(name) ?? [])].some(names);
    if (touched && !notes.includes(spec)) notes.push(spec);
  }
  return notes.map((spec) => `${file}: an escaped import of ${spec}, a moving file or one it imports; check it by hand`);
}

/** A regex matching what a glob matches: `**` any folders, `*` within a name, `{a,b}` either. */
function globRegex(glob) {
  const body = glob
    .split(/(\*\*\/?|\*|\{[^}]*\})/)
    .map((part) => {
      if (part.startsWith('**')) return part === '**' ? '.*' : '(?:.*/)?';
      if (part === '*') return '[^/]*';
      if (part.startsWith('{')) return `(?:${part.slice(1, -1).split(',').map(escape).join('|')})`;
      return escape(part);
    })
    .join('');
  return new RegExp(`^${body}$`);
}

function escape(s) {
  return s.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
}

/** Whether a list of strings is in JavaScript's default sort order. */
function ordered(xs) {
  return xs.every((x, i) => i === 0 || xs[i - 1] <= x);
}

/** A path's file name with no folder and no extension an import may leave off (`albums.svelte.ts` → `albums`). */
function bare(path) {
  let name = posix.basename(path);
  while (LEFT_OFF.test(name)) name = name.replace(LEFT_OFF, '');
  return name;
}

/** The owner map's text without the owner's lines. */
export function mapWithout(text, owner) {
  return text
    .split('\n')
    .filter((line) => line.startsWith('#') || line.split('\t')[1]?.trim() !== owner)
    .join('\n');
}

const SOURCES = /\.(ts|js|mjs|svelte)$/;
/** History keeps the paths it was written with: the decisions, the versions' records, the changes and the changelog; the
 * owner map is written by mapWithout, the placements' record by recordAfter. */
const HISTORY = /^(docs\/(decisions|versions|changes)\/|docs\/CHANGELOG\.md$|page-owners\.txt$|page-placements\.txt$)/;
/** The gate's own scripts and tests: their lib paths are hand vectors, not the lib's files. */
const VECTORS = /^scripts\/gate\//;

function main() {
  const args = process.argv.slice(2);
  const dry = args.includes('--dry');
  const [owner, repo = '.'] = args.filter((a) => a !== '--dry');
  if (!owner) {
    console.error('<owner> [repository] [--dry]');
    return 2;
  }
  const tracked = execFileSync('git', ['-C', repo, 'ls-files', '-z'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\0').filter(Boolean);
  const files = tracked.filter((f) => f.startsWith('web/src/')).map((f) => f.slice('web/'.length));
  const has = new Set(files);
  const mapFile = join(repo, 'page-owners.txt');
  const mapText = readFileSync(mapFile, 'utf8');
  const moves = movesFor(mapOf(mapText), owner, files);
  if (!moves.files.size) {
    console.error(`moves: the owner map gives ${owner} no file`);
    return 1;
  }
  const whys = whysOf(mapText);
  const refused = refusals(moves.files, whys);
  if (refused.length) {
    console.error(refused.map((r) => `moves: ${r}`).join('\n'));
    return 1;
  }
  const notes = [];
  const written = new Map();
  // The files whose specifiers the move changes: the moving files, and the files they import, each with its moving importers.
  const moving = new Set([...moves.files.keys()].map(bare));
  const importers = new Map();
  for (const f of moves.files.keys()) {
    if (!SOURCES.test(f)) continue;
    for (const spec of specifiers(readFileSync(join(repo, 'web', f), 'utf8'))) {
      const target = resolve(f, spec, (p) => has.has(p));
      if (target) importers.set(bare(target), (importers.get(bare(target)) ?? new Set()).add(bare(f)));
    }
  }
  for (const path of tracked.filter((f) => !HISTORY.test(f) && !VECTORS.test(f))) {
    const text = readFileSync(join(repo, path), 'utf8');
    if (text.includes('\0')) continue;
    if (!path.startsWith('web/src/')) notes.push(...escapedNotes(text, moving, path, importers));
    let now = text;
    if (path.startsWith('web/src/') && SOURCES.test(path)) {
      const r = rewriteImports(now, path.slice('web/'.length), moves.files, (p) => has.has(p));
      now = r.text;
      notes.push(...r.notes);
    }
    const r = rewritePaths(now, moves, path);
    notes.push(...r.notes);
    if (r.text !== text) written.set(path, r.text);
  }
  console.log(`moves: ${moves.files.size} files to ${owner}, ${written.size} files rewritten${dry ? ' (dry)' : ''}`);
  for (const n of notes) console.log(`  hand check: ${n}`);
  if (dry) return 0;
  for (const [old, now] of moves.files) {
    mkdirSync(join(repo, 'web', posix.dirname(now)), { recursive: true });
    execFileSync('git', ['-C', repo, 'mv', `web/${old}`, `web/${now}`]);
  }
  for (const [path, text] of written) {
    const at = path.startsWith('web/') ? `web/${moves.files.get(path.slice('web/'.length)) ?? path.slice('web/'.length)}` : path;
    writeFileSync(join(repo, at), text);
  }
  writeFileSync(mapFile, mapWithout(mapText, owner));
  const recordFile = join(repo, 'page-placements.txt');
  writeFileSync(recordFile, recordAfter(existsSync(recordFile) ? readFileSync(recordFile, 'utf8') : '', moves.files, whys));
  return 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
