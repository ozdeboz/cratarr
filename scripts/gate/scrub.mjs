// The rehearsal's copy of production's data (SRV-12; the owner, by question: the script in the repository, how the raw copy
// leaves the server each machine's own): a data folder read, never written, into a new folder outside any repository, its
// personal data replaced by the fields list beside it (scrub-fields.txt; the owner's fields, SRV-12). Replaced: account and
// directory names, listening history's times and devices, device and player names, folder and file paths, playlist and
// crate names. Dropped: passwords, keys and sessions. Kept: record and artist names and their MusicBrainz ids.
//
//   node scripts/gate/scrub.mjs <data folder> <new folder>
//
// Every column of every store, every file and folder, and every value of a JSON file must have a rule: one with none
// stops the copy before anything is written, all of them listed, so a field added later is never copied unread. A name
// becomes `<kind>-<ten hex>` under a key made for this copy and never kept, the same name the same everywhere, so what
// joins still joins; a path, each of its parts so, its extension kept. History's times keep their order and nothing else.
//
// The list's lines (`#` a comment):
//   column <[store:]table|*>.<column> <rule>   a store's column; the most named line wins
//   table <store>:<table|*> drop|runtime       its rows dropped; or left out of the rehearsal's second-start count
//   table <store>:<table> until <column>       the rehearsal judges its rows only until the column is set, by their id
//   table <store>:<table> owed <kind> <prefix> a queue: the rehearsal lets a row go that the change log names since, the
//                                              row's column <kind> behind <prefix> as the log's item
//   table <store>:<table> grows                filled in the background: the rehearsal's second start may add rows to it
//   table <store>:<table> needs-folders        a rehearsal without the music lets rows go whose `folder` is not there
//   file <glob> keep|drop|json                 a file of the folder, by its path in it (`*` one part of a name)
//   folder <glob> keep|drop|accounts           a folder: copied, left out, or one folder an account (its name one)
//   json <file glob> <path> <rule>             a JSON file's values at a path and under it (`.` the whole file)
//   map <file glob> <path> <rule>              an object at a path whose keys are data, their rule (`*` in paths under)
//   jsonkey <key> <rule>                       a key's rule in a column of JSON (the `json` rule); else a string
//                                              starting `/` a path, the rest kept
// Rules: keep, clear (text emptied), account, player, device, playlist, crate (a name), path, time (history's), json.

import { createHmac, randomBytes } from 'node:crypto';
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const NAMES = ['account', 'player', 'device', 'playlist', 'crate'];
const RULES = new Set(['keep', 'clear', 'path', 'time', 'json', ...NAMES]);

/** The fields list read. A rule it does not know stops it, as a line of another shape does. */
export function fieldsOf(text) {
  const fields = { columns: new Map(), tables: new Map(), files: [], folders: [], json: [], maps: [], keys: new Map() };
  const valueRule = (rule, line) => {
    if (!RULES.has(rule)) throw new Error(`no such rule: ${line}`);
    return rule;
  };
  for (const raw of text.split('\n')) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const w = line.split(/\s+/);
    if (w[0] === 'column' && w.length === 3) fields.columns.set(w[1], valueRule(w[2], line));
    else if (w[0] === 'table' && w.length === 3 && ['drop', 'runtime', 'grows'].includes(w[2])) fields.tables.set(w[1], w[2]);
    else if (w[0] === 'table' && w.length === 3 && w[2] === 'needs-folders') fields.tables.set(w[1], w[2]);
    else if (w[0] === 'table' && w.length === 5 && w[2] === 'owed') fields.tables.set(w[1], `owed ${w[3]} ${w[4]}`);
    else if (w[0] === 'table' && w.length === 4 && w[2] === 'until') fields.tables.set(w[1], `until ${w[3]}`);
    else if (w[0] === 'file' && w.length === 3 && ['keep', 'drop', 'json'].includes(w[2])) fields.files.push({ glob: w[1], rule: w[2] });
    else if (w[0] === 'folder' && w.length === 3 && ['keep', 'drop', 'accounts'].includes(w[2])) fields.folders.push({ glob: w[1], rule: w[2] });
    else if (w[0] === 'json' && w.length === 4) fields.json.push({ file: w[1], path: w[2] === '.' ? '' : w[2], rule: valueRule(w[3], line) });
    else if (w[0] === 'map' && w.length === 4) fields.maps.push({ file: w[1], path: w[2] === '.' ? '' : w[2], rule: valueRule(w[3], line) });
    else if (w[0] === 'jsonkey' && w.length === 3) fields.keys.set(w[1], valueRule(w[2], line));
    else throw new Error(`not a fields line: ${line}`);
  }
  return fields;
}

