// The page's meaning check (0.20's gate lines; the owner, 2026-12-16, by question: "Yes, in 0.20's gate lines"), as the
// server's code shape judges its moves (tools/code-shape/judge.py's meaning): the page's code is placed by meaning, never by
// its lowest reader, and each move carries its reason. A placement by its readers is a finding until the owner rules; every
// one known is listed from the start, and the list only shrinks as each is placed again by a ruling (the owner, the same
// day: "List them, shrink by ruling").
//
// The placements and their reasons are page-placements.txt's: one line a placed file (`web/src/lib/…`) or export
// (`…#name`) and its why. The mover (moves.mjs) writes its moves' lines from the owner map's why, the split (split.mjs) its
// exports' from its why file, and a hand move takes them along (`node scripts/gate/lists.mjs move placements <list> <from>
// <to>`, for the record and for the list). A why that places by readers begins `readers:`; a ruling is written with its
// date and words.
//
// A call lives with the page owner of the server route it reaches (the owner, 2026-12-16, by question: "One rule: route's
// owner"): each export of an owner's calls.ts, and of the hub (core/api.ts), that names a route of the table (routes.mjs)
// is checked against that route's page owner. page-route-owners.txt gives it where the server's file does not: the most
// specific of its route prefixes (`/api/…`) that takes the route, else its line for the file that registers the route, an
// api/src/api/<area>.rs naming its page owner itself. A call that fits needs no line; one that does not is a finding until a
// ruling's line in page-placements.txt gives it the owner's words. A path helper (`const albumPath = (…) => \`/api/…\``)
// is no call. When the server moves or renames what a table key names, the key follows it (`node scripts/gate/lists.mjs
// move placements page-route-owners.txt <from> <to>`), or the check fails on it: a path change never grows the list.
//
// The findings are the `readers:` lines standing and the calls out of their route's owner with no ruling. The record's own
// faults (a line with no why, one naming nothing, a unit given twice), an owner map line with no why, a route table line
// with no why, no page owner or naming nothing the server registers, and a call's route with no page owner fail whatever
// the list says. The check sees only what is marked: a why not marked `readers:` is taken at its word, so a green check is
// no proof that the page is placed by meaning. The record's honesty carries the rest, its backfill's first.
//
//   node scripts/gate/meaning.mjs check|start|shrink [repository]

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { filesUnder, tiersOf } from './imports.mjs';
import { ratchet, ratchetArgs, recordMoved } from './lists.mjs';
import { inlined, namedIn, pathHelpers, registered, table } from './routes.mjs';

/** A why that places by readers begins so: a finding until the owner rules. */
export const READERS = 'readers:';
const TAB = '\t';
const RECORD = 'page-placements.txt';
const LIST = 'page-meaning.txt';
const MAP = 'page-owners.txt';
const ROUTE_OWNERS = 'page-route-owners.txt';
/** An owner's calls, and the hub's (core's own client). */
const CALLS = /^web\/src\/lib\/(?:([a-z]+)\/calls\.ts|(core)\/api\.ts)$/;

export const RECORD_HEADER = [
  "# The page's placements and their reasons (0.20's gate lines, the page's meaning check, scripts/gate/meaning.mjs): one line a",
  '# placed file (web/src/lib/…) or export (…#name) and its why, tab-separated. By meaning, never by the lowest reader (the',
  '# owner, 2026-12-16, by question): a why that places by readers begins `readers:` and is a finding until the owner rules; a',
  "# ruling is written with its date and words, a call's too where it is not its route's owner's. The mover writes its moves'",
  "# lines from the owner map's why, the split its exports' from its why file, a hand move takes them along",
  "# (`node scripts/gate/lists.mjs move placements`); by hand, only a ruling's words. The check sees only what is marked",
  '# `readers:`: any other why is taken at its word.',
  '# unit\twhy',
].join('\n');

const HEADER = [
  "# The page's placements by their readers (0.20's gate lines, the page's meaning check; the owner, 2026-12-16, by question:",
  '# "List them, shrink by ruling"): each line of page-placements.txt whose why begins `readers:`, and each call out of its',
  '# route\'s owner ("One rule: route\'s owner"), a finding until the owner rules and it is placed again by meaning, or given',
  "# the ruling's words. Written by the tool, never by hand: `node scripts/gate/meaning.mjs start|shrink`. The list only",
  '# shrinks.',
  '# unit\tcount',
].join('\n');

