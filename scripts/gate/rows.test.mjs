// The upgrade rehearsal's counts (rows.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { changed, cleared, entriesOf, jsonIn, lost, notJudged, problemsOf, renamesOf, rulesOf, storesIn, verdictOf } from './rows.mjs';
import { fieldsOf } from './scrub.mjs';

const BEFORE = { userdata: { version: 3, tables: { plays: 10, annotation: 4 } }, journal: { version: 1, tables: { jobs: 2 } } };

test('the first start loses no row and no table', () => {
  assert.deepEqual(lost(BEFORE, { userdata: { version: 5, tables: { plays: 10, annotation: 5, added: 1 } }, journal: { version: 1, tables: { jobs: 2 } } }), []);
  assert.deepEqual(lost(BEFORE, { userdata: { version: 5, tables: { plays: 9 } }, journal: { version: 1, tables: { jobs: 2 } } }), [
    'userdata.plays: 10 rows, 9 after',
    'userdata.annotation: 4 rows, gone after',
  ]);
  assert.deepEqual(lost(BEFORE, { userdata: BEFORE.userdata }), ['journal: a store, gone after']);
});

test('the second start changes no count and no step, but in runtime tables', () => {
  const first = { userdata: { version: 5, tables: { plays: 10 } }, diagnostics: { version: 1, tables: { events: 3 } } };
  assert.deepEqual(changed(first, first, []), []);
  const second = { userdata: { version: 6, tables: { plays: 11 } }, diagnostics: { version: 1, tables: { events: 9 } } };
  assert.deepEqual(changed(first, second, ['diagnostics:*']), ['userdata: step 5, then 6', 'userdata.plays: 10 rows, then 11']);
  assert.deepEqual(changed(first, second, ['diagnostics:*', 'userdata:plays']), ['userdata: step 5, then 6']);
});

