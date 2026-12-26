// The gate's shrinking lists (0.20's three more gate lines, decision 0114's shape): what a tool finds now, read against a
// list kept in the repository that only shrinks. Each line is a key (tab-separated fields) and a count. A key the list does
// not name fails, as does one counted higher than its line; one counted lower or gone fails too, until the list is shrunk to
// it, so the list never keeps room to grow back into. Three readers: knip on the page (unused files, exports, types and
// dependencies; knip.txt), duplicated code over the codebases (jscpd's clones, duplicated lines per pair of files;
// clones.txt) and the server's warnings (cargo's JSON from two builds, every target's and production's, per file and lint;
// warnings.txt).
//
//   node scripts/gate/lists.mjs check|start|shrink knip|clones|uncalled|untested <report> <list>
//   node scripts/gate/lists.mjs check|start|shrink warnings <every target's report> <production's report> <list>
//   node scripts/gate/lists.mjs move knip|clones|warnings|uncalled|untested|placements|asserts <list> <from> <to> [<from> <to>...]
//   node scripts/gate/lists.mjs split clones <report> <list> <from> <to> [<to>...]
//   node scripts/gate/lists.mjs merge clones <report> <list> <merged-in line's report> <fork's report> [<from> <to>...]
//   node scripts/gate/lists.mjs total clones <base's report> <moved tree's report>
//   node scripts/gate/lists.mjs copies clones <moved tree's report> <mover's summary> <prefix> <base's root> <moved tree's root>
//
// check: the answer above, every line higher and every line lower named, with both totals (a clone paired with another of its
// copies raises one line and lowers another); a list missing fails, however little the tool found. start: writes the list from the report, once, while it names nothing (a starting list is the
// tool's, never typed). shrink: writes the lines down to the counts now, dropping those gone; it refuses while anything is
// new or higher. A report the reader cannot read fails, so nothing passes unread. move: a moved file's lines follow it (the
// owner, 2026-12-16, by question: rows follow the move), every field naming a moved path written anew, a folder moved by its
// prefix (`<from>/ <to>/`), a clone's two files sorted again; a move that would make two lines one refuses, writing nothing.
// split: a file whose code went into others (the owner, 2026-12-19, by question: "Tool learns splits"), so a clone pair inside
// it may come to cross two: every pair naming one of the split's files written at jscpd's measure from its report, every
// other line kept as listed for the check to judge.
// merge: another line merged in that kept no clones list (0.19's point releases into 0.20; the owner, 2026-12-20, by question:
// "Tool learns merges"): jscpd run on the merged-in parent's tree and on the fork's (the merge base), each pair the merge
// left new or higher written up to its listed count plus what the merged-in line grew it since the fork, never past what
// jscpd counts now. A pair the merge itself made (in no line's report) gets nothing and still fails, as does what grew past
// both lines' share; each such pair is named. Every other line kept as listed for the check to judge. The files the merge
// moved (0.20's page owners' folders) given as move's, the merged-in line's and the fork's pairs are read at their new paths.
// total and copies: a move's landing re-makes the clone list from the moved tree (B1a's landing; the owner, 2026-12-22), on
// one condition: the move copied no code. total says jscpd's duplicated lines on the base and on the moved tree, a report
// alone: rewriting paths and putting code side by side makes text that was already there read alike, and raises it with no
// code added. copies judges each clone of the moved tree by its text (paths cut to their last segment, use statements
// dropped, whitespace collapsed): counted in the files the clone names, and in the base in the files their code came from
// (the mover's summary's moved lines, `<prefix>` before each path; a tests' file written beside its file takes its file's;
// a file the move left keeps its own). Found more often after than before is a copy, named, and fails. A text the base
// holds nowhere in those files (the move rewrote more than paths) and a file nothing says the origin of are listed, unjudged.
// The placements kind is the page meaning check's (meaning.mjs): its record (page-placements.txt, `<unit>\t<why>`, no
// counts), its list (page-meaning.txt), a unit naming a file's export (`<file>#<name>`) following its file, each why kept,
// and its route table (page-route-owners.txt), a key following the server's file or route that moves or is renamed.
// The asserts kind is the asserts check's record (asserts.mjs; test-asserts.txt, `<file>\t<name>\t<why>`, no counts): a
// helper's line follows its function (`<file>#<name>`, as the complexity list's moves name a cut file's functions), else
// its file moved whole, each why kept; a move that would give two lines one file and name refuses, writing nothing.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const TAB = '\t';
const slash = (path) => path.replaceAll('\\', '/').replace(/^\.\//, '');
const add = (counts, key, n = 1) => counts.set(key, (counts.get(key) ?? 0) + n);

/** A list's text: its `#` header lines, and each key's count. A line that is no `<key>\t<count>` throws. */
export function parse(text) {
  const header = [];
  const listed = new Map();
  for (const line of text.replaceAll('\r', '').split('\n')) {
    if (!line.trim()) continue;
    if (line.startsWith('#')) {
      header.push(line);
      continue;
    }
    const at = line.lastIndexOf(TAB);
    const count = line.slice(at + 1);
    if (at < 1 || !/^\d+$/.test(count)) throw new Error(`not <key>\\t<count>: "${line}"`);
    listed.set(line.slice(0, at), Number(count));
  }
  return { header, listed };
}

/** What is wrong with the counts now against the list: `grown` (new or higher), `fallen` (lower or gone); each
 * `{ key, now, listed }`, a count missing as 0. */
export function judge(listed, now) {
  const grown = [...now].filter(([key, n]) => n > (listed.get(key) ?? 0)).map(([key, n]) => ({ key, now: n, listed: listed.get(key) ?? 0 }));
  const fallen = [...listed].filter(([key, l]) => (now.get(key) ?? 0) < l).map(([key, l]) => ({ key, now: now.get(key) ?? 0, listed: l }));
  return { grown, fallen };
}

/** A list's text from its header and counts, the keys in code point order (the same on every machine). */
export function written(header, counts) {
  const keys = [...counts.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  return [...header, ...keys.map((k) => `${k}${TAB}${counts.get(k)}`)].join('\n') + '\n';
}

/** A report's JSON, passing over any output before it (a package manager's banner); undefined where there is none. */
function json(text) {
  const at = text.indexOf('{');
  if (at < 0) return undefined;
  try {
    return JSON.parse(text.slice(at));
  } catch {
    return undefined;
  }
}

/** knip's JSON report (major 5 or 6) of the page run from `root`: each finding `<root><file>\t<kind>\t<name>`, 1 each. */
export function knipFound(text, root = 'web/') {
  const counts = new Map();
  const failures = [];
  const report = json(text);
  if (!Array.isArray(report?.issues)) return { counts, failures: ['knip: no JSON report with its issues'] };
  const named = (item) => (item && typeof item.name === 'string' ? (item.namespace ? `${item.namespace}.${item.name}` : item.name) : undefined);
  // Major 5 lists unused files apart; major 6 as each file's `files`.
  for (const file of report.files ?? []) add(counts, [`${root}${file}`, 'files', `${root}${file}`].join(TAB));
  for (const issue of report.issues) {
    const file = `${root}${issue.file}`;
    for (const [kind, value] of Object.entries(issue)) {
      if (kind === 'file' || kind === 'owners' || value === null || value === undefined) continue;
      const names = [];
      if (Array.isArray(value)) {
        for (const item of value) {
          const name = Array.isArray(item) ? (item.every((i) => named(i)) ? item.map(named).join('|') : undefined) : named(item);
          names.push(name === undefined ? undefined : kind === 'files' ? `${root}${name}` : name);
        }
      } else if (typeof value === 'object') {
        // Major 5's members by their enum or class: { Mode: [{ name }] }.
        for (const [parent, members] of Object.entries(value)) {
          for (const m of Array.isArray(members) ? members : [undefined]) names.push(named(m) === undefined ? undefined : `${parent}.${named(m)}`);
        }
      } else {
        names.push(undefined);
      }
      for (const name of names) {
        if (name === undefined) failures.push(`knip: ${file} ${kind}: a finding not read: ${JSON.stringify(value)}`);
        else add(counts, [file, kind, name].join(TAB));
      }
    }
  }
  return { counts, failures };
}

/** jscpd's JSON report: duplicated lines per pair of files, `<file>\t<file>` in order. */
export function clonesFound(text) {
  const counts = new Map();
  const report = json(text);
  const clones = report?.duplicates ?? report?.duplications;
  if (!Array.isArray(clones)) return { counts, failures: ['clones: no JSON report with its duplicates'] };
  const failures = [];
  for (const c of clones) {
    const a = c?.firstFile?.name;
    const b = c?.secondFile?.name;
    if (typeof a !== 'string' || typeof b !== 'string' || !Number.isInteger(c.lines)) {
      failures.push(`clones: a clone not read: ${JSON.stringify(c)?.slice(0, 200)}`);
      continue;
    }
    add(counts, [slash(a), slash(b)].sort().join(TAB), c.lines);
  }
  return { counts, failures };
}

/** cargo's JSON messages, a report per build: the gate gives two (the owner, 2026-12-16), the complexity step's Clippy run
 * over every target, which allows Clippy's lints but its score, and production's build, where the tests' feature is off, so a
 * function only tests call is dead there. Each of the compiler's warnings once (a file checked for several targets, or in
 * both builds, warns once), `<file>\t<lint>`. Clippy's own (the score, complexity.txt's) and a vendored dependency's code are
 * not this list's. An error is a failure: the check did not pass; so is a report whose build never finished well (empty: the
 * tool not there; cut short; failed), which would read as no warnings, and so is no report at all. */
export function warningsFound(...texts) {
  const counts = new Map();
  const failures = texts.length ? [] : ['warnings: no report of cargo\'s read'];
  const seen = new Set();
  for (const text of texts) {
    let finished = false;
    for (const line of text.split('\n')) {
      if (!line.startsWith('{')) continue;
      let m;
      try {
        m = JSON.parse(line);
      } catch {
        continue;
      }
      if (m.reason === 'build-finished') finished = m.success === true;
      if (m.reason !== 'compiler-message') continue;
      const { level, message, code, spans, rendered } = m.message;
      if (level === 'error') failures.push(`warnings: the check failed: ${rendered || message}`);
      if (level !== 'warning' || !spans?.length) continue;
      const span = spans.find((s) => s.is_primary) ?? spans[0];
      const file = slash(span.file_name);
      // Vendored code (vendor/*/VENDORED.md) is a path dependency's own, as the complexity ratchet reads it.
      if (/(^|\/)vendor\//.test(file) || /^([A-Za-z]:)?\//.test(file)) continue;
      const lint = code?.code ?? 'warning';
      if (lint.startsWith('clippy::')) continue;
      const once = [file, span.line_start, span.column_start, lint, message].join(TAB);
      if (seen.has(once)) continue;
      seen.add(once);
      add(counts, [`server/${file}`, lint].join(TAB));
    }
    if (!finished) failures.push("warnings: a cargo report has no finished build (empty, cut short or failed): no list read from it");
  }
  return { counts, failures };
}

/** The route checks' report (scripts/gate/routes.mjs report): its `uncalled` or `untested` routes, each a line of count 1. */
export const routesFound = (key) => (text) => {
  const counts = new Map();
  const routes = json(text)?.[key];
  if (!Array.isArray(routes) || !routes.every((r) => typeof r === 'string')) return { counts, failures: [`${key}: no report from routes.mjs with its ${key} routes`] };
  for (const r of routes) add(counts, r);
  return { counts, failures: [] };
};

const READERS = { knip: knipFound, clones: clonesFound, warnings: warningsFound, uncalled: routesFound('uncalled'), untested: routesFound('untested') };
const HEADERS = {
  knip: "# knip on the page (0.20, decision 0114): each unused file, export, type and dependency it finds. Written by the tool,\n# never by hand: `node scripts/gate/lists.mjs start|shrink knip <report> knip.txt`. The list only shrinks.\n# file\tkind\tname\tcount",
  clones: '# Duplicated code over the codebases (0.20, decision 0114): jscpd\'s clones, duplicated lines per pair of files. Written by\n# the tool, never by hand: `node scripts/gate/lists.mjs start|shrink clones <report> clones.txt`. The list only shrinks.\n# file\tfile\tlines',
  warnings: "# The server's warnings (0.20, decision 0114): cargo's over every target and over production's build (the owner, 2026-12-16),\n# per file and lint, dead code among them. Written by the tool, never by hand: `node scripts/gate/lists.mjs start|shrink\n# warnings <every target's report> <production's report> warnings.txt`. The list only shrinks.\n# file\tlint\tcount",
  uncalled: "# The routes no client calls and nothing outside reaches (0.20's gate, the owner 2026-12-12): each wired in or deleted by\n# hand, then the list shrunk. Written by the tool, never by hand: `node scripts/gate/lists.mjs start|shrink uncalled <report>\n# routes-uncalled.txt` (the report scripts/gate/routes.mjs's). The list only shrinks.\n# route\tcount",
  untested: "# The routes no test got a success from (0.20's gate, the owner 2026-12-12; a success, 2026-12-13): the server tests' and the\n# browser suite's requests, never the source text. Written by the tool, never by hand: `node scripts/gate/lists.mjs start|shrink\n# untested <report> routes-untested.txt` (the report scripts/gate/routes.mjs's). The list only shrinks: no new route untested.\n# route\tcount",
};

/** A check's command line with a shrinking list of its own, `check|start|shrink [repository]`: its mode and its
 * repository, or null once the usage is said. */
export function ratchetArgs(args) {
  const [mode, repo = '.'] = args;
  if (['check', 'start', 'shrink'].includes(mode)) return { mode, repo };
  console.error('check|start|shrink [repository]');
  return null;
}

/** A shrinking list's run over what a tool found now (`counts`): check, start (writes the list while it names nothing,
 * with `first` as its header) or shrink (writes it down to the counts, refusing while anything is new or higher).
 * `again` is the command that shrinks it, `name` what the list is of. Its exit code. */
export function ratchet(mode, counts, list, first, again, name) {
  const { header, listed } = existsSync(list) ? parse(readFileSync(list, 'utf8')) : { header: [], listed: new Map() };
  const show = (k) => k.replaceAll(TAB, ' ');
  if (mode === 'start') {
    if (listed.size) {
      console.error(`${list} names ${listed.size} already: start writes a list only while it is empty`);
      return 1;
    }
    writeFileSync(list, written(header.length ? header : first, counts));
    console.log(`${list}: ${counts.size} lines, as the tool found them`);
    return 0;
  }
  if (!existsSync(list)) {
    console.error(`${list} is missing: a list is the tool's, started once (\`${again.replace(' shrink ', ' start ')}\`), never left out`);
    return 1;
  }
  const { grown, fallen } = judge(listed, counts);
  for (const g of grown) console.error(g.listed ? `higher: ${show(g.key)} ${g.now}, listed at ${g.listed}` : `new: ${show(g.key)} ${g.now}`);
  if (mode === 'check' && (grown.length || fallen.length)) {
    const total = (of) => [...of.values()].reduce((sum, n) => sum + n, 0);
    for (const f of fallen) console.error(`lower: ${show(f.key)} ${f.now}, listed at ${f.listed}`);
    console.error(`${name}: ${total(counts)} in all now, ${total(listed)} listed`);
  }
  if (grown.length) return 1;
  if (mode === 'shrink') {
    writeFileSync(list, written(header, new Map([...listed].filter(([k]) => counts.has(k)).map(([k]) => [k, counts.get(k)]))));
    console.log(`${list}: ${fallen.length} lines lowered or gone, ${counts.size} left`);
    return 0;
  }
  if (fallen.length) {
    console.error(`the list only shrinks: \`${again}\` writes it`);
    return 1;
  }
  console.log(`${name}: ${counts.size} lines in ${list}, none new, none higher`);
  return 0;
}

/** A field written anew for the moves (moved's): a moved path, or one under a moved folder; with `exports`, a unit naming a
 * file's export (`<file>#<name>`) follows its file. */
function anewFor(moves, exports) {
  return (field) => {
    const m = moves.find(([from]) => (from.endsWith('/') ? field.startsWith(from) : field === from || (exports && field.startsWith(`${from}#`))));
    return m ? m[1] + field.slice(m[0].length) : field;
  };
}

/** A list's text with its lines following moved files (`moves`, each [from, to]; a `from` ending in `/` a folder, its `to`
 * one too, moving every path under it): every field naming a moved path written anew, a clone's two files sorted again as
 * clonesFound sorts them. Throws, naming the line, where two lines would become one: which pair of files that is is never
 * guessed. Its text and how many lines moved. */
export function moved(text, kind, moves) {
  for (const [from, to] of moves) {
    if (from.endsWith('/') !== to.endsWith('/')) throw new Error(`a folder moves to a folder, a file to a file: ${from} ${to}`);
  }
  const anew = anewFor(moves, kind === 'placements');
  const { header, listed } = parse(text);
  const out = new Map();
  let changed = 0;
  for (const [k, n] of listed) {
    const fields = k.split(TAB).map(anew);
    if (kind === 'clones') fields.sort();
    const key = fields.join(TAB);
    if (out.has(key)) throw new Error(`two lines would be one: ${key.replaceAll(TAB, ' ')}`);
    out.set(key, n);
    if (key !== k) changed += 1;
  }
  return { text: written(header, out), changed };
}

/** A clone list's text with the pairs of a split's files (`files`: the file split and those its code went to) written at
 * the report's counts (`now`, clonesFound's), every other line kept. Its text and how many lines changed. */
export function splitClones(text, now, files) {
  const among = (key) => key.split(TAB).some((f) => files.includes(f));
  const { header, listed } = parse(text);
  const out = new Map([...listed].filter(([k]) => !among(k)));
  for (const [k, n] of now) if (among(k)) out.set(k, n);
  const changed = [...out].filter(([k, n]) => listed.get(k) !== n).length + [...listed.keys()].filter((k) => !out.has(k)).length;
  return { text: written(header, out), changed };
}

/** A clone list's text after a merge (`now`, `theirs`, `fork`: clonesFound's counts of the merged tree, the merged-in
 * parent's and the merge base's): each pair counted above its line brought up to its listed count plus the merged-in line's
 * growth since the fork, never past its count now; every other line kept. Its text, how many lines changed, and the pairs
 * still over what the merge brought (`[key, now, brought]`). */
export function mergedClones(text, now, theirs, fork) {
  const { header, listed } = parse(text);
  const out = new Map(listed);
  const over = [];
  let changed = 0;
  for (const [k, n] of now) {
    const had = listed.get(k) ?? 0;
    if (n <= had) continue;
    const brought = had + Math.max(0, (theirs.get(k) ?? 0) - (fork.get(k) ?? 0));
    const to = Math.min(n, brought);
    if (to > had) {
      out.set(k, to);
      changed++;
    }
    if (n > to) over.push([k, n, brought]);
  }
  return { text: written(header, out), changed, over };
}

/** The placements' record's text (page-placements.txt: `<unit>\t<why>`, no counts; or the route table's, its keys a server
 * file or a route prefix) with its units following moved files (`moves` as moved's, a unit naming a file's export following
 * its file), the rest of each line kept. Throws, naming the unit, where a moved line would give a unit another line gives.
 * Its text and how many lines moved. */
export function recordMoved(text, moves) {
  const anew = anewFor(moves, true);
  const lines = text
    .replaceAll('\r', '')
    .split('\n')
    .map((line) => {
      if (!line.trim() || line.startsWith('#')) return { line };
      const at = line.indexOf(TAB);
      const unit = at < 0 ? line : line.slice(0, at);
      return { line, unit, now: anew(unit), rest: at < 0 ? '' : line.slice(at) };
    });
  const follow = lines.filter((l) => l.unit !== undefined && l.now !== l.unit);
  for (const f of follow) if (lines.some((l) => l !== f && l.now === f.now)) throw new Error(`two lines would be one: ${f.now}`);
  return { text: lines.map((l) => (l.unit === undefined ? l.line : l.now + l.rest)).join('\n'), changed: follow.length };
}

/** The asserts record's text (test-asserts.txt: `<file>\t<name>\t<why>`, no counts) with each helper following the move
 * (`moves` as moved's): its function's (`<file>#<name>`) where that is named, else its file's, a folder's by its prefix;
 * every why and comment kept, the lines in their order. Throws, naming the helper, where two lines would name one file and
 * name. Its text and how many lines moved. */
export function assertsMoved(text, moves) {
  const anew = anewFor(moves, false);
  const lines = text
    .replaceAll('\r', '')
    .split('\n')
    .map((line) => {
      if (!line.trim() || line.startsWith('#')) return { line };
      const [file, name, ...why] = line.split(TAB);
      const fn = moves.find(([from]) => from === `${file}#${name}`);
      return { line, key: `${file}${TAB}${name}`, file: fn ? fn[1] : anew(file), name, why };
    });
  const seen = new Set();
  let changed = 0;
  for (const l of lines.filter((l) => l.key !== undefined)) {
    const now = `${l.file}${TAB}${l.name}`;
    if (seen.has(now)) throw new Error(`two lines would be one: ${l.file} ${l.name}`);
    seen.add(now);
    if (now !== l.key) changed += 1;
  }
  return { text: lines.map((l) => (l.key === undefined ? l.line : [l.file, l.name, ...l.why].join(TAB))).join('\n'), changed };
}

/** Whether a placements file is a record or the route table (a line with no count), not the list. */
const isRecord = (text) => text.replaceAll('\r', '').split('\n').some((l) => l.trim() && !l.startsWith('#') && !/\t\d+$/.test(l));

/** The reports each list is read from, by name: the warnings' two builds, every other list its tool's one report. */
const REPORTS = { warnings: ["<every target's report>", "<production's report>"] };
const USAGE = [
  'check|start|shrink knip|clones|uncalled|untested <report> <list>',
  `check|start|shrink warnings ${REPORTS.warnings.join(' ')} <list>`,
  'move knip|clones|warnings|uncalled|untested|placements|asserts <list> <from> <to> [<from> <to>...]',
  'split clones <report> <list> <from> <to> [<to>...]',
  "merge clones <report> <list> <merged-in line's report> <fork's report> [<from> <to>...]",
  "total clones <base's report> <moved tree's report>",
  "copies clones <moved tree's report> <mover's summary> <prefix> <base's root> <moved tree's root>",
].join('\n');

/** move: the list's lines following the moved files, written back; nothing written where the move refuses. Its exit code. */
function move(kind, [list, ...paths]) {
  if (!(READERS[kind] || kind === 'placements' || kind === 'asserts') || !list || !paths.length || paths.length % 2) {
    console.error(USAGE);
    return 2;
  }
  const moves = [];
  for (let i = 0; i < paths.length; i += 2) moves.push([slash(paths[i]), slash(paths[i + 1])]);
  let result;
  try {
    const text = readFileSync(list, 'utf8');
    result =
      kind === 'asserts' ? assertsMoved(text, moves) : kind === 'placements' && isRecord(text) ? recordMoved(text, moves) : moved(text, kind, moves);
  } catch (e) {
    console.error(`${list}: ${e.message}: nothing written`);
    return 1;
  }
  writeFileSync(list, result.text);
  console.log(`${list}: ${result.changed} lines moved`);
  return 0;
}

/** split: the clone list's pairs of a split file and the files its code went to, at the report's measure, written back;
 * nothing written where the report cannot be read. Its exit code. */
function split(kind, [report, list, ...files]) {
  if (kind !== 'clones' || !report || !list || files.length < 2) {
    console.error('split clones <report> <list> <from> <to> [<to>...]');
    return 2;
  }
  const { counts, failures } = clonesFound(readFileSync(report, 'utf8'));
  if (failures.length) {
    console.error(`${failures.join('\n')}\n${list}: nothing written`);
    return 1;
  }
  const result = splitClones(readFileSync(list, 'utf8'), counts, files.map(slash));
  writeFileSync(list, result.text);
  console.log(`${list}: ${result.changed} lines written at jscpd's measure`);
  return 0;
}

/** clonesFound's counts with each pair's files at their moved paths (`moves` as moved's), pairs that come to be one summed. */
export function movedCounts(counts, moves) {
  const anew = anewFor(moves, false);
  const out = new Map();
  for (const [k, n] of counts) add(out, k.split(TAB).map(anew).sort().join(TAB), n);
  return out;
}

/** merge: the clone list after a merge from a line with no list of its own, written back, the pairs it could not bring named;
 * nothing written where a report cannot be read. Its exit code: the check judges what is still over. */
function merge(kind, [report, list, theirsReport, forkReport, ...paths]) {
  if (kind !== 'clones' || !report || !list || !theirsReport || !forkReport || paths.length % 2) {
    console.error("merge clones <report> <list> <merged-in line's report> <fork's report> [<from> <to>...]");
    return 2;
  }
  const [now, theirs, fork] = [report, theirsReport, forkReport].map((r) => clonesFound(readFileSync(r, 'utf8')));
  const failures = [now, theirs, fork].flatMap((r) => r.failures);
  if (failures.length) {
    console.error(`${failures.join('\n')}\n${list}: nothing written`);
    return 1;
  }
  const moves = [];
  for (let i = 0; i < paths.length; i += 2) moves.push([slash(paths[i]), slash(paths[i + 1])]);
  const at = (counts) => movedCounts(counts, moves);
  const result = mergedClones(readFileSync(list, 'utf8'), now.counts, at(theirs.counts), at(fork.counts));
  writeFileSync(list, result.text);
  console.log(`${list}: ${result.changed} lines brought by the merge`);
  for (const [k, n, brought] of result.over) console.log(`not brought: ${k} ${n}, brought ${brought}`);
  return 0;
}

/** total: jscpd's duplicated lines on the base and on the moved tree, both said, with how many more or fewer; its exit code, 1
 * only where a report cannot be read. */
function total(kind, [base, moved, ...more]) {
  if (kind !== 'clones' || !base || !moved || more.length) {
    console.error(USAGE);
    return 2;
  }
  const lines = (path) => {
    const n = existsSync(path) ? json(readFileSync(path, 'utf8'))?.statistics?.total?.duplicatedLines : undefined;
    if (!Number.isInteger(n)) throw new Error(`${path}: no jscpd report with its total of duplicated lines`);
    return n;
  };
  let was;
  let now;
  try {
    [was, now] = [lines(base), lines(moved)];
  } catch (e) {
    console.error(e.message);
    return 1;
  }
  console.log(`clones total: base ${was}, moved ${now} duplicated lines (${now >= was ? '+' : ''}${now - was})`);
  return 0;
}

/** A clone's text as copies compares it: use statements dropped, each path cut to its last segment, whitespace collapsed. */
export function plainText(text) {
  return text
    .replace(/^\s*(?:pub(?:\([^)]*\))?\s+)?use\s[^;]*;/gm, '')
    .replace(/(?:\b\w+\s*::\s*)+/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** How many times `part` is in `text`, none overlapping. */
const times = (text, part) => {
  let n = 0;
  for (let at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + part.length)) n += 1;
  return n;
};

/** The copies a move made, by its clones (`report`, jscpd's of the moved tree) against the files their code came from
 * (`summary`, the mover's; `moved\t<from>\t<to>`, workspace paths under `prefix`): each clone judged, copied, or listed
 * unjudged ([`plainText`]; the header's rules). */
export function copiesMade(report, summary, prefix, read) {
  const from = new Map();
  for (const line of summary.split('\n')) {
    const [kind, a, b] = line.split(TAB);
    if (kind === 'moved' && a && b) from.set(prefix + b, [...(from.get(prefix + b) ?? []), prefix + a]);
  }
  const plain = new Map();
  const textOf = (side, path) => {
    const key = `${side}\0${path}`;
    if (!plain.has(key)) {
      const t = read(side, path);
      plain.set(key, t === undefined ? undefined : plainText(t));
    }
    return plain.get(key);
  };
  const origins = (path) => {
    const host = path.endsWith('_tests.rs') ? `${path.slice(0, -'_tests.rs'.length)}.rs` : undefined;
    const came = [...(from.get(path) ?? []), ...((host && from.get(host)) ?? [])];
    if (came.length) return textOf('base', path) === undefined ? came : [...came, path];
    return textOf('base', path) === undefined ? undefined : [path];
  };
  const out = { judged: 0, copied: [], unjudged: [], noOrigin: new Set() };
  const seen = new Set();
  for (const d of report.duplicates ?? []) {
    const text = plainText(d.fragment ?? '');
    const files = [...new Set([slash(d.firstFile.name), slash(d.secondFile.name)])].sort();
    const key = `${text}\0${files.join(TAB)}`;
    if (!text || seen.has(key)) continue;
    seen.add(key);
    const each = files.map(origins);
    files.forEach((f, i) => each[i] || out.noOrigin.add(f));
    if (each.some((o) => !o)) continue;
    const before = [...new Set(each.flat())].reduce((n, f) => n + times(textOf('base', f) ?? '', text), 0);
    const after = files.reduce((n, f) => n + times(textOf('moved', f) ?? '', text), 0);
    if (!before) out.unjudged.push(files);
    else if (after > before) out.copied.push({ files, before, after });
    else out.judged += 1;
  }
  out.judged += out.copied.length;
  return out;
}

/** copies: the move's copies said and failed; the unjudged and origin-less listed. Its exit code. */
function copies(kind, [report, summary, prefix, base, moved, ...more]) {
  if (kind !== 'clones' || !report || !summary || prefix === undefined || !base || !moved || more.length) {
    console.error(USAGE);
    return 2;
  }
  const roots = { base, moved };
  const read = (side, path) => {
    const at = join(roots[side], path);
    return existsSync(at) ? readFileSync(at, 'utf8') : undefined;
  };
  let found;
  try {
    const r = json(readFileSync(report, 'utf8'));
    if (!Array.isArray(r?.duplicates)) throw new Error(`${report}: no jscpd report`);
    found = copiesMade(r, readFileSync(summary, 'utf8'), prefix, read);
  } catch (e) {
    console.error(e.message);
    return 1;
  }
  for (const c of found.copied) console.log(`copied: ${c.before} before, ${c.after} after: ${c.files.join(' ')}`);
  for (const files of found.unjudged) console.log(`unjudged (its text is in none of the base's origins): ${files.join(' ')}`);
  for (const f of [...found.noOrigin].sort()) console.log(`no origin: ${f}`);
  console.log(`clones copies: ${found.judged} judged, ${found.copied.length} copied, ${found.unjudged.length} unjudged, ${found.noOrigin.size} files with no origin`);
  return found.copied.length ? 1 : 0;
}

function main() {
  const [mode, kind, ...rest] = process.argv.slice(2);
  if (mode === 'total') return total(kind, rest);
  if (mode === 'copies') return copies(kind, rest);
  if (mode === 'move') return move(kind, rest);
  if (mode === 'split') return split(kind, rest);
  if (mode === 'merge') return merge(kind, rest);
  const list = rest.pop();
  const names = REPORTS[kind] ?? ['<report>'];
  if (!['check', 'start', 'shrink'].includes(mode) || !READERS[kind] || !list || rest.length !== names.length) {
    console.error(USAGE);
    return 2;
  }
  const { counts, failures } = READERS[kind](...rest.map((report) => readFileSync(report, 'utf8')));
  if (failures.length) {
    console.error(failures.join('\n'));
    return 1;
  }
  return ratchet(mode, counts, list, HEADERS[kind].split('\n'), `node scripts/gate/lists.mjs shrink ${kind} ${names.join(' ')} ${list}`, kind);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