/** A record's text: its placements (`{ unit, why }`) and what is wrong with its lines. */
export function recordOf(text) {
  const placed = [];
  const wrong = [];
  for (const line of text.replaceAll('\r', '').split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const at = line.indexOf(TAB);
    const unit = (at < 0 ? line : line.slice(0, at)).trim();
    const why = at < 0 ? '' : line.slice(at + 1).trim();
    if (!why) wrong.push(`no why: ${unit}`);
    else placed.push({ unit, why });
  }
  return { placed, wrong };
}

/** The names a module's text exports: its functions, classes, constants and variables, types and interfaces, enums, and the
 * names of its export lists (a re-export's too). */
export function exportsOf(text) {
  const names = new Set();
  const DECLARED = /^export\s+(?:declare\s+)?(?:async\s+)?(?:function\*?|class|const|let|var|type|interface|enum)\s+([A-Za-z_$][\w$]*)/gm;
  for (const m of text.matchAll(DECLARED)) names.add(m[1]);
  for (const m of text.matchAll(/^export\s+(?:type\s+)?\{([^}]*)\}/gm)) {
    for (const part of m[1].split(',')) {
      const name = part.trim().replace(/^type\s+/, '').split(/\s+as\s+/).pop().trim();
      if (name) names.add(name);
    }
  }
  return names;
}

/** A module's exported functions and values, each its name and its statement's text: from its line to the next line that
 * starts a statement at the margin (a declaration, an import, a comment). */
export function statementsOf(text) {
  const lines = text.replaceAll('\r', '').split('\n');
  const starts = lines.flatMap((line, i) => (/^[A-Za-z/@]/.test(line) ? [i] : []));
  return starts.flatMap((at, k) => {
    const m = /^export\s+(?:async\s+)?(?:const|let|function\*?)\s+([A-Za-z_$][\w$]*)/.exec(lines[at]);
    return m ? [{ name: m[1], text: lines.slice(at, starts[k + 1] ?? lines.length).join('\n') }] : [];
  });
}

/** A route's area: the file that registers it; one of server/crates/api/src/api/<area>.rs by its area's name. */
export const areaOf = (file) => /^server\/crates\/api\/src\/api\/([a-z]+)\.rs$/.exec(file)?.[1] ?? file;

/** The route table's text (page-route-owners.txt: `<key>\t<owner>\t<why>`, a key a server file or a route prefix): each
 * key's page owner, and what is wrong. */
export function routeOwnersOf(text) {
  const owners = new Map();
  const wrong = [];
  for (const line of text.replaceAll('\r', '').split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const [key = '', owner = '', why = ''] = line.split(TAB).map((f) => f.trim());
    if (!/^(\/|server\/)/.test(key)) wrong.push(`${ROUTE_OWNERS}: ${key}: a key is a server file (server/…) or a route prefix (/…)`);
    else if (!owner || !why) wrong.push(`${ROUTE_OWNERS}: ${key}: an owner and its why`);
    else owners.set(key, owner);
  }
  return { owners, wrong };
}

/** What is wrong with the route table's lines against the server (`table`: key → owner): an owner no page owner, an area's
 * file (which names its owner itself; a route prefix goes before it), a route prefix naming no route of `paths`, a file
 * registering none (`files`, the registering files). After a move or a rename a key follows it (`node
 * scripts/gate/lists.mjs move placements page-route-owners.txt <from> <to>`), or names nothing. */
export function tableFaults(table, paths, files, owners) {
  const out = [];
  for (const [key, owner] of table) {
    if (!owners.has(owner)) out.push(`${ROUTE_OWNERS}: ${key}: ${owner} is no page owner`);
    else if (!key.startsWith('/') && areaOf(key) !== key) out.push(`${ROUTE_OWNERS}: ${key}: an area's file names its owner itself`);
    else if (key.startsWith('/') ? !paths.some((p) => p === key || p.startsWith(`${key}/`)) : !files.has(key)) {
      out.push(`${ROUTE_OWNERS}: ${key} names nothing the server registers`);
    }
  }
  return out;
}

