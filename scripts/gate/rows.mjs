// The upgrade rehearsal's answer (SRV-12): each store's tables counted on the copy before the candidate starts, after its
// first start and after its second. After the first, no table has fewer rows and none is gone ("every play, star and setting
// is as it was"); the second changes no count and no store's step ("a step run twice"), but in tables the fields list
// marks runtime (its logs). Stores are the data folder's SQLite files at any depth; a copy with no row in any is no
// rehearsal; a table renamed (rows-renames.txt beside this file) is looked for by its new name. The JSON files that hold
// state (the fields list's `json` files) are stores too: a list's items and a map's keys are their rows. A plain value lost
// or changed is not seen, as a column's is not.
//
// Four rules of the fields list judge one table each otherwise than by its count alone: `until <column>`, rows that may go once
// the column is set (a finished job), the others still there by their id; `owed`, a queue for the change log, whose rows may
// go once the log names them at a rev of after the start (a log pruned past the start cannot say: not judged), its count
// free at the second start; `grows`, filled in the background, so the second start may add to it; `needs-folders`, rows of a
// music folder (a source's links), which may go where the rehearsal ran without the music and their folder is not there,
// printed as not judged. With the music (`music` as the check's last argument) that rule does nothing: every loss is one.
// The last line says which of the two ran and names what was not judged; only the one with the music is the whole proof.
//
//   node scripts/gate/rows.mjs count <data folder> <counts.json> <fields list>
//   node scripts/gate/rows.mjs cleared <copied.json> <before.json>     what the outgoing version's own start took, by table
//   node scripts/gate/rows.mjs check <before.json> <first.json> <second.json> <fields list> [music]

import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { fieldsOf, matches, tablesOf } from './scrub.mjs';

