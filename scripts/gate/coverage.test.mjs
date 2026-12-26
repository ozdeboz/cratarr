// The coverage map (scripts/gate/coverage.mjs; plans 0.20, "Coverage as a map, not a gate"): the three tools' reports
// read for the files no test reaches. No percentage, and nothing found fails: only a report unread does.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** An LCOV record of one file: its lines, each with how many times a test ran it. */
const lcovFile = (path, hits) =>
  [`SF:${path}`, ...hits.map((h, i) => `DA:${i + 1},${h}`), `LF:${hits.length}`, `LH:${hits.filter((h) => h > 0).length}`]
    .concat('end_of_record')
    .join('\n');
/** Kover's XML (JaCoCo's form): a package's source files, each its line counter. */
const koverXml = (pkg, files) =>
  `<?xml version="1.0" ?>\n<report name="app">\n  <package name="${pkg}">\n${files
    .map(
      ([name, missed, covered]) =>
        `    <sourcefile name="${name}">\n` +
        `      <counter type="LINE" missed="${missed}" covered="${covered}"/>\n    </sourcefile>`,
    )
    .join('\n')}\n  </package>\n</report>\n`;

function run(files) {
  const dir = mkdtempSync(join(tmpdir(), 'coverage-'));
  try {
    for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
    return spawnSync(process.execPath, ['scripts/gate/coverage.mjs', dir], { encoding: 'utf8' });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const ALL = {
  'server.lcov': [
    lcovFile('/app/server/crates/a/src/reached.rs', [1, 0, 3]),
    lcovFile('/app/server/crates/a/src/unreached.rs', [0, 0]),
    lcovFile('/app/server/crates/a/src/empty.rs', []),
  ].join('\n'),
  'page.lcov': [lcovFile('/app/web/src/lib/used.ts', [2]), lcovFile('/app/web/src/lib/alone.ts', [0, 0, 0])].join('\n'),
  'android.xml': koverXml('app/cratarr', [['Player.kt', 4, 9], ['Widget.kt', 7, 0]]),
  'page-files.txt': 'web/src/lib/used.ts\nweb/src/lib/alone.ts\n',
};

test('a file no test reaches is listed, by codebase and its path from the repository; one reached is not', () => {
  const r = run(ALL);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^server\tserver\/crates\/a\/src\/unreached\.rs\t2 lines$/m);
  assert.match(r.stdout, /^page\tweb\/src\/lib\/alone\.ts\t3 lines$/m);
  assert.match(r.stdout, /^android\tapp\/cratarr\/Widget\.kt\t7 lines$/m);
  assert.doesNotMatch(r.stdout, /\/reached\.rs\t|used\.ts|Player\.kt/);
  assert.doesNotMatch(r.stdout, /empty\.rs/, 'a file with no lines to reach is none');
});

test('the map says how many files each codebase leaves unreached, and no percentage', () => {
  const r = run(ALL);
  assert.match(r.stdout, /coverage: 3 files no test reaches \(server 1, page 1, android 1\)/);
  assert.doesNotMatch(r.stdout, /%/);
});

test('a report missing or unreadable fails: nothing passes unread; what it finds never does', () => {
  const missing = run({ 'server.lcov': ALL['server.lcov'], 'page.lcov': ALL['page.lcov'] });
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /android\.xml/);
  const broken = run({ ...ALL, 'page.lcov': 'not lcov' });
  assert.equal(broken.status, 1);
  assert.match(broken.stderr, /page\.lcov/);
});

test("the page's files no test loads are listed too: node's coverage names the loaded alone", () => {
  const files = ['used.ts', 'alone.ts', 'never.ts', 'generated/Answer.ts', 'types.d.ts'].map((f) => `web/src/lib/${f}`);
  const r = run({ ...ALL, 'page-files.txt': files.join('\n') });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^page\tweb\/src\/lib\/never\.ts\tno test loads it$/m);
  assert.match(r.stdout, /coverage: 4 files no test reaches \(server 1, page 2, android 1\)/);
  assert.doesNotMatch(r.stdout, /generated|\.d\.ts/, "what the page's own tools leave out (knip: generated; a .d.ts)");
  const { 'page-files.txt': _, ...rest } = ALL;
  const without = run(rest);
  assert.equal(without.status, 1, 'the page files list is a report too');
  assert.match(without.stderr, /page-files\.txt/);
});

test("node's LCOV, its paths from web/, is read as the repository's", () => {
  const r = run({ ...ALL, 'page.lcov': [lcovFile('src/lib/used.ts', [2]), lcovFile('src/lib/alone.ts', [0])].join('\n') });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^page\tweb\/src\/lib\/alone\.ts\t1 lines$/m);
  assert.doesNotMatch(r.stdout, /used\.ts/, 'a loaded file the list names is reached');
});

test("the page's two test runs' LCOV joined: a file reached in either is reached", () => {
  const page = [lcovFile('src/lib/used.ts', [0]), lcovFile('src/lib/alone.ts', [0]), lcovFile('src/lib/used.ts', [3])];
  const r = run({ ...ALL, 'page.lcov': page.join('\n') });
  assert.equal(r.status, 0, r.stderr);
  assert.doesNotMatch(r.stdout, /used\.ts/);
  assert.match(r.stdout, /^page\tweb\/src\/lib\/alone\.ts\t1 lines$/m);
});

test('a server not measured (too little room for an instrumented build) is said in one line, and no failure', () => {
  const { 'server.lcov': _, ...rest } = ALL;
  const r = run({ ...rest, 'server-skipped.txt': '12\n' });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^server: not measured, 12 GB free$/m);
  assert.match(r.stdout, /coverage: 2 files no test reaches \(server not measured, page 1, android 1\)/);
});

test("the page's components no node test loads are reported apart, under their heading, the browser suite's", () => {
  const files = ['used.ts', 'alone.ts', 'Card.svelte', 'Row.svelte'].map((f) => `web/src/lib/${f}`);
  const r = run({ ...ALL, 'page-files.txt': files.join('\n') });
  assert.equal(r.status, 0, r.stderr);
  const [before, after] = r.stdout.split('components no node test loads (the browser suite runs them, unmeasured): 2\n');
  assert.ok(after, r.stdout);
  assert.doesNotMatch(before, /\.svelte/);
  assert.match(after, /^page\tweb\/src\/lib\/Card\.svelte$/m);
  assert.match(after, /^page\tweb\/src\/lib\/Row\.svelte$/m);
  assert.match(r.stdout, /coverage: 3 files no test reaches \(server 1, page 1, android 1\); 2 components apart/);
});

test("Android's generated bridge is left out, as detekt leaves it out", () => {
  const xml = koverXml('app/cratarr/rules', [['cratarr_rules_ffi.kt', 40, 0], ['Rules.kt', 3, 0]]);
  const r = run({ ...ALL, 'android.xml': xml });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^android\tapp\/cratarr\/rules\/Rules\.kt\t3 lines$/m);
  assert.doesNotMatch(r.stdout, /cratarr_rules_ffi/);
});