/** A route's page owner (`path`): the most specific of the table's route prefixes that takes it (the path, or one under it),
 * else its area's (`areaOf(path)`, null where no file registers it): its name where `owners` has it, else the table's file
 * line. `{ owner }`, or `{ fault }` where no file registers it or nothing gives its area an owner. */
export function routeOwner(path, areaOf, table, owners) {
  const prefix = [...table.keys()]
    .filter((k) => k.startsWith('/') && (path === k || path.startsWith(`${k}/`)))
    .sort((a, b) => b.length - a.length)[0];
  if (prefix !== undefined) return { owner: table.get(prefix) };
  const area = areaOf(path);
  if (area === null) return { fault: `no file registers ${path}` };
  const owner = table.get(area) ?? (owners.has(area) ? area : null);
  return owner === null ? { fault: `no page owner for the routes of ${area} (${ROUTE_OWNERS})` } : { owner };
}

/** The calls out of their route's owner (`calls`: `{ unit, owner, routes }`, the route paths each names): those whose routes'
 * page owners (routeOwner) are not their own owner alone. `faults`: a route no file registers, an area no owner takes. */
export function astray(calls, areaOf, table, owners) {
  const out = [];
  const faults = new Set();
  for (const { unit, owner, routes } of calls) {
    const theirs = new Set();
    for (const path of routes) {
      const page = routeOwner(path, areaOf, table, owners);
      if (page.fault) faults.add(`${page.fault}, which ${unit} reaches`);
      else theirs.add(page.owner);
    }
    if (theirs.size && (theirs.size > 1 || !theirs.has(owner))) out.push(unit);
  }
  return { astray: out, faults: [...faults].sort() };
}

/** The findings over the record's placements: `counts` (each a list key, the unit) and the record's own faults (`wrong`).
 * `files`: the repository's paths; `exportsIn(path)`: the names a file exports; `calls`: the calls out of their route's
 * owner, each a finding unless a line not by readers gives it a ruling. */
export function findings(placed, files, exportsIn, calls = []) {
  const counts = new Map();
  const wrong = [];
  const said = new Map();
  for (const { unit, why } of placed) {
    if (said.has(unit)) wrong.push(`given twice: ${unit}`);
    said.set(unit, why);
    const [path, name] = unit.split('#');
    if (!files.has(path) || (name !== undefined && !exportsIn(path).has(name))) wrong.push(`names nothing: ${unit}`);
    else if (why.startsWith(READERS)) counts.set(unit, 1);
  }
  for (const unit of calls) if (!said.has(unit) || said.get(unit).startsWith(READERS)) counts.set(unit, 1);
  return { counts, wrong: wrong.sort() };
}

/** The owner map's whys (page-owners.txt's third field), by its keys as mapOf reads them (`src/lib/…`). */
export function whysOf(text) {
  const whys = new Map();
  for (const line of text.replaceAll('\r', '').split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const [path = '', , why = ''] = line.split(TAB).map((f) => f.trim());
    whys.set(`src/lib/${path}`, why);
  }
  return whys;
}

/** Why a moved file (`src/lib/…`) goes where the map sends it: its own line's why, or its folder's. */
export function whyOf(whys, file) {
  if (whys.has(file)) return whys.get(file);
  const folder = [...whys.keys()].filter((k) => k.endsWith('/') && file.startsWith(k)).sort((a, b) => b.length - a.length)[0];
  return folder === undefined ? '' : whys.get(folder);
}

/** What a move may not do (the mover refuses it, writing nothing): a file moved with no why, or by its readers, which is a
 * finding and waits for the owner's ruling. `moved`: old → new, paths under web/. */
export function refusals(moved, whys) {
  const out = [];
  for (const old of moved.keys()) {
    const why = whyOf(whys, old);
    if (!why) out.push(`no why: ${old} (the owner map's third field says what the file means to its owner)`);
    else if (why.startsWith(READERS)) out.push(`placed by its readers: ${old} (a finding, which waits for the owner's ruling)`);
  }
  return out;
}

/** The record after a move (`moved`: old → new, paths under web/): the moved files' lines follow them, each, its exports'
 * too, given the move's why from the map (the move places them again); a moved file with no line is given one. */
