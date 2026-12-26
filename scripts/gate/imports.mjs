// The page's code by owner, every import pointing down (APP-5, docs/reference/spec/apps.md). The lib stands in one folder
// per owner over `ui/` and `core/` (with the generated types and the rules' WebAssembly); the owners in tiers, read from
// APP-5's own sentence (one home, as crate_edges.rs reads OWN-1's). An owner imports core, ui and lower owners, those
// only the files their door.txt lists (no barrel); ui imports core alone; core nothing else. Until a file moves, the
// owner map names its owner and it is judged as moved. The breaks are counted by kind and owner pair, for a list that only shrinks (lists.mjs's).
//
//   node scripts/gate/imports.mjs check|start|shrink [repository]
//
// Reads web/src's files, the owner map (page-owners.txt) and APP-5's tiers (docs/reference/spec/apps.md); judges the list
// (page-imports.txt) as lists.mjs does. The map's own findings fail whatever the list says.

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, posix } from 'node:path';
import { pathToFileURL } from 'node:url';
import { ratchet, ratchetArgs } from './lists.mjs';

const LIB = 'src/lib/';
/** The lib's folders that stand in core: its own, the server's generated types, the rules' WebAssembly. */
const CORE = ['core', 'generated', 'wasm'];
/** A module specifier in a file's text, the second group: what specifiers() reads, and the mover rewrites. */
export const SPEC =
  /(?:\bimport\s+(?:type\s+)?[\w*{}\s,$]+?\s+from\s+|\bexport\s+(?:type\s+)?(?:\*(?:\s+as\s+\w+)?|\{[^}]*\})\s+from\s+|\bimport\s*\(\s*|\bimport\s+)(['"])([^'"\n]+)\1/g;

/** The module specifiers a file's text imports: static imports and re-exports, side-effect imports, dynamic imports. */
export function specifiers(text) {
  return [...text.matchAll(SPEC)].map((m) => m[2]);
}

/** A relative specifier from `from` (a path under web/) to the file it names, `has` telling which files exist; null for a
 * package. A name no file answers stays as written, so it is judged where it points. */
export function resolve(from, spec, has) {
  if (!spec.startsWith('.')) return null;
  const base = posix.normalize(posix.join(posix.dirname(from), spec.split('?')[0]));
  return [base, `${base}.ts`, `${base}.js`, `${base}.svelte`, `${base}/index.ts`].find(has) ?? base;
}

/** APP-5's tiers from the spec's text, lowest first, each a list of owners: its sentence "The owners' tiers, from the
 * bottom: a; b and c; …." Read strictly, as OWN-1's is: no sentence, an empty tier or name, no full stop, a name twice or
 * not a folder's lowercase name throws, so a mistyped order fails rather than judging by a shorter one. */
export function tiersOf(spec) {
  const flat = spec.replace(/\s+/g, ' ');
  const lead = "The owners' tiers, from the bottom: ";
  const start = flat.indexOf(lead);
  if (start < 0) throw new Error(`APP-5 names no tiers ("${lead}…")`);
  const end = flat.indexOf('.', start + lead.length);
  if (end < 0) throw new Error("APP-5's tiers sentence has no full stop");
  const tiers = flat
    .slice(start + lead.length, end)
    .split(';')
    .map((tier) => tier.split(/,|\band\b/).map((n) => n.trim()));
  const seen = new Set();
  for (const name of tiers.flat()) {
    if (!/^[a-z]+$/.test(name)) throw new Error(`APP-5's tiers name "${name}", not an owner's folder`);
    if (seen.has(name)) throw new Error(`APP-5's tiers name ${name} twice`);
    seen.add(name);
  }
  return tiers;
}

/** Where a path under web/ stands: 'top' outside the lib, 'core' or 'ui', an owner, or null where the owner map names no
 * owner. The map's keys are a file's path, or a folder's with its slash; a file it names is placed by it, even inside an
 * owner's folder (a shared part on its way to ui). */
export function placeOf(path, map, owners) {
  if (!path.startsWith(LIB)) return 'top';
  if (map.has(path)) return map.get(path);
  const rest = path.slice(LIB.length);
  if (rest.includes('/')) {
    const first = rest.split('/')[0];
    if (CORE.includes(first)) return 'core';
    if (first === 'ui' || owners.includes(first)) return first;
    return map.get(`${LIB}${first}/`) ?? map.get(path) ?? null;
  }
  return map.get(path) ?? null;
}

/** The owner map's text (`<path under web/src/lib>\t<owner>`, a folder's path with its slash; `#` lines are notes) as paths
 * under web/ to owners. */
export function mapOf(text) {
  const map = new Map();
  for (const line of text.split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const [path, owner] = line.split('\t').map((f) => f.trim());
    map.set(`${LIB}${path}`, owner);
  }
  return map;
}

/** What is wrong with the map, the lib's files given (paths under web/): a lib file with no place, a line naming no file or
 * folder, an owner that is neither core, ui nor one of the tiers'. */
export function mapFindings(files, map, owners) {
  const found = [];
  for (const f of files) if (f.startsWith(LIB) && placeOf(f, map, owners) === null) found.push(`no place: ${f} (the owner map names no owner)`);
  for (const [path, owner] of map) {
    if (path.endsWith('/') ? !files.some((f) => f.startsWith(path)) : !files.includes(path)) {
      found.push(`map: ${path} names no ${path.endsWith('/') ? 'folder' : 'file'}`);
    }
    if (owner !== 'core' && owner !== 'ui' && !owners.includes(owner)) found.push(`map: ${path} goes to ${owner}, which has no tier`);
  }
  return found.sort();
}

/** An owner's door from its door.txt (APP-5): the paths (under web/) of the files it lists, one a line from the owner's
 * folder; `#` lines are notes. */
export function doorOf(owner, text) {
  return new Set(
    text
      .split('\n')
      .map((l) => l.trim())
      .filter((l) => l && !l.startsWith('#'))
      .map((l) => `${LIB}${owner}/${l}`),
  );
}

/** The imports that break APP-5, counted by key (`up|across|inside <from> -> <to>`). Core stands lowest, ui above it, the
 * owners above both in their tiers, the shell and the views on top; `door(owner)` the files an owner's door lists, which
 * a higher owner may import (any other is inside it). A path with no place is not judged here: the map's own findings
 * name it. */
export function breaks(imports, place, tiers, door) {
  const tier = new Map([['core', 0], ['ui', 1], ['top', Infinity]]);
  tiers.forEach((owners, i) => owners.forEach((o) => tier.set(o, i + 2)));
  const at = (p) => tier.get(p) ?? Infinity;
  const counts = new Map();
  const add = (key) => counts.set(key, (counts.get(key) ?? 0) + 1);
  for (const [from, to] of imports) {
    const a = place(from);
    const b = place(to);
    if (a === null || b === null || a === b || a === 'top') continue;
    if (at(b) > at(a)) add(`up ${a} -> ${b}`);
    else if (at(b) === at(a)) add(`across ${a} -> ${b}`);
    else if (b !== 'core' && b !== 'ui' && !door(b).has(to)) add(`inside ${a} -> ${b}`);
  }
  return counts;
}

const SOURCES = /\.(ts|js|mjs|svelte)$/;
const HEADER = [
  "# The page's imports that break APP-5 (docs/reference/spec/apps.md), per kind and owner pair: up or across the tiers, or",
  "# inside another owner, a file its door.txt does not list. Written by the check, never by hand: `node scripts/gate/imports.mjs",
  '# start|shrink`. The list only shrinks: the hub splits and interfaces take each line to nothing.',
  '# kind from -> to\tcount',
];

/** The files under `dir` (a path under `root`), as posix paths from `root`, node_modules passed over. */
export function filesUnder(root, dir) {
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap((e) => {
    const path = `${dir}/${e.name}`;
    if (e.isDirectory()) return e.name === 'node_modules' ? [] : filesUnder(root, path);
    return [path];
  });
}

function main() {
  const args = ratchetArgs(process.argv.slice(2));
  if (!args) return 2;
  const { mode, repo } = args;
  const web = join(repo, 'web');
  const files = filesUnder(web, 'src');
  const has = new Set(files);
  let tiers;
  try {
    tiers = tiersOf(readFileSync(join(repo, 'docs/reference/spec/apps.md'), 'utf8'));
  } catch (e) {
    console.error(`imports: ${e.message}`);
    return 1;
  }
  const owners = tiers.flat();
  const mapFile = join(repo, 'page-owners.txt');
  const map = existsSync(mapFile) ? mapOf(readFileSync(mapFile, 'utf8')) : new Map();
  const wrong = mapFindings(files, map, owners);
  if (wrong.length) {
    console.error(wrong.join('\n'));
    return 1;
  }
  const imports = [];
  for (const from of files.filter((f) => SOURCES.test(f))) {
    for (const spec of specifiers(readFileSync(join(web, from), 'utf8'))) {
      const to = resolve(from, spec, (p) => has.has(p));
      if (to?.startsWith('src/')) imports.push([from, to]);
    }
  }
  const doors = new Map(owners.map((o) => [o, has.has(`${LIB}${o}/door.txt`) ? doorOf(o, readFileSync(join(web, LIB, o, 'door.txt'), 'utf8')) : new Set()]));
  const counts = breaks(imports, (p) => placeOf(p, map, owners), tiers, (o) => doors.get(o) ?? new Set());
  return ratchet(mode, counts, join(repo, 'page-imports.txt'), HEADER, 'node scripts/gate/imports.mjs shrink', 'imports');
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