/** A column's rule: its store and table named, then its table, then any table's; none when the list has no line. */
export function ruleOf(fields, store, table, column) {
  for (const key of [`${store}:${table}.${column}`, `${table}.${column}`, `*.${column}`]) {
    if (fields.columns.has(key)) return fields.columns.get(key);
  }
  return undefined;
}

/** Whether a glob (`*` any run of characters but `/`) names the whole of a path. */
export function matches(glob, path) {
  const parts = glob.split('*').map((p) => p.replace(/[.+?^${}()|[\]\\]/g, '\\$&'));
  return new RegExp(`^${parts.join('[^/]*')}$`).test(path);
}

const hex = (secret, kind, value) => createHmac('sha256', secret).update(`${kind}:${value}`).digest('hex').slice(0, 10);

/** A name as `<kind>-<ten hex>`; nothing and empty text as they are. */
export function pseudonym(secret, kind, value) {
  if (value === null || value === undefined || value === '') return value;
  return `${kind}-${hex(secret, kind, String(value))}`;
}

/** A path, each part named so, its extension kept, its slashes where they were; a value not text as it is. */
export function pathOf(secret, value) {
  if (typeof value !== 'string') return value;
  return value
    .split('/')
    .map((part) => {
      if (part === '' || part === '.' || part === '..') return part;
      const ext = part.match(/\.[A-Za-z0-9]{1,5}$/);
      return `p-${hex(secret, 'path', part)}${ext ? ext[0] : ''}`;
    })
    .join('/');
}

const BASE = Date.UTC(2001, 0, 1);
const STEP = 10 * 60 * 1000;
const SQL_TIME = /^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/;

/** A time's milliseconds, by its form: seconds or milliseconds since 1970 (a number past 10^11 is milliseconds), ISO
 *  text, or SQLite's `YYYY-MM-DD HH:MM:SS` (UTC). None for anything else. */
function msOf(value) {
  if (typeof value === 'number' && Number.isFinite(value)) return value > 1e11 ? value : value * 1000;
  if (typeof value !== 'string') return undefined;
  const ms = Date.parse(SQL_TIME.test(value) ? `${value.replace(' ', 'T')}Z` : value);
  return Number.isNaN(ms) ? undefined : ms;
}

function inForm(original, ms) {
  if (typeof original === 'number') return original > 1e11 ? ms : Math.floor(ms / 1000);
  const iso = new Date(ms).toISOString();
  if (SQL_TIME.test(original)) return iso.slice(0, 19).replace('T', ' ');
  return /\.\d+/.test(original) ? iso : iso.replace(/\.\d+Z$/, 'Z');
}

/** History's times, every value of every such column at once: each the n-th distinct moment becomes ten minutes after
 *  the (n-1)-th from the start of 2001, in its own form. Their order is kept, between columns and stores too; their
 *  moments, gaps and days are not. A value that is no time is left out (kept). */
export function historyTimes(values) {
  const known = values.filter((v) => msOf(v) !== undefined);
  const moments = [...new Set(known.map(msOf))].sort((a, b) => a - b);
  const rank = new Map(moments.map((ms, i) => [ms, BASE + i * STEP]));
  return new Map(known.map((v) => [v, inForm(v, rank.get(msOf(v)))]));
}

/** A column of JSON: a key's rule from the list's jsonkey lines, else a string starting `/` a path; the rest kept. Text
 *  that is no JSON is a path when it starts `/`, else kept. */
function columnJson(secret, fields, text) {
  if (typeof text !== 'string') return text;
  let value;
  try {
    value = JSON.parse(text);
  } catch {
    return text.startsWith('/') ? pathOf(secret, text) : text;
  }
  const walk = (v, rule) => {
    if (Array.isArray(v)) return v.map((x) => walk(x, rule));
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x, fields.keys.get(k) ?? rule)]));
    if (rule) return scrubValue(secret, fields, rule, v, new Map());
    return typeof v === 'string' && v.startsWith('/') ? pathOf(secret, v) : v;
  };
  return JSON.stringify(walk(value, undefined));
}

