// The gate's shrinking lists (lists.mjs), by hand vectors in each tool's report shape. Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { clonesFound, judge, knipFound, parse, ratchet, routesFound, warningsFound, written } from './lists.mjs';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const T = String.fromCharCode(9);
const key = (...fields) => fields.join(T);

test("a list's lines are read and written back in order, its header kept", () => {
  const text = ['# the header', `b${T}x${T}2`, `a${T}y${T}1`, ''].join('\n');
  const { header, listed } = parse(text);
  assert.deepEqual(header, ['# the header']);
  assert.deepEqual(listed, new Map([[key('b', 'x'), 2], [key('a', 'y'), 1]]));
  assert.equal(written(header, listed), ['# the header', `a${T}y${T}1`, `b${T}x${T}2`, ''].join('\n'));
  assert.throws(() => parse(`a${T}y${T}one\n`));
});

test('new or higher grows; lower or gone falls; the same is neither', () => {
  const listed = new Map([['same', 2], ['higher', 1], ['lower', 3], ['gone', 1]]);
  const now = new Map([['same', 2], ['higher', 2], ['lower', 1], ['new', 1]]);
  const { grown, fallen } = judge(listed, now);
  assert.deepEqual(grown.map((g) => g.key), ['higher', 'new']);
  assert.deepEqual(fallen.map((f) => f.key), ['lower', 'gone']);
});

test("knip's findings, major 5's and major 6's shapes alike", () => {
  const five = JSON.stringify({
    files: ['src/lib/old.ts'],
    issues: [
      {
        file: 'src/lib/a.ts',
        owners: [],
        dependencies: [],
        exports: [{ name: 'unused', line: 3, col: 1, pos: 9 }],
        types: [{ name: 'Shape' }],
        enumMembers: { Mode: [{ name: 'Old' }] },
        duplicates: [[{ name: 'a' }, { name: 'b' }]],
      },
      { file: 'package.json', devDependencies: [{ name: 'left-pad' }] },
    ],
  });
  const six = JSON.stringify({
    issues: [
      { file: 'src/lib/old.ts', files: [{ name: 'src/lib/old.ts' }] },
      { file: 'src/lib/a.ts', exports: [{ name: 'unused' }], types: [{ name: 'Shape' }], enumMembers: [{ namespace: 'Mode', name: 'Old' }], duplicates: [[{ name: 'a' }, { name: 'b' }]] },
      { file: 'package.json', devDependencies: [{ name: 'left-pad' }] },
    ],
  });
  const want = new Map([
    [key('web/src/lib/old.ts', 'files', 'web/src/lib/old.ts'), 1],
    [key('web/src/lib/a.ts', 'exports', 'unused'), 1],
    [key('web/src/lib/a.ts', 'types', 'Shape'), 1],
    [key('web/src/lib/a.ts', 'enumMembers', 'Mode.Old'), 1],
    [key('web/src/lib/a.ts', 'duplicates', 'a|b'), 1],
    [key('web/package.json', 'devDependencies', 'left-pad'), 1],
  ]);
  for (const report of [five, six]) {
    const { counts, failures } = knipFound(report);
    assert.deepEqual(failures, []);
    assert.deepEqual(new Map([...counts].sort()), new Map([...want].sort()));
  }
});

test("a knip finding the reader cannot read fails; output before the JSON is passed over", () => {
  assert.notDeepEqual(knipFound(JSON.stringify({ issues: [{ file: 'a.ts', exports: [42] }] })).failures, []);
  assert.notDeepEqual(knipFound('not json').failures, []);
  assert.deepEqual(knipFound('a banner line\n{"issues":[]}').failures, []);
});

test("jscpd's clones: duplicated lines per pair of files, either key it has used", () => {
  const dup = (a, b, lines) => ({ format: 'rust', lines, tokens: 90, fragment: '…', firstFile: { name: a, start: 1, end: 9 }, secondFile: { name: b, start: 1, end: 9 } });
  const report = { duplicates: [dup('server/b.rs', 'server/a.rs', 12), dup('server/a.rs', 'server/b.rs', 8), dup('web/x.ts', 'web/x.ts', 6)], statistic: {} };
  const want = new Map([[key('server/a.rs', 'server/b.rs'), 20], [key('web/x.ts', 'web/x.ts'), 6]]);
  assert.deepEqual(clonesFound(JSON.stringify(report)), { counts: want, failures: [] });
  assert.deepEqual(clonesFound(JSON.stringify({ duplications: report.duplicates })).counts, want);
  assert.notDeepEqual(clonesFound(JSON.stringify({ statistic: {} })).failures, []);
});