/** The rename list's pairs (`<store>.<table> <store>.<table>`, before then after; `#` a comment): old → new. */
export function renamesOf(text) {
  const pairs = text
    .split('\n')
    .map((l) => l.replace(/#.*$/, '').trim())
    .filter(Boolean)
    .map((l) => l.split(/\s+/));
  return Object.fromEntries(pairs);
}

/** The change log's kinds a queue of the catalogue is for (`record_owed`, `artist_owed`). */
const QUEUE_KINDS = ['record', 'artist'];

/** A `<store>.<table>` name's two parts: the table is after the last dot (a store's path may hold dots, a table's not). */
const split = (name) => [name.slice(0, name.lastIndexOf('.')), name.slice(name.lastIndexOf('.') + 1)];

/** An `until` table's rows not finished before and gone after, looked for by their id: a start may end a row, never lose it. */
function unfinishedGone(before, after, name) {
  const [store, table] = name.split(':');
  const [was, now] = [before[store]?.open?.[table], after[store]?.open?.[table]];
  if (!was || !now) return [];
  const left = new Set(now.all);
  const gone = was.open.filter((id) => !left.has(id));
  return gone.length ? [`${store}.${table}: ${gone.length} of ${was.open.length} rows not finished, gone after`] : [];
}

/** A `needs-folders` table's losses folder by folder, so one's gain hides no other's loss: whether the folder is there. */
function byFolder(before, after, name) {
  const [store, table] = name.split(':');
  const [was, now] = [before[store]?.folders?.[table] ?? {}, after[store]?.folders?.[table] ?? {}];
  const away = new Set(after[store]?.away ?? []);
  return Object.entries(was)
    .filter(([folder, n]) => (now[folder] ?? 0) < n)
    .map(([folder, n]) => ({ there: !away.has(folder), said: `${store}.${table}: ${n} rows, ${now[folder] ?? 0} after, of a folder`, folder }));
}

/** An `owed` queue's rows gone that the change log does not name since the start, by their items: lost, or, where the log is
 *  pruned past the start, unknown. */
function undelivered(before, after, name) {
  const [store, table] = name.split(':');
  const [was, now] = [before[store]?.owed?.[table], after[store]?.owed?.[table]];
  if (!was || !now) return { lost: [], unknown: [] };
  const kind = QUEUE_KINDS.find((k) => table.startsWith(`${k}_`));
  const [from, log] = [before.userdata.log.rev, after.userdata.log];
  const left = new Set(now);
  const gone = was.filter((item) => !left.has(item) && !((log.items[kind]?.[item] ?? 0) > from));
  if (!gone.length) return { lost: [], unknown: [] };
  const said = (why) => [`${store}.${table}: ${gone.length} of ${was.length} rows gone, ${why} (${gone.slice(0, 10).join(', ')})`];
  const pruned = (log.floors[kind] ?? 0) > from;
  return pruned ? { lost: [], unknown: said('the change log pruned since') } : { lost: said('not in the change log since'), unknown: [] };
}

/** The fields list's rules for single tables, and whether the music folders were there. */
export function rulesOf(fields, folders) {
  const named = (is) => [...fields.tables].filter(([, rule]) => is(rule)).map(([name]) => name);
  return { until: named((r) => r.startsWith('until ')), needsFolders: named((r) => r === 'needs-folders'), owed: named((r) => r.startsWith('owed ')), grows: named((r) => r === 'grows'), folders };
}

const NO_RULES = { until: [], needsFolders: [], owed: [], grows: [], folders: true };

/** What the first start lost: a store or a table gone, a table with fewer rows; a table renamed is looked for by its new
 *  name, in a store gone too. */
export function lost(before, after, renames = {}, rules = NO_RULES) {
  const found = rules.until.flatMap((name) => unfinishedGone(before, after, name));
  found.push(...rules.owed.flatMap((name) => undelivered(before, after, name).lost));
  const folders = rules.folders ? [] : rules.needsFolders;
  for (const name of folders) {
    for (const l of byFolder(before, after, name)) if (l.there) found.push(`${l.said} that is there (${l.folder})`);
  }
  // Judged above; gone whole, each is still a loss below.
  const aside = new Set([...rules.until, ...rules.owed, ...folders]);
  for (const [store, b] of Object.entries(before)) {
    const a = after[store];
    const moved = Object.keys(b.tables).some((table) => renames[`${store}.${table}`]);
    if (!a && !moved) {
      found.push(`${store}: a store, gone after`);
      continue;
    }
    for (const [table, n] of Object.entries(b.tables)) {
      const renamed = renames[`${store}.${table}`];
      const [to, as] = renamed ? split(renamed) : [store, table];
      const now = after[to]?.tables[as];
      const named = renamed ? ` as ${renamed}` : '';
      if (now === undefined) found.push(`${store}.${table}: ${n} rows, gone after${named}`);
      else if (now < n && !aside.has(`${store}:${table}`)) found.push(`${store}.${table}: ${n} rows, ${now} after${named}`);
    }
  }
  return found;
}

/** What the second start changed: a store's step, a table's count, a store or a table come or gone; tables matched by a
 *  `runtime` glob (`<store>:<table>`) aside. */
export function changed(first, second, runtime, rules = NO_RULES) {
  const found = rules.until.flatMap((name) => unfinishedGone(first, second, name));
  const aside = (store, table) => [...runtime, ...rules.until, ...rules.owed].some((glob) => matches(glob, `${store}:${table}`));
  for (const store of [...new Set([...Object.keys(first), ...Object.keys(second)])].sort()) {
    const a = first[store];
    const b = second[store];
    if (!a || !b) {
      found.push(`${store}: a store, ${a ? 'gone' : 'come'} at the second start`);
      continue;
    }
    if (a.version !== b.version) found.push(`${store}: step ${a.version}, then ${b.version}`);
    for (const table of [...new Set([...Object.keys(a.tables), ...Object.keys(b.tables)])]) {
      if (aside(store, table)) continue;
      const [n, m] = [a.tables[table], b.tables[table]];
      if (n === m || (m > n && rules.grows.includes(`${store}:${table}`))) continue;
      found.push(`${store}.${table}: ${n ?? 'no'} rows, then ${m ?? 'none'}`);
    }
  }
  return found;
}

/** The stores in a data folder: its SQLite files by their path inside it (forward slashes), without `.sqlite`. */
export function storesIn(folder, inside = '') {
  return readdirSync(join(folder, inside), { withFileTypes: true })
    .flatMap((e) => {
      const at = inside ? `${inside}/${e.name}` : e.name;
      if (e.isDirectory()) return storesIn(folder, at);
      return e.isFile() && e.name.endsWith('.sqlite') ? [at.slice(0, -'.sqlite'.length)] : [];
    })
    .sort();
}

/** The data folder's JSON files that hold state: the fields list's `json` files, by their path inside it. */
export function jsonIn(folder, fields, inside = '') {
  return readdirSync(join(folder, inside), { withFileTypes: true })
    .flatMap((e) => {
      const at = inside ? `${inside}/${e.name}` : e.name;
      if (e.isDirectory()) return jsonIn(folder, fields, at);
      return e.isFile() && fields.files.find((f) => matches(f.glob, at))?.rule === 'json' ? [at] : [];
    })
    .sort();
}

/** A JSON file's entries, counted as a store's rows are: each list's items (`items[]`) and each map's keys (`favourites/*`;
 *  the fields list says which objects are maps), summed over the places of one name (`items[]/folders[]`). */
export function entriesOf(value, file, fields) {
  const maps = new Set(fields.maps.filter((m) => matches(m.file, file)).map((m) => m.path));
  const counts = {};
  // `path` as the fields list writes it, `name` as a table's: no dot in it, a `<store>.<table>` name is parted at its last.
  const walk = (v, path, name) => {
    if (!v || typeof v !== 'object') return;
    const list = Array.isArray(v);
    const map = !list && maps.has(path);
    const under = (key) => (path ? `${path}.${key}` : key);
    const inner = (key) => (name ? `${name}/${key}` : key);
    const own = list ? `${name}[]` : inner('*');
    if (list || map) counts[own] = (counts[own] ?? 0) + Object.keys(v).length;
    for (const [key, x] of Object.entries(v)) {
      if (list) walk(x, `${path}[]`, own);
      else if (map) walk(x, under('*'), own);
      else walk(x, under(key), inner(key));
    }
  };
  walk(value, '', '');
  return counts;
}

/** The rows of the counted stores, and apart from them the JSON files' entries (a JSON file has no step: its version is null). */
function totalsOf(counts) {
  const sum = (stores) => stores.reduce((n, s) => n + Object.values(s.tables).reduce((a, b) => a + b, 0), 0);
  const [files, stores] = [true, false].map((json) => Object.values(counts).filter((s) => (s.version === null) === json));
  return { rows: sum(stores), stores: stores.length, entries: sum(files), files: files.length };
}

/** What the outgoing version's own start took from the copy before the count, a line a table. */
export function cleared(copied, opened) {
  const gone = lost(copied, opened, {}, NO_RULES);
  return gone.length ? gone.map((g) => `the outgoing version's start cleared: ${g}`) : ["the outgoing version's start cleared nothing"];
}

/** What cannot be judged, printed and named in the last line: gone for want of its folder, or owed to a log pruned since. */
export function notJudged(before, after, rules) {
  const folders = rules.folders ? [] : rules.needsFolders;
  return [
    ...rules.owed.flatMap((name) => undelivered(before, after, name).unknown),
    ...folders.flatMap((name) => byFolder(before, after, name).filter((l) => !l.there).map((l) => `${l.said} not there (${l.folder})`)),
  ];
}

/** The check's last line: which rehearsal it was, then its answer. */
export function verdictOf(first, problems, unjudged, rules) {
  const ran = rules.folders ? 'with the music folders' : 'WITHOUT the music folders, not the whole proof';
  if (problems.length) return `${ran}: ${problems.length} found`;
  const n = totalsOf(first);
  const kept = `every row kept (${n.rows} in ${n.stores} stores, ${n.entries} entries in ${n.files} JSON files)`;
  const names = [...new Set(unjudged.map((u) => u.split(':')[0]))].join(', ');
  return `${ran}: ${kept}, the second start the same${names ? `, NOT JUDGED: ${names}` : ''}`;
}

/** The check's findings: what the first start lost and what the second changed. */
export function problemsOf(before, first, second, runtime, renames, rules = NO_RULES) {
  if (!totalsOf(before).rows) return ['before: no row in any store (is GATE_REHEARSAL_COPY the data folder?)'];
  return [
    ...lost(before, first, renames, rules).map((p) => `lost at the first start: ${p}`),
    ...changed(first, second, runtime, rules).map((p) => `changed by the second start: ${p}`),
  ];
}

/** What the rules need beside a store's counts: an `until` table's ids, all and those not finished; an `owed` queue's items, and
 *  the change log's last rev, what it names of the queues' kinds and how far each is pruned; a `needs-folders`
 *  table's rows by their folder's lasting id (`folders.home`: a folder not in use has a negative id until it is back), and
 *  the folders not there. */
function extrasOf(db, store, tables, fields) {
  const found = {};
  const quoted = (name) => `"${name.replace(/"/g, '""')}"`;
  for (const table of Object.keys(tables)) {
    const rule = fields.tables.get(`${store}:${table}`) ?? '';
    if (rule.startsWith('until ')) {
      const ids = (where) => db.prepare(`SELECT rowid AS id FROM ${quoted(table)} ${where} ORDER BY rowid`).all().map((r) => r.id);
      found.open = { ...found.open, [table]: { all: ids(''), open: ids(`WHERE ${quoted(rule.slice('until '.length))} IS NULL`) } };
    }
    if (rule.startsWith('owed ')) {
      const [, column, prefix] = rule.split(' ');
      const items = db.prepare(`SELECT ${quoted(column)} AS id FROM ${quoted(table)} ORDER BY 1`).all().map((r) => `${prefix}${r.id}`);
      found.owed = { ...found.owed, [table]: items };
    }
    if (rule === 'needs-folders') {
      const from = `FROM ${quoted(table)} t LEFT JOIN folders f ON f.id = t.folder`;
      const rows = db.prepare(`SELECT coalesce(f.home, t.folder) AS home, count(*) AS n ${from} GROUP BY 1`).all();
      found.folders = { ...found.folders, [table]: Object.fromEntries(rows.map((r) => [r.home, r.n])) };
      found.away = db.prepare('SELECT coalesce(home, id) AS home FROM folders WHERE id < 0').all().map((r) => String(r.home));
    }
  }
  if (tables.change_log !== undefined) {
    const one = (sql, ...of) => db.prepare(sql).get(...of)?.rev ?? 0;
    const all = one('SELECT max(rev) AS rev FROM change_log_floor');
    found.log = { rev: one("SELECT seq AS rev FROM sqlite_sequence WHERE name = 'change_log'"), items: {}, floors: {} };
    for (const kind of QUEUE_KINDS) {
      const rows = db.prepare('SELECT item, max(rev) AS rev FROM change_log WHERE kind = ? GROUP BY item').all(kind);
      found.log.items[kind] = Object.fromEntries(rows.map((r) => [r.item, r.rev]));
      // The records are pruned on their own; the other kinds with the whole log.
      const own = one('SELECT max(rev) AS rev FROM change_log_kind_floor WHERE kind = ?', kind);
      found.log.floors[kind] = kind === 'record' ? own : Math.max(all, own);
    }
  }
  return found;
}

async function count(folder, fields) {
  const { DatabaseSync } = await import('node:sqlite');
  const counts = {};
  for (const store of storesIn(folder)) {
    const db = new DatabaseSync(join(folder, `${store}.sqlite`), { readOnly: true });
    const tables = {};
    for (const t of tablesOf(db)) tables[t.name] = db.prepare(`SELECT count(*) AS n FROM "${t.name.replace(/"/g, '""')}"`).get().n;
    counts[store] = { version: db.prepare('PRAGMA user_version').get().user_version, tables, ...extrasOf(db, store, tables, fields) };
    db.close();
  }
  for (const file of jsonIn(folder, fields)) {
    counts[file] = { version: null, tables: entriesOf(JSON.parse(readFileSync(join(folder, file), 'utf8')), file, fields) };
  }
  return counts;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [how, ...args] = process.argv.slice(2);
  const json = (file) => JSON.parse(readFileSync(file, 'utf8'));
  if (how === 'count') {
    writeFileSync(args[1], `${JSON.stringify(await count(args[0], fieldsOf(readFileSync(args[2], 'utf8'))), null, 2)}\n`);
  } else if (how === 'cleared') {
    for (const c of cleared(...args.slice(0, 2).map(json))) console.log(c);
  } else if (how === 'check') {
    const [before, first, second] = args.slice(0, 3).map(json);
    const fields = fieldsOf(readFileSync(args[3], 'utf8'));
    const rules = rulesOf(fields, args[4] === 'music');
    const runtime = [...fields.tables].filter(([, r]) => r === 'runtime').map(([g]) => g);
    const renames = renamesOf(readFileSync(new URL('./rows-renames.txt', import.meta.url), 'utf8'));
    const problems = problemsOf(before, first, second, runtime, renames, rules);
    const unjudged = notJudged(before, first, rules);
    for (const p of problems) console.log(p);
    for (const u of unjudged) console.log(`not judged: ${u}`);
    console.log(verdictOf(first, problems, unjudged, rules));
    process.exitCode = problems.length ? 1 : 0;
  } else {
    console.error('usage: rows.mjs count <data folder> <counts.json> <fields list> | cleared <copied> <opened> | check <before> <first> <second> <fields list> [music]');
    process.exitCode = 1;
  }
}