/** A value by its rule. `time` takes history's times from historyTimes(). */
export function scrubValue(secret, fields, rule, value, times) {
  if (rule === 'keep') return value;
  if (rule === 'clear') return typeof value === 'string' ? '' : value;
  if (rule === 'time') return times.has(value) ? times.get(value) : value;
  if (rule === 'path') return pathOf(secret, value);
  if (rule === 'json') return columnJson(secret, fields, value);
  if (NAMES.includes(rule)) return pseudonym(secret, rule, value);
  throw new Error(`no such rule: ${rule}`);
}

const under = (prefix, path) => prefix === '' || path === prefix || path.startsWith(`${prefix}.`) || path.startsWith(`${prefix}[]`);
const join2 = (path, key) => (path ? `${path}.${key}` : key);

/** A JSON file's value scrubbed: each value by the longest json line over its path, a map's keys by its map line (the
 *  paths under it with `*` for the key). A value no line is over is kept and its path listed as unknown. */
export function scrubJson(secret, fields, file, value) {
  const unknown = new Set();
  const lines = fields.json.filter((l) => matches(l.file, file));
  const maps = new Map(fields.maps.filter((m) => matches(m.file, file)).map((m) => [m.path, m.rule]));
  const walk = (v, path) => {
    if (Array.isArray(v)) return v.map((x) => walk(x, `${path}[]`));
    if (v && typeof v === 'object') {
      const map = maps.get(path);
      return Object.fromEntries(
        Object.entries(v).map(([k, x]) =>
          map ? [scrubValue(secret, fields, map, k, new Map()), walk(x, join2(path, '*'))] : [k, walk(x, join2(path, k))],
        ),
      );
    }
    const line = lines.filter((l) => under(l.path, path)).sort((a, b) => b.path.length - a.path.length)[0];
    if (!line) {
      unknown.add(path);
      return v;
    }
    return scrubValue(secret, fields, line.rule, v, new Map());
  };
  return { value: walk(value, ''), unknown: [...unknown] };
}

// The run: everything classified first, read-only, then written.

const quoted = (name) => `"${String(name).replace(/"/g, '""')}"`;

/** A store's own tables, with their columns: SQLite's and a virtual table's (its search index, rebuilt from the rest)
 *  left out, with the tables that hold it. */
export function tablesOf(db) {
  const all = db.prepare("SELECT name, sql FROM sqlite_master WHERE type = 'table'").all();
  const virtual = all.filter((t) => /^CREATE VIRTUAL TABLE/i.test(t.sql ?? '')).map((t) => t.name);
  return all
    .map((t) => t.name)
    .filter((name) => !name.startsWith('sqlite_') && !virtual.some((v) => name === v || name.startsWith(`${v}_`)))
    .map((name) => ({ name, columns: db.prepare(`PRAGMA table_info(${quoted(name)})`).all().map((c) => c.name) }));
}

function insideRepository(path) {
  for (let p = resolve(path); ; p = dirname(p)) {
    if (existsSync(join(p, '.git'))) return true;
    if (dirname(p) === p) return false;
  }
}