// The audit of 2026-12-10 (I9): the count read only the folder's top level, an empty copy passed, a rename failed.
test("a data folder's stores are its SQLite files at any depth, by their path inside it", () => {
  const folder = mkdtempSync(join(tmpdir(), 'rows-'));
  try {
    mkdirSync(join(folder, 'users', 'u1'), { recursive: true });
    for (const name of ['journal.sqlite', 'players.json', join('users', 'u1', 'crates.sqlite'), join('users', 'u1', 'crates.json')]) {
      writeFileSync(join(folder, name), '');
    }
    assert.deepEqual(storesIn(folder), ['journal', 'users/u1/crates']);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test('a copy with no store, or no row in any, is a finding: the copy is not the data', () => {
  const none = ['before: no row in any store (is GATE_REHEARSAL_COPY the data folder?)'];
  assert.deepEqual(problemsOf({}, {}, {}, [], {}), none);
  const empty = { userdata: { version: 3, tables: { plays: 0 } } };
  assert.deepEqual(problemsOf(empty, empty, empty, [], {}), none);
  assert.deepEqual(problemsOf(BEFORE, BEFORE, BEFORE, [], {}), []);
});

test('a table renamed is looked for by its new name', () => {
  const renames = renamesOf(['# a comment', '', 'userdata.annotation userdata.marks', 'journal.jobs runs.jobs', ''].join('\n'));
  assert.deepEqual(renames, { 'userdata.annotation': 'userdata.marks', 'journal.jobs': 'runs.jobs' });
  const after = { userdata: { version: 5, tables: { plays: 10, marks: 4 } }, journal: { version: 2, tables: {} }, runs: { version: 1, tables: { jobs: 1 } } };
  assert.deepEqual(lost(BEFORE, after, renames), ['journal.jobs: 2 rows, 1 after as runs.jobs']);
  assert.deepEqual(lost(BEFORE, after, {}), ['userdata.annotation: 4 rows, gone after', 'journal.jobs: 2 rows, gone after']);
});

test('the rename list starts empty', () => {
  assert.deepEqual(renamesOf(readFileSync(new URL('./rows-renames.txt', import.meta.url), 'utf8')), {});
});

// The audit of 2026-12-10 (I9), its second half: the JSON files' state was not counted, so a step losing it passed.
const FIELDS = fieldsOf(
  ['file crates.json json', 'file users/*/crates.json json', 'file queues.json json', 'file ldap.json drop', 'folder beats keep']
    .concat(['map crates.json favourites keep', 'map queues.json . player'])
    .join('\n'),
);

test("a data folder's JSON state is the files the fields list calls json, at any depth", () => {
  const folder = mkdtempSync(join(tmpdir(), 'rows-'));
  try {
    mkdirSync(join(folder, 'users', 'u1'), { recursive: true });
    mkdirSync(join(folder, 'beats'));
    for (const name of ['crates.json', 'ldap.json', 'journal.sqlite', join('users', 'u1', 'crates.json'), join('beats', 'one.json')]) {
      writeFileSync(join(folder, name), '');
    }
    assert.deepEqual(jsonIn(folder, FIELDS), ['crates.json', 'users/u1/crates.json']);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a JSON file's entries are its lists' items and its maps' keys, summed by their place", () => {
  const crates = {
    version: 4,
    crates: [
      { id: 1, conditions: [{ axis: 'genre' }, { axis: 'year' }] },
      { id: 2, conditions: [{ axis: 'genre' }] },
    ],
    favourites: { a1: 10, a2: 11, a3: 12 },
    excluded: [],
  };
  assert.deepEqual(entriesOf(crates, 'crates.json', FIELDS), { 'crates[]': 2, 'crates[]/conditions[]': 3, 'favourites/*': 3, 'excluded[]': 0 });
  const queues = { p1: { tracks: [1, 2] }, p2: { tracks: [3] } };
  assert.deepEqual(entriesOf(queues, 'queues.json', FIELDS), { '*': 2, '*/tracks[]': 3 });
  assert.deepEqual(entriesOf([{ name: 'a' }, { name: 'b' }], 'users.json', FIELDS), { '[]': 2 });
});

test('a JSON file losing an entry, or gone, is lost as a row is; its entries alone make no copy', () => {
  const crates = { version: null, tables: { 'crates[]': 2, 'favourites/*': 3 } };
  const before = { ...BEFORE, 'crates.json': crates };
  assert.deepEqual(lost(before, { ...BEFORE, 'crates.json': { version: null, tables: { 'crates[]': 2, 'favourites/*': 1 } } }), [
    'crates.json.favourites/*: 3 rows, 1 after',
  ]);
  assert.deepEqual(lost(before, BEFORE), ['crates.json: a store, gone after']);
  const only = { 'crates.json': crates };
  assert.deepEqual(problemsOf(only, only, only, [], {}), ['before: no row in any store (is GATE_REHEARSAL_COPY the data folder?)']);
});

test('a store moved whole into another is followed by its renames, each table without one still lost', () => {
  const before = { 'crates.json': { version: null, tables: { 'crates[]': 2, 'favourites/*': 3 } } };
  const after = { crates: { version: 1, tables: { crates: 2, favourites: 3 } } };
  const renames = renamesOf('crates.json.crates[] crates.crates\ncrates.json.favourites/* crates.favourites');
  assert.deepEqual(lost(before, after, renames), []);
  assert.deepEqual(lost(before, after, { 'crates.json.crates[]': 'crates.crates' }), ['crates.json.favourites/*: 3 rows, gone after']);
});

// The trial of 2026-12-25 on made data: a healthy start forgets jobs an hour old and, where no music is mounted, the links of
// a library whose folder is not there. Each has the narrowest rule that is true.
const RULES = 'table journal:jobs until finished\ntable catalogue:source_ids needs-folders\ntable diagnostics:* runtime';
const without = () => rulesOf(fieldsOf(RULES), false);
const withMusic = () => rulesOf(fieldsOf(RULES), true);
const check = (before, first, second, rules) => problemsOf(before, first, second, ['diagnostics:*'], {}, rules);
/** A journal: its jobs' ids, and which of them have not finished. */
const jobs = (all, open) => ({ journal: { version: 1, tables: { jobs: all.length }, open: { jobs: { all, open } } } });
/** A catalogue: its links by their folder, and the folders not there. */
const links = (byFolder, away) => ({
  catalogue: { version: 1, tables: { source_ids: Object.values(byFolder).reduce((a, b) => a + b, 0) }, folders: { source_ids: byFolder }, away },
});

test('the fields list says which table is judged by what', () => {
  assert.deepEqual(without(), { until: ['journal:jobs'], needsFolders: ['catalogue:source_ids'], owed: [], grows: [], folders: false });
  assert.throws(() => fieldsOf('table journal:jobs until'));
  assert.throws(() => fieldsOf('table journal:jobs rebuilt'));
});

test('a finished job may go, one not finished may not, at either start', () => {
  for (const rules of [without(), withMusic()]) {
    assert.deepEqual(check(jobs([1, 2, 3], [3]), jobs([3, 4], [4]), jobs([3, 4, 5], [5]), rules), []);
    assert.deepEqual(check(jobs([1, 2, 3], [2, 3]), jobs([3, 4], [4]), jobs([3, 5], [5]), rules), [
      'lost at the first start: journal.jobs: 1 of 2 rows not finished, gone after',
      'changed by the second start: journal.jobs: 1 of 1 rows not finished, gone after',
    ]);
  }
  const gone = { journal: { version: 1, tables: {}, open: {} } };
  assert.deepEqual(lost(jobs([1], []), gone, {}, without()), ['journal.jobs: 1 rows, gone after']);
});

test('without the music, links go only with a folder that is not there', () => {
  const before = links({ 0: 10, 1: 5, 2: 3 }, []);
  const parked = links({ 0: 10, 2: 3 }, ['1', '2']);
  assert.deepEqual(check(before, parked, parked, without()), []);
  assert.deepEqual(notJudged(before, parked, without()), ['catalogue.source_ids: 5 rows, 0 after, of a folder not there (1)']);
  // Another folder's gain does not hide a loss.
  const hidden = links({ 0: 8, 1: 7, 2: 3 }, ['2']);
  assert.deepEqual(check(before, hidden, hidden, without()), ['lost at the first start: catalogue.source_ids: 10 rows, 8 after, of a folder that is there (0)']);
  assert.deepEqual(notJudged(before, hidden, without()), []);
});

test('with the music, every link lost is a loss', () => {
  const before = links({ 0: 10, 1: 5 }, []);
  const parked = links({ 0: 10 }, ['1']);
  assert.deepEqual(check(before, parked, parked, withMusic()), ['lost at the first start: catalogue.source_ids: 15 rows, 10 after']);
  assert.deepEqual(notJudged(before, parked, withMusic()), []);
});

test("the check's last line says which rehearsal it was", () => {
  const first = { ...links({ 0: 10 }, ['1']), 'crates.json': { version: null, tables: { 'crates[]': 2 } } };
  const kept = 'every row kept (10 in 1 stores, 2 entries in 1 JSON files), the second start the same';
  assert.equal(verdictOf(first, [], [], withMusic()), `with the music folders: ${kept}`);
  assert.equal(verdictOf(first, [], ['catalogue.source_ids: 5 rows'], without()), `WITHOUT the music folders, not the whole proof: ${kept}, NOT JUDGED: catalogue.source_ids`);
  assert.equal(verdictOf(first, [], ['a.b: 1 row', 'a.b: 2 rows', 'c.d: 1 row'], withMusic()), `with the music folders: ${kept}, NOT JUDGED: a.b, c.d`);
  assert.equal(verdictOf(first, ['a', 'b'], [], withMusic()), 'with the music folders: 2 found');
  assert.equal(verdictOf(first, ['a'], [], without()), 'WITHOUT the music folders, not the whole proof: 1 found');
});

test('the rehearsal mounts the music read only, and tells the check so', () => {
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  const rehearsal = gate.slice(gate.indexOf('\nrehearsal() {'), gate.indexOf('\n}\n', gate.indexOf('\nrehearsal() {')));
  assert.match(rehearsal, /GATE_REHEARSAL_MUSIC/);
  assert.match(rehearsal, /music_mount=.*:ro/);
  assert.match(rehearsal, /rows\.mjs check .*"\$with"/);
});

// A queue (what the catalogue owes the change log): a row that goes is work done where the change log names it after the start.
const QUEUES = 'table catalogue:record_owed owed record al-\ntable catalogue:artist_owed owed artist ar-';
const queues = () => rulesOf(fieldsOf(QUEUES), true);
/** A catalogue owing these records, with a change log: its last rev, what it names at which rev, and how far it is pruned. */
const owing = (records, rev, items = {}, floor = 0) => ({
  catalogue: { version: 1, tables: { record_owed: records.length }, owed: { record_owed: records.map((n) => `al-${n}`) } },
  userdata: { version: 1, tables: { change_log: 9 }, log: { rev, items: { record: items }, floors: { record: floor } } },
});

test('a row owed may go once the change log names it after the start, and only then', () => {
  const before = owing([1, 2, 3], 50, { 'al-1': 40 });
  // 1 and 2 delivered at the start, 3 still owed, 4 owed anew.
  const healthy = owing([3, 4], 52, { 'al-1': 51, 'al-2': 52 });
  assert.deepEqual(check(before, healthy, healthy, queues()), []);
  // 1's only line in the log is from before the start, 2 has none.
  const lostOnes = owing([3], 50, { 'al-1': 40 });
  assert.deepEqual(check(before, lostOnes, lostOnes, queues()), ['lost at the first start: catalogue.record_owed: 2 of 3 rows gone, not in the change log since (al-1, al-2)']);
  assert.deepEqual(notJudged(before, lostOnes, queues()), []);
});

test("a queue's count may differ at the second start; the queue gone whole is a loss", () => {
  const before = owing([1], 50);
  assert.deepEqual(check(before, owing([1, 2], 50), owing([1, 2, 3], 50), queues()), []);
  const gone = owing([1], 50);
  gone.catalogue.tables = {};
  gone.catalogue.owed = {};
  assert.deepEqual(lost(before, gone, {}, queues()), ['catalogue.record_owed: 1 rows, gone after']);
});

test('a change log pruned past the start cannot answer: said, not judged', () => {
  const before = owing([1, 2], 50);
  const pruned = owing([], 900, { 'al-2': 880 }, 700);
  assert.deepEqual(check(before, pruned, pruned, queues()), []);
  assert.deepEqual(notJudged(before, pruned, queues()), ['catalogue.record_owed: 1 of 2 rows gone, the change log pruned since (al-1)']);
  // Pruned only up to before the start: it answers.
  const answers = owing([], 900, { 'al-2': 880 }, 50);
  assert.deepEqual(check(before, answers, answers, queues()), ['lost at the first start: catalogue.record_owed: 1 of 2 rows gone, not in the change log since (al-1)']);
});

test("the real list names the tables judged by a rule of their own", () => {
  const rules = rulesOf(fieldsOf(readFileSync(new URL('./scrub-fields.txt', import.meta.url), 'utf8')), true);
  assert.deepEqual(rules.until, ['journal:jobs']);
  assert.deepEqual(rules.needsFolders, ['catalogue:source_ids']);
  assert.deepEqual(rules.owed, ['catalogue:record_owed', 'catalogue:artist_owed']);
  assert.deepEqual(rules.grows, ['artist-info:artist_facts']);
});

test("what the outgoing version's start cleared is said by table, a queue's and a store's too", () => {
  const copied = { ...owing([1, 2, 3], 50), diagnostics: { version: 1, tables: { events: 102, held: 4 } } };
  const opened = { ...owing([3], 52, { 'al-1': 51, 'al-2': 52 }), diagnostics: { version: 1, tables: { events: 62, held: 5 } } };
  assert.deepEqual(cleared(copied, opened), ["the outgoing version's start cleared: catalogue.record_owed: 3 rows, 1 after", "the outgoing version's start cleared: diagnostics.events: 102 rows, 62 after"]);
  assert.deepEqual(cleared(copied, copied), ["the outgoing version's start cleared nothing"]);
});

test('a table filled in the background may grow at the second start, never shrink; at the first it loses nothing', () => {
  const rules = rulesOf(fieldsOf('table info:facts grows'), true);
  const facts = (n) => ({ info: { version: 1, tables: { facts: n, photos: 3 } } });
  assert.deepEqual(check(facts(5), facts(6), facts(7), rules), []);
  assert.deepEqual(check(facts(5), facts(6), facts(5), rules), ['changed by the second start: info.facts: 6 rows, then 5']);
  assert.deepEqual(check(facts(5), facts(4), facts(4), rules), ['lost at the first start: info.facts: 5 rows, 4 after']);
  // Another table's growth is a step run twice, as ever.
  const more = { info: { version: 1, tables: { facts: 6, photos: 4 } } };
  assert.deepEqual(check(facts(6), facts(6), more, rules), ['changed by the second start: info.photos: 3 rows, then 4']);
});