export function recordAfter(text, moved, whys) {
  const moves = [...moved].map(([old, now]) => [`web/${old}`, `web/${now}`]);
  const why = new Map([...moved].map(([old, now]) => [`web/${now}`, whyOf(whys, old)]));
  const { text: after } = recordMoved(text || `${RECORD_HEADER}\n`, moves);
  const given = new Set();
  const out = after
    .replace(/\n+$/, '')
    .split('\n')
    .map((line) => {
      if (!line.trim() || line.startsWith('#')) return line;
      const unit = line.split(TAB)[0];
      const path = unit.split('#')[0];
      if (!why.has(path)) return line;
      if (path === unit) given.add(path);
      return `${unit}${TAB}${why.get(path)}`;
    });
  for (const [path, w] of why) if (!given.has(path)) out.push(`${path}${TAB}${w}`);
  return `${out.join('\n')}\n`;
}

/** The calls the page makes, each its unit, its owner and the route paths it names; each route's area; the paths the server
 * registers and the files that register them. */
function callsOf(repo, files, read) {
  const lookups = table(read('server/tests/get_lookups.txt'), read('server/tests/write_lookups.txt'));
  const paths = new Set(lookups.map((r) => r.slice(r.indexOf(' ') + 1)));
  const named = namedIn([...paths]);
  const tracked = execFileSync('git', ['-C', repo, 'ls-files', '-z', 'server/crates'], { encoding: 'utf8' }).split('\0');
  const where = registered(new Map(tracked.filter((f) => f.endsWith('.rs') && existsSync(join(repo, f))).map((f) => [f, read(f)])), paths);
  const page = [...files].filter((f) => /\.(ts|js|svelte)$/.test(f)).sort();
  const texts = page.map(read);
  const helpers = pathHelpers(texts);
  const code = inlined(texts);
  const calls = [];
  page.forEach((path, i) => {
    const m = CALLS.exec(path);
    if (!m) return;
    for (const { name, text } of statementsOf(code[i])) {
      const routes = helpers.has(name) ? [] : named(text);
      if (routes.length) calls.push({ unit: `${path}#${name}`, owner: m[1] ?? m[2], routes });
    }
  });
  return {
    calls,
    areaOf: (path) => (where.has(path) ? areaOf(where.get(path)) : null),
    paths: [...where.keys()],
    registering: new Set(where.values()),
  };
}

function main() {
  const args = ratchetArgs(process.argv.slice(2));
  if (!args) return 2;
  const { mode, repo } = args;
  const read = (p) => readFileSync(join(repo, p), 'utf8');
  const files = new Set(filesUnder(repo, 'web/src'));
  const texts = new Map();
  const exportsIn = (path) => {
    if (!texts.has(path)) texts.set(path, exportsOf(read(path)));
    return texts.get(path);
  };
  const faults = [];
  const owners = new Set(['core', 'ui', ...tiersOf(read('docs/reference/spec/apps.md')).flat()]);
  const routeTable = routeOwnersOf(existsSync(join(repo, ROUTE_OWNERS)) ? read(ROUTE_OWNERS) : '');
  faults.push(...routeTable.wrong);
  let out = [];
  try {
    const { calls, areaOf: areaOfPath, paths, registering } = callsOf(repo, files, read);
    faults.push(...tableFaults(routeTable.owners, paths, registering, owners));
    const judged = astray(calls, areaOfPath, routeTable.owners, owners);
    faults.push(...judged.faults);
    out = judged.astray;
  } catch (e) {
    faults.push(`the calls' routes: ${e.message}`);
  }
  const record = existsSync(join(repo, RECORD)) ? recordOf(read(RECORD)) : { placed: [], wrong: [] };
  const { counts, wrong } = findings(record.placed, files, exportsIn, out);
  const map = existsSync(join(repo, MAP)) ? whysOf(read(MAP)) : new Map();
  const unsaid = [...map].filter(([, why]) => !why).map(([path]) => `the owner map gives no why: ${path}`);
  faults.push(...record.wrong, ...wrong, ...unsaid);
  if (faults.length) {
    console.error(faults.join('\n'));
    return 1;
  }
  return ratchet(mode, counts, join(repo, LIST), HEADER.split('\n'), 'node scripts/gate/meaning.mjs shrink', 'meaning');
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