test("cargo's warnings: once each however many targets, per file and lint; vendored code and Clippy's scores passed over; an error fails", () => {
  const warning = (file, line, code, msg = 'unused') =>
    JSON.stringify({ reason: 'compiler-message', message: { level: 'warning', message: msg, code: code && { code }, spans: [{ file_name: file, line_start: line, column_start: 1, is_primary: true }], rendered: msg } });
  const lines = [
    warning('crates/store/src/a.rs', 3, 'dead_code'),
    warning('crates/store/src/a.rs', 3, 'dead_code'),
    warning('crates/store/src/a.rs', 9, 'dead_code'),
    warning('crates\\store\\src\\b.rs', 1, 'unused_imports'),
    warning('crates/store/src/b.rs', 2, null, 'a warning with no lint'),
    warning('vendor/thing/src/lib.rs', 1, 'dead_code'),
    warning('crates/store/src/a.rs', 20, 'clippy::cognitive_complexity', 'the function has a cognitive complexity of (21/15)'),
    JSON.stringify({ reason: 'compiler-message', message: { level: 'warning', message: '3 warnings emitted', code: null, spans: [], rendered: '' } }),
    JSON.stringify({ reason: 'compiler-artifact' }),
    'not json',
    JSON.stringify({ reason: 'build-finished', success: true }),
  ];
  assert.deepEqual(warningsFound(lines.join('\n')), {
    counts: new Map([
      [key('server/crates/store/src/a.rs', 'dead_code'), 2],
      [key('server/crates/store/src/b.rs', 'unused_imports'), 1],
      [key('server/crates/store/src/b.rs', 'warning'), 1],
    ]),
    failures: [],
  });
  const error = JSON.stringify({ reason: 'compiler-message', message: { level: 'error', message: 'mismatched types', code: { code: 'E0308' }, spans: [], rendered: 'error[E0308]: mismatched types' } });
  assert.notDeepEqual(warningsFound(error).failures, []);
});

test("cargo's warnings: a report its build never finished is a failure, not a clean list", () => {
  const warning = JSON.stringify({ reason: 'compiler-message', message: { level: 'warning', message: 'unused', code: { code: 'dead_code' }, spans: [{ file_name: 'crates/store/src/a.rs', line_start: 3, column_start: 1, is_primary: true }], rendered: 'unused' } });
  const artifact = JSON.stringify({ reason: 'compiler-artifact' });
  // Empty (the tool not there, its run never started), cut short (killed before its end), and a build that failed.
  for (const text of ['', `${artifact}\n${warning}`, `${warning}\n${JSON.stringify({ reason: 'build-finished', success: false })}`]) {
    assert.notDeepEqual(warningsFound(text).failures, [], JSON.stringify(text));
  }
  assert.deepEqual(warningsFound(`${warning}\n${JSON.stringify({ reason: 'build-finished', success: true })}`).failures, []);
});

/** A warning as cargo's JSON messages give it, at a file's line. */
const cargoWarning = (file, line, code) =>
  JSON.stringify({ reason: 'compiler-message', message: { level: 'warning', message: 'unused', code: { code }, spans: [{ file_name: file, line_start: line, column_start: 1, is_primary: true }], rendered: 'unused' } });
const finished = JSON.stringify({ reason: 'build-finished', success: true });

// The server's warnings come from two builds (the owner, 2026-12-16, by question): every target's, where the tests' feature is
// on, and production's, where it is off, so a function only tests call shows as dead there (two did that day, unseen).
test("cargo's warnings over both builds: one only production's shows is counted, one both show counts once, each must finish", () => {
  const everyTarget = [cargoWarning('crates/store/src/a.rs', 3, 'dead_code'), finished].join('\n');
  const production = [cargoWarning('crates/store/src/a.rs', 3, 'dead_code'), cargoWarning('crates/requests/src/b.rs', 7, 'dead_code'), finished].join('\n');
  assert.deepEqual(warningsFound(everyTarget, production), {
    counts: new Map([
      [key('server/crates/store/src/a.rs', 'dead_code'), 1],
      [key('server/crates/requests/src/b.rs', 'dead_code'), 1],
    ]),
    failures: [],
  });
  // Production's build never run, or cut short, is a failure, every target's having finished.
  for (const cut of ['', cargoWarning('crates/requests/src/b.rs', 7, 'dead_code')]) {
    assert.notDeepEqual(warningsFound(everyTarget, cut).failures, [], JSON.stringify(cut));
  }
});