async function main(from, to) {
  const { DatabaseSync } = await import('node:sqlite');
  const fields = fieldsOf(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'scrub-fields.txt'), 'utf8'));
  if (!from || !to) throw new Error('usage: node scripts/gate/scrub.mjs <data folder> <new folder>');
  if (existsSync(to)) throw new Error(`${to} is there already: the copy goes into a new folder`);
  if (insideRepository(to)) throw new Error(`${to} is inside a repository: a copy of production's data never is`);

  const unknown = [];
  const stores = [];
  const files = [];
  const folders = [];
  const fileRule = (rel) => fields.files.find((f) => matches(f.glob, rel))?.rule;
  const jsonOf = (rel) => JSON.parse(readFileSync(join(from, rel), 'utf8'));
  const classifyFile = (rel) => {
    if (statSync(join(from, rel)).isDirectory()) return unknown.push(`folder ${rel}`);
    const rule = fileRule(rel);
    if (!rule) return unknown.push(`file ${rel}`);
    if (rule === 'json') for (const p of scrubJson('', fields, rel, jsonOf(rel)).unknown) unknown.push(`json ${rel} ${p || '.'}`);
    files.push({ rel, rule });
  };
  for (const name of readdirSync(from).sort()) {
    if (statSync(join(from, name)).isDirectory()) {
      const rule = fields.folders.find((f) => matches(f.glob, name))?.rule;
      if (!rule) unknown.push(`folder ${name}`);
      else folders.push({ name, rule });
      if (rule === 'accounts') {
        for (const account of readdirSync(join(from, name))) {
          for (const file of readdirSync(join(from, name, account))) classifyFile(`${name}/${account}/${file}`);
        }
      }
    } else if (name.endsWith('.sqlite')) {
      const store = name.slice(0, -'.sqlite'.length);
      const db = new DatabaseSync(join(from, name), { readOnly: true });
      const tables = tablesOf(db);
      db.close();
      for (const t of tables) {
        if (fields.tables.get(`${store}:${t.name}`) === 'drop') continue;
        for (const c of t.columns) if (!ruleOf(fields, store, t.name, c)) unknown.push(`column ${store}:${t.name}.${c}`);
      }
      stores.push({ name, store, tables });
    } else if (!/\.sqlite-(wal|shm)$/.test(name)) {
      classifyFile(name);
    }
  }
  if (unknown.length) {
    for (const u of unknown) console.log(`no rule: ${u}`);
    console.log(`${unknown.length} with no rule in scrub-fields.txt: nothing was copied`);
    process.exitCode = 1;
    return;
  }

  mkdirSync(to, { recursive: true });
  const secret = randomBytes(32);
  for (const s of stores) {
    const db = new DatabaseSync(join(from, s.name), { readOnly: true });
    db.exec(`VACUUM INTO '${join(resolve(to), s.name).replace(/'/g, "''")}'`);
    db.close();
  }
  const columnsWith = (s, wanted) =>
    s.tables.flatMap((t) => t.columns.filter((c) => wanted(ruleOf(fields, s.store, t.name, c))).map((c) => ({ table: t.name, column: c })));
  const moments = [];
  for (const s of stores) {
    const db = new DatabaseSync(join(to, s.name));
    for (const { table, column } of columnsWith(s, (r) => r === 'time')) {
      for (const row of db.prepare(`SELECT DISTINCT ${quoted(column)} AS v FROM ${quoted(table)}`).all()) moments.push(row.v);
    }
    db.close();
  }
  const times = historyTimes(moments);
  for (const s of stores) {
    const db = new DatabaseSync(join(to, s.name));
    db.exec('PRAGMA foreign_keys = OFF');
    // A trigger fired by the rewrite would write rows the copy never had: each is taken off and put back as it was.
    const triggers = db.prepare("SELECT name, sql FROM sqlite_master WHERE type = 'trigger'").all();
    for (const t of triggers) db.exec(`DROP TRIGGER ${quoted(t.name)}`);
    db.function('scrub', { deterministic: true }, (rule, value) => scrubValue(secret, fields, rule, value, times));
    db.exec('BEGIN');
    for (const t of s.tables) {
      if (fields.tables.get(`${s.store}:${t.name}`) === 'drop') {
        db.exec(`DELETE FROM ${quoted(t.name)}`);
        continue;
      }
      for (const c of t.columns) {
        const rule = ruleOf(fields, s.store, t.name, c);
        if (rule !== 'keep') db.prepare(`UPDATE ${quoted(t.name)} SET ${quoted(c)} = scrub(?, ${quoted(c)})`).run(rule);
      }
    }
    db.exec('COMMIT');
    for (const t of triggers) db.exec(t.sql);
    db.exec('VACUUM');
    db.close();
    console.log(`${s.name}: ${s.tables.length} tables`);
  }
  for (const f of folders) {
    if (f.rule === 'keep') cpSync(join(from, f.name), join(to, f.name), { recursive: true });
    if (f.rule === 'accounts') mkdirSync(join(to, f.name));
  }
  for (const f of files) {
    if (f.rule === 'drop') continue;
    const parts = f.rel.split('/');
    const out = parts.length === 3 ? join(to, parts[0], pseudonym(secret, 'account', parts[1]), parts[2]) : join(to, f.rel);
    mkdirSync(dirname(out), { recursive: true });
    if (f.rule === 'keep') copyFileSync(join(from, f.rel), out);
    else writeFileSync(out, `${JSON.stringify(scrubJson(secret, fields, f.rel, jsonOf(f.rel)).value, null, 2)}\n`);
  }
  console.log(`copied into ${to}: ${stores.length} stores, ${files.filter((f) => f.rule !== 'drop').length} files, ${folders.filter((f) => f.rule !== 'drop').length} folders`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  main(process.argv[2], process.argv[3]).catch((e) => {
    console.error(e.message);
    process.exitCode = 1;
  });
}