test("the warnings check reads each report it is given, then the list: the gate's every target's and production's", () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const everyTarget = join(dir, 'server.json');
    const production = join(dir, 'server-production.json');
    const list = join(dir, 'warnings.txt');
    writeFileSync(everyTarget, [cargoWarning('crates/store/src/a.rs', 3, 'dead_code'), finished].join('\n'));
    writeFileSync(production, [cargoWarning('crates/store/src/a.rs', 3, 'dead_code'), cargoWarning('crates/requests/src/b.rs', 7, 'dead_code'), finished].join('\n'));
    const lists = (...args) => spawnSync(process.execPath, [fileURLToPath(new URL('./lists.mjs', import.meta.url)), ...args], { encoding: 'utf8' });
    writeFileSync(list, `# h\n${key('server/crates/store/src/a.rs', 'dead_code')}${T}1\n`);
    const one = lists('check', 'warnings', everyTarget, production, list);
    assert.equal(one.status, 1, one.stderr);
    assert.match(one.stderr, /new: server\/crates\/requests\/src\/b\.rs dead_code 1/);
    writeFileSync(list, `# h\n${key('server/crates/requests/src/b.rs', 'dead_code')}${T}1\n${key('server/crates/store/src/a.rs', 'dead_code')}${T}1\n`);
    const both = lists('check', 'warnings', everyTarget, production, list);
    assert.equal(both.status, 0, both.stderr);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the route checks' report: each uncalled or untested route a line; a report without its list is a failure", () => {
  const report = JSON.stringify({ uncalled: ['PUT /api/artists/{id}/name'], untested: ['GET /api/about', 'PUT /api/artists/{id}/name'] });
  assert.deepEqual(routesFound('uncalled')(report), { counts: new Map([['PUT /api/artists/{id}/name', 1]]), failures: [] });
  assert.deepEqual([...routesFound('untested')(report).counts.keys()], ['GET /api/about', 'PUT /api/artists/{id}/name']);
  assert.equal(routesFound('uncalled')('{"untested": []}').failures.length, 1);
});

test('a check with no list fails, however little the tool found: the list is started by the tool, never left out', () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const list = join(dir, 'warnings.txt');
    assert.equal(ratchet('check', new Map(), list, ['# h'], 'again', 'warnings'), 1, 'nothing found, no list');
    assert.equal(ratchet('check', new Map([[key('a.rs', 'dead_code'), 1]]), list, ['# h'], 'again', 'warnings'), 1);
    assert.equal(existsSync(list), false, 'a check writes nothing');
    assert.equal(ratchet('start', new Map(), list, ['# h'], 'again', 'warnings'), 0, 'start writes it, empty too');
    assert.equal(readFileSync(list, 'utf8'), '# h\n');
    assert.equal(ratchet('check', new Map(), list, ['# h'], 'again', 'warnings'), 0, 'an empty list started by the tool passes');
    writeFileSync(list, `# h\n${key('a.rs', 'dead_code')}${T}1\n`);
    assert.equal(ratchet('check', new Map([[key('a.rs', 'dead_code'), 1]]), list, ['# h'], 'again', 'warnings'), 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// jscpd pairs a repeat's copies by the order it reads files, so a call renamed in one file can move a clone from one pair to
// another: one line up, one down, nothing written twice since. Only both lines and the totals say so.
test('a check names the lower lines beside the higher, with the totals; shrink still refuses, writing nothing', () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const report = join(dir, 'jscpd-report.json');
    const list = join(dir, 'clones.txt');
    const text = `# h\n${key('a.rs', 'b.rs')}${T}138\n${key('b.rs', 'b.rs')}${T}144\n`;
    const clones = (mode) => spawnSync(process.execPath, [fileURLToPath(new URL('./lists.mjs', import.meta.url)), mode, 'clones', report, list], { encoding: 'utf8' });
    const said = (run) => run.stderr.trim().split('\n');
    const found = (lines) => writeFileSync(report, JSON.stringify({ duplicates: [{ firstFile: { name: 'b.rs' }, secondFile: { name: 'b.rs' }, lines }] }));
    writeFileSync(list, text);
    found(217);
    const both = clones('check');
    assert.equal(both.status, 1);
    assert.deepEqual(said(both), ['higher: b.rs b.rs 217, listed at 144', 'lower: a.rs b.rs 0, listed at 138', 'clones: 217 in all now, 282 listed']);
    assert.equal(clones('shrink').status, 1);
    assert.equal(readFileSync(list, 'utf8'), text, 'nothing written');
    found(144);
    const lower = clones('check');
    assert.equal(lower.status, 1);
    assert.deepEqual(said(lower).slice(0, 2), ['lower: a.rs b.rs 0, listed at 138', 'clones: 144 in all now, 282 listed']);
    assert.match(said(lower)[2], /^the list only shrinks: /, 'only then is shrink the answer');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// A file moved, by hand or by a mover, takes its lines in the gate's lists with it (the owner, 2026-12-16, by question: rows
// follow the move): the tool writes every field that names a moved path anew, a clone's two files sorted again, so the next
// check reads the file's lines under its new name, the same or lower, never as new.

/** lists.mjs run as the gate runs it. */
const listsCli = (...args) => spawnSync(process.execPath, [fileURLToPath(new URL('./lists.mjs', import.meta.url)), ...args], { encoding: 'utf8' });
/** A list's text: its header lines, then its lines, each `<fields…>\t<count>`. */
const listText = (header, ...lines) => [...header, ...lines.map((l) => l.join(T))].join('\n') + '\n';

test("a list's lines follow a moved file: each path written anew, a clone's pair sorted again, a folder moved by its prefix", () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const clones = join(dir, 'clones.txt');
    const header = ['# h', '# file\tfile\tlines'];
    writeFileSync(clones, listText(header,
      ['server/crates/base/src/app/file_words.rs', 'server/crates/incoming/src/app/file_facts.rs', 10],
      ['server/crates/domain/src/list_values.rs', 'server/crates/incoming/src/app/file_facts.rs', 9],
      ['web/src/lib/crates/CrateSentence.svelte', 'web/src/lib/crates/SearchCrateCard.svelte', 9]));
    const run = listsCli('move', 'clones', clones,
      'server/crates/base/src/app/file_words.rs', 'server/crates/incoming/src/app/file_words.rs',
      'web/src/lib/crates/SearchCrateCard.svelte', 'web/src/lib/search/SearchCrateCard.svelte');
    assert.equal(run.status, 0, run.stderr);
    assert.equal(readFileSync(clones, 'utf8'), listText(header,
      ['server/crates/domain/src/list_values.rs', 'server/crates/incoming/src/app/file_facts.rs', 9],
      ['server/crates/incoming/src/app/file_facts.rs', 'server/crates/incoming/src/app/file_words.rs', 10],
      ['web/src/lib/crates/CrateSentence.svelte', 'web/src/lib/search/SearchCrateCard.svelte', 9]));

    // A folder, named with its slash, moves every file under it; a knip line's file moves, and its name where that is the file.
    const knip = join(dir, 'knip.txt');
    writeFileSync(knip, listText(['# h'],
      ['web/src/lib/crates/Old.svelte', 'files', 'web/src/lib/crates/Old.svelte', 1],
      ['web/src/lib/crates/rules.ts', 'exports', 'crateOf', 1],
      ['web/src/lib/cratesmore/kept.ts', 'exports', 'kept', 1]));
    assert.equal(listsCli('move', 'knip', knip, 'web/src/lib/crates/', 'web/src/lib/library/crates/').status, 0);
    assert.equal(readFileSync(knip, 'utf8'), listText(['# h'],
      ['web/src/lib/cratesmore/kept.ts', 'exports', 'kept', 1],
      ['web/src/lib/library/crates/Old.svelte', 'files', 'web/src/lib/library/crates/Old.svelte', 1],
      ['web/src/lib/library/crates/rules.ts', 'exports', 'crateOf', 1]));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('a move that would make two lines one refuses and leaves the list as it was: a pair of files is never guessed', () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const clones = join(dir, 'clones.txt');
    const text = listText(['# h'], ['a/one.rs', 'c/three.rs', 3], ['b/two.rs', 'c/three.rs', 4]);
    writeFileSync(clones, text);
    const run = listsCli('move', 'clones', clones, 'a/one.rs', 'b/two.rs');
    assert.equal(run.status, 1);
    assert.match(run.stderr, /b\/two\.rs/);
    assert.equal(readFileSync(clones, 'utf8'), text);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// The asserts record (test-asserts.txt: `<file>\t<name>\t<why>`, no counts) follows a move as the complexity list does: a
// helper's line follows its function (`<file>#<name>`) where its file was cut, its file where that moved whole.
test("the asserts record's helpers follow their function, or their file moved whole; every why kept", () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const asserts = join(dir, 'test-asserts.txt');
    const record = (...lines) => ['# h', '# file, name, why', ...lines.map((l) => l.join(T))].join('\n') + '\n';
    writeFileSync(asserts, record(
      ['server/crates/store/src/serve/library.rs', 'stays_with_music', 'Music holds what it held'],
      ['server/crates/store/src/serve/library.rs', 'kept_here', 'stays with its file'],
      ['server/crates/requests/src/app/soulseek.rs', 'restart_mid_pause', 'nothing is asked before its time'],
      ['server/crates/test-utils/src/generated.rs', 'current', 'untouched']));
    const run = listsCli('move', 'asserts', asserts,
      'server/crates/requests/src/app/soulseek.rs', 'server/crates/app/src/app/app_catalogue_tests.rs',
      'server/crates/store/src/serve/library.rs#stays_with_music', 'server/crates/app/src/app/app_library_tests.rs',
      'server/crates/store/src/serve/library.rs#other', 'server/crates/library/src/serve/library.rs');
    assert.equal(run.status, 0, run.stderr);
    assert.equal(readFileSync(asserts, 'utf8'), record(
      ['server/crates/app/src/app/app_library_tests.rs', 'stays_with_music', 'Music holds what it held'],
      ['server/crates/store/src/serve/library.rs', 'kept_here', 'stays with its file'],
      ['server/crates/app/src/app/app_catalogue_tests.rs', 'restart_mid_pause', 'nothing is asked before its time'],
      ['server/crates/test-utils/src/generated.rs', 'current', 'untouched']));

    // Two helpers of one name and file after the move: refused, the record as it was.
    const twice = record(['a/one.rs', 'go', 'first'], ['b/two.rs', 'go', 'second']);
    writeFileSync(asserts, twice);
    const refused = listsCli('move', 'asserts', asserts, 'a/one.rs', 'b/two.rs');
    assert.equal(refused.status, 1);
    assert.match(refused.stderr, /b\/two\.rs/);
    assert.equal(readFileSync(asserts, 'utf8'), twice);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// A move's landing re-makes the clone list from the moved tree (B1a's landing, 2026-12-22), on one condition: jscpd's total of
// duplicated lines on the moved tree is not above the base's. Re-pairing moves duplication between partners; a rise is new.
test("a move's clone total is said, base's and moved tree's, and fails only where a report is unread", () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const report = (name, duplicatedLines) => {
      const path = join(dir, name);
      writeFileSync(path, JSON.stringify({ statistics: { total: { duplicatedLines, lines: 1000 } }, duplicates: [] }));
      return path;
    };
    const base = report('base.json', 120);
    const same = listsCli('total', 'clones', base, report('same.json', 120));
    assert.equal(same.status, 0, same.stderr);
    assert.match(same.stdout, /base 120\b.*moved 120\b/s);
    assert.equal(listsCli('total', 'clones', base, report('fewer.json', 90)).status, 0, 'fewer passes');
    // The owner, 2026-12-22: the total is a report; copying is what fails (copies, below).
    const more = listsCli('total', 'clones', base, report('more.json', 121));
    assert.equal(more.status, 0, more.stderr);
    assert.match(more.stdout, /base 120\b.*moved 121\b/s);
    assert.equal(listsCli('total', 'clones', base, join(dir, 'missing.json')).status, 1, 'a report unread fails');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// The landing's copying check (the owner, 2026-12-22): each clone of the moved tree is judged by its text (paths cut to their
// last segment, use statements dropped, whitespace collapsed), counted in the files the clone names and, in the base, in the
// files their code came from (the mover's moved lines; a tests' file beside its file, its file's). More after than before is a
// copy the move made, and fails, named. A text found nowhere in the base, or a file nothing says the origin of, is listed.
test('a move that copies code fails, a move that only re-pairs or rewrites paths passes, each judged by its origins', () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const put = (rel, text) => {
      mkdirSync(join(dir, rel, '..'), { recursive: true });
      writeFileSync(join(dir, rel), text);
    };
    const helper = (path) => `fn helper() -> u32 {\n    let a = ${path}::one();\n    let b = ${path}::two();\n    a + b\n}\n`;
    const dup = (a, b, fragment) => ({ format: 'rust', lines: 5, fragment, firstFile: { name: a, start: 1, end: 5 }, secondFile: { name: b, start: 1, end: 5 } });
    // Base: the helper twice (a.rs, b.rs), once in c.rs's.
    put('base/server/crates/x/src/a.rs', helper('crate::sums'));
    put('base/server/crates/x/src/b.rs', `use crate::sums;\n${helper('sums')}`);
    put('base/server/crates/x/src/c.rs', `fn other() {}\n${helper('crate::sums')}`);
    // Moved: a.rs and b.rs went to y as they were, paths rewritten (a re-pairing); c.rs went to z and its helper was copied
    // into z's tests beside it too (a copy).
    put('moved/server/crates/y/src/a.rs', helper('cratarr_x::sums'));
    put('moved/server/crates/y/src/b.rs', `use cratarr_x::sums;\n${helper('cratarr_x::sums')}`);
    put('moved/server/crates/z/src/c.rs', `fn other() {}\n${helper('cratarr_x::sums')}`);
    put('moved/server/crates/z/src/c_tests.rs', helper('super'));
    put('moved/server/crates/z/src/new.rs', 'fn fresh() {}\n');
    const mover = join(dir, 'mover.txt');
    writeFileSync(mover, ['moved\tcrates/x/src/a.rs\tcrates/y/src/a.rs', 'moved\tcrates/x/src/b.rs\tcrates/y/src/b.rs',
      'moved\tcrates/x/src/c.rs\tcrates/z/src/c.rs', 'made\tcrates/z/src/c_tests.rs', ''].join('\n'));
    const report = join(dir, 'report.json');
    const write = (dups) => writeFileSync(report, JSON.stringify({ statistics: { total: { duplicatedLines: 5 } }, duplicates: dups }));
    const run = () => listsCli('copies', 'clones', report, mover, 'server/', join(dir, 'base'), join(dir, 'moved'));

    write([dup('server/crates/y/src/a.rs', 'server/crates/y/src/b.rs', helper('cratarr_x::sums'))]);
    const repaired = run();
    assert.equal(repaired.status, 0, repaired.stdout + repaired.stderr);
    assert.match(repaired.stdout, /1 judged, 0 copied/);

    write([dup('server/crates/z/src/c.rs', 'server/crates/z/src/c_tests.rs', helper('super'))]);
    const copied = run();
    assert.equal(copied.status, 1);
    assert.match(copied.stdout, /copied: 1 before, 2 after: server\/crates\/z\/src\/c\.rs server\/crates\/z\/src\/c_tests\.rs/);

    // A file nothing says the origin of is listed, never judged against an empty base.
    write([dup('server/crates/z/src/new.rs', 'server/crates/y/src/a.rs', 'fn fresh() {}')]);
    const unmatched = run();
    assert.equal(unmatched.status, 0, unmatched.stdout + unmatched.stderr);
    assert.match(unmatched.stdout, /no origin: server\/crates\/z\/src\/new\.rs/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// A split (the owner, 2026-12-19, by question: "Tool learns splits"): a file's code moved into several, B0's tests out of
// one file into another, so a clone pair inside one file comes to cross two. The pairs among the split's own files follow
// at jscpd's measure; every other line stays as listed, for the check to judge.
test("a split file's clone pairs follow at jscpd's measure, among the split's own files only", () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const dup = (a, b, lines) => ({ format: 'rust', lines, tokens: 90, fragment: '…', firstFile: { name: a, start: 1, end: 9 }, secondFile: { name: b, start: 1, end: 9 } });
    const clones = join(dir, 'clones.txt');
    const report = join(dir, 'report.json');
    writeFileSync(clones, listText(['# h'],
      ['a/kept.rs', 'a/one.rs', 7],
      ['a/one.rs', 'a/one.rs', 30],
      ['b/other.rs', 'c/else.rs', 5]));
    writeFileSync(report, JSON.stringify({ duplicates: [
      dup('a/one.rs', 'a/one.rs', 12),
      dup('a/one.rs', 'd/tests.rs', 14),
      dup('d/tests.rs', 'd/tests.rs', 7),
      dup('a/kept.rs', 'a/one.rs', 7),
      dup('b/other.rs', 'c/else.rs', 9),
      dup('e/new.rs', 'f/new.rs', 6),
    ] }));
    const run = listsCli('split', 'clones', report, clones, 'a/one.rs', 'd/tests.rs');
    assert.equal(run.status, 0, run.stderr);
    assert.equal(readFileSync(clones, 'utf8'), listText(['# h'],
      ['a/kept.rs', 'a/one.rs', 7],
      ['a/one.rs', 'a/one.rs', 12],
      ['a/one.rs', 'd/tests.rs', 14],
      ['b/other.rs', 'c/else.rs', 5],
      ['d/tests.rs', 'd/tests.rs', 7]));
    assert.match(run.stdout, /3 lines/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('a split names its file and at least one file its code went to; a report it cannot read writes nothing', () => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    const clones = join(dir, 'clones.txt');
    const text = listText(['# h'], ['a/one.rs', 'a/one.rs', 30]);
    writeFileSync(clones, text);
    const report = join(dir, 'report.json');
    writeFileSync(report, JSON.stringify({ statistic: {} }));
    assert.equal(listsCli('split', 'clones', report, clones, 'a/one.rs').status, 2);
    assert.equal(listsCli('split', 'knip', report, clones, 'a/one.rs', 'd/tests.rs').status, 2);
    assert.equal(listsCli('split', 'clones', report, clones, 'a/one.rs', 'd/tests.rs').status, 1);
    assert.equal(readFileSync(clones, 'utf8'), text);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

/** Runs `body` in a folder of its own, taken away after, however it ends. */
const inFolder = (body) => {
  const dir = mkdtempSync(join(tmpdir(), 'lists-'));
  try {
    body(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};
/** A clone list in `dir` holding these lines: its path and its text. */
const listIn = (dir, ...lines) => {
  const path = join(dir, 'clones.txt');
  const text = listText(['# h'], ...lines);
  writeFileSync(path, text);
  return [path, text];
};
/** A jscpd clone of `lines` lines between files `a` and `b`, as its report holds it. */
const dup = (a, b, lines) => ({ format: 'rust', lines, tokens: 90, fragment: '…', firstFile: { name: a, start: 1, end: 9 }, secondFile: { name: b, start: 1, end: 9 } });
/** Writes a clone report of the clones given into `dir`, under its name: its path. */
const reportIn = (dir) => (name, ...dups) => {
  const path = join(dir, name);
  writeFileSync(path, JSON.stringify({ duplicates: dups }));
  return path;
};

// A merge forward (the owner, 2026-12-20, by question: "Tool learns merges"): 0.19's point releases merged into 0.20, a line
// with no clones list of its own. What the merged-in line repeated since the fork comes along, at most its growth there (its
// report's count less the fork's) over the line's own listed count; a pair the merge itself makes, in no line's report, still
// fails, as does a pair grown past both lines' share. Every other line stays as listed, for the check to judge.
test("a merge brings the merged-in line's own clone growth since the fork, never more, and never a pair the merge made", () =>
  inFolder((dir) => {
    const file = reportIn(dir);
    const clones = join(dir, 'clones.txt');
    writeFileSync(clones, listText(['# h'],
      ['a/one.rs', 'a/one.rs', 116],
      ['b/same.rs', 'c/same.rs', 9],
      ['d/kept.rs', 'e/kept.rs', 20]));
    const now = file('now.json',
      dup('a/one.rs', 'a/one.rs', 140),
      dup('b/same.rs', 'c/same.rs', 30),
      dup('d/kept.rs', 'e/kept.rs', 12),
      dup('f/theirs.ts', 'g/theirs.ts', 38),
      dup('h/made.rs', 'i/made.rs', 7));
    const theirs = file('theirs.json',
      dup('a/one.rs', 'a/one.rs', 60),
      dup('b/same.rs', 'c/same.rs', 15),
      dup('f/theirs.ts', 'g/theirs.ts', 38));
    const fork = file('fork.json',
      dup('a/one.rs', 'a/one.rs', 30),
      dup('b/same.rs', 'c/same.rs', 9));
    const run = listsCli('merge', 'clones', now, clones, theirs, fork);
    assert.equal(run.status, 0, run.stderr);
    assert.equal(readFileSync(clones, 'utf8'), listText(['# h'],
      ['a/one.rs', 'a/one.rs', 140],
      ['b/same.rs', 'c/same.rs', 15],
      ['d/kept.rs', 'e/kept.rs', 20],
      ['f/theirs.ts', 'g/theirs.ts', 38]));
    assert.match(run.stdout, /3 lines/);
    assert.match(run.stdout, /b\/same\.rs\tc\/same\.rs 30, brought 15/);
    assert.match(run.stdout, /h\/made\.rs\ti\/made\.rs 7, brought 0/);
  }));

test('a merge names its three reports and its list; a report it cannot read writes nothing', () =>
  inFolder((dir) => {
    const [clones, text] = listIn(dir, ['a/one.rs', 'a/one.rs', 30]);
    const good = join(dir, 'good.json');
    writeFileSync(good, JSON.stringify({ duplicates: [] }));
    const bad = join(dir, 'bad.json');
    writeFileSync(bad, JSON.stringify({ statistic: {} }));
    assert.equal(listsCli('merge', 'clones', good, clones, good).status, 2);
    assert.equal(listsCli('merge', 'knip', good, clones, good, good).status, 2);
    for (const reports of [[bad, good, good], [good, bad, good], [good, good, bad]]) {
      const [now, theirs, fork] = reports;
      assert.equal(listsCli('merge', 'clones', now, clones, theirs, fork).status, 1);
    }
    assert.equal(readFileSync(clones, 'utf8'), text);
  }));

// The merged-in line's files where the merge placed them (0.20 moved the page's files into owners' folders): its report and
// the fork's read at the merged tree's paths, the moves given as move's are, so a pair it grew under its old names comes along.
test("a merge reads the merged-in line's and the fork's pairs at the paths the merge moved them to", () =>
  inFolder((dir) => {
    const file = reportIn(dir);
    const clones = join(dir, 'clones.txt');
    writeFileSync(clones, listText(['# h'], ['web/lib/b/View.svelte', 'web/lib/c/Rows.svelte', 11]));
    const now = file('now.json',
      dup('web/lib/b/View.svelte', 'web/lib/c/Rows.svelte', 12),
      dup('web/lib/a/Shelf.svelte', 'web/lib/d/Status.svelte', 7));
    const theirs = file('theirs.json',
      dup('web/lib/View.svelte', 'web/lib/Rows.svelte', 12),
      dup('web/lib/Shelf.svelte', 'web/lib/Status.svelte', 7));
    const fork = file('fork.json', dup('web/lib/View.svelte', 'web/lib/Rows.svelte', 11));
    const run = listsCli('merge', 'clones', now, clones, theirs, fork,
      'web/lib/View.svelte', 'web/lib/b/View.svelte', 'web/lib/Rows.svelte', 'web/lib/c/Rows.svelte',
      'web/lib/Shelf.svelte', 'web/lib/a/Shelf.svelte', 'web/lib/Status.svelte', 'web/lib/d/Status.svelte');
    assert.equal(run.status, 0, run.stderr);
    assert.equal(readFileSync(clones, 'utf8'), listText(['# h'],
      ['web/lib/a/Shelf.svelte', 'web/lib/d/Status.svelte', 7],
      ['web/lib/b/View.svelte', 'web/lib/c/Rows.svelte', 12]));
    assert.doesNotMatch(run.stdout, /not brought/);
    assert.equal(listsCli('merge', 'clones', now, clones, theirs, fork, 'web/lib/View.svelte').status, 2, 'a move names its two paths');
  }));
