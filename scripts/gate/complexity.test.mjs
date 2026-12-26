// The complexity ratchet's scope (scripts/gate/complexity.mjs): run on fixture reports from the repository's root.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const sarif = (file, name, score) => ({
  ruleId: 'complexity:CognitiveComplexMethod',
  message: { text: `The function ${name} appears to be too complex based on Cognitive Complexity (complexity: ${score}). Defined complexity threshold for methods is set to '15'` },
  locations: [{ physicalLocation: { artifactLocation: { uri: `file:///x/${file}` }, region: { startLine: 10 } } }],
});

// Clippy's own line for a function: its file from server/, its name where the span highlights it.
const clippy = (file, name, score) =>
  JSON.stringify({
    reason: 'compiler-message',
    message: {
      level: 'warning',
      code: { code: 'clippy::cognitive_complexity' },
      message: `the function has a cognitive complexity of (${score}/15)`,
      spans: [{ is_primary: true, file_name: file, line_start: 10, text: [{ text: `fn ${name}() {`, highlight_start: 4, highlight_end: 4 + name.length }] }],
    },
  });

const baseline = (...ids) =>
  `<?xml version="1.0" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues>\n${ids.map((id) => `    <ID>${id}</ID>\n`).join('')}  </CurrentIssues>\n</SmellBaseline>\n`;

function check(results, { status = '2', list = '# fixture\n', kept = [], fresh = kept, scored = [] } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'complexity-'));
  writeFileSync(join(dir, 'server.json'), scored.join('\n'));
  writeFileSync(join(dir, 'server-status'), '0');
  writeFileSync(join(dir, 'android.sarif'), JSON.stringify({ runs: [{ results }] }));
  writeFileSync(join(dir, 'android-status'), status);
  writeFileSync(join(dir, 'android-baseline.xml'), baseline(...kept));
  writeFileSync(join(dir, 'android-baseline-fresh.xml'), baseline(...fresh));
  writeFileSync(join(dir, 'list.txt'), list);
  return spawnSync(process.execPath, ['scripts/gate/complexity.mjs', 'check', dir, join(dir, 'list.txt')], { encoding: 'utf8' });
}

// Decision 0117: the page's and Android's complexity are their tools' own, their old findings held by ESLint's bulk
// suppressions and detekt's baseline; the list is the server's alone. ESLint's own exit fails the step (no page.json read).
test("Android's findings are detekt's to hold: one past its baseline fails, named, whatever the list says", () => {
  const listed = '# fixture\nandroid\tandroid/app/src/main/java/app/cratarr/MainActivity.kt\tonCreate\t40\n';
  const r = check([sarif('android/app/src/main/java/app/cratarr/MainActivity.kt', 'onCreate', 40)], { list: listed });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /past detekt's baseline \(android\/detekt-baseline\.xml\): android\/app\/src\/main\/java\/app\/cratarr\/MainActivity\.kt onCreate/);
});

test("detekt finding nothing past its baseline passes, with no page report and no Android line in the list", () => {
  const r = check([], { status: '0' });
  assert.equal(r.status, 0, r.stderr);
});

test("detekt's baseline only shrinks: an entry a fresh baseline lacks fails, named; one held still passes", () => {
  const held = 'CognitiveComplexMethod:MainActivity.kt$MainActivity$override fun onCreate(savedInstanceState: Bundle?)';
  const gone = 'CognitiveComplexMethod:Player.kt$Player$fun step()';
  assert.equal(check([], { status: '0', kept: [held] }).status, 0, 'held and still found');
  const r = check([], { status: '0', kept: [held, gone], fresh: [held] });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /no longer found, so out of android\/detekt-baseline\.xml: CognitiveComplexMethod:Player\.kt\$Player\$fun step\(\)/);
});

test("detekt failing to run is no answer: a status but 0 or 2 fails", () => {
  const r = check([], { status: '1' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /detekt's status 1/);
});

test('a check names the better functions beside the worse, with the totals', () => {
  const file = 'crates/a/src/one.rs';
  const list = `# fixture\nserver\tserver/${file}\tload\t30\nserver\tserver/${file}\tsave\t20\n`;
  const said = (r) => r.stderr.trim().split('\n');
  const both = check([], { status: '0', list, scored: [clippy(file, 'load', 40)] });
  assert.equal(both.status, 1);
  assert.deepEqual(said(both), [
    `worse: server server/${file} load scores 40, listed at 30`,
    `better: server server/${file} save scores 15 or less, listed at 20`,
    'complexity: 40 in all now, 50 listed',
  ]);
  const better = check([], { status: '0', list, scored: [clippy(file, 'load', 30)] });
  assert.equal(better.status, 1);
  assert.deepEqual(said(better).slice(0, 2), [`better: server server/${file} save scores 15 or less, listed at 20`, 'complexity: 30 in all now, 50 listed']);
  assert.match(said(better)[2], /^the list only shrinks: /, 'only then is shrink the answer');
});

/** move: complexity.txt's lines following moved functions (the owner, 2026-12-16, by question: rows follow the move). */
function moveRun(list, ...pairs) {
  const dir = mkdtempSync(join(tmpdir(), 'complexity-move-'));
  writeFileSync(join(dir, 'list.txt'), list);
  const r = spawnSync(process.execPath, ['scripts/gate/complexity.mjs', 'move', join(dir, 'list.txt'), ...pairs], { encoding: 'utf8' });
  return { ...r, list: readFileSync(join(dir, 'list.txt'), 'utf8') };
}

const LIST = [
  '# fixture',
  'server\tserver/crates/a/src/one.rs\tload\t19',
  'server\tserver/crates/a/src/one.rs\tsave\t17',
  'server\tserver/crates/a/src/two.rs\tload\t20',
  'server\tserver/crates/a/src/two.rs\tcounts_by_rule\t34',
].join('\n') + '\n';

test("a file moved whole takes its functions' lines with it, at their scores", () => {
  const r = moveRun(LIST, 'server/crates/a/src/one.rs', 'server/crates/b/src/one.rs');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.list, /^server\tserver\/crates\/b\/src\/one\.rs\tload\t19$/m);
  assert.match(r.list, /^server\tserver\/crates\/b\/src\/one\.rs\tsave\t17$/m);
  assert.match(r.list, /^server\tserver\/crates\/a\/src\/two\.rs\tload\t20$/m);
  assert.doesNotMatch(r.list, /crates\/a\/src\/one\.rs/);
  assert.match(r.list, /^# fixture$/m);
});

test("one function moved to another file takes its own line alone", () => {
  const r = moveRun(LIST, 'server/crates/a/src/two.rs#counts_by_rule', 'server/crates/b/src/two_tests.rs');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.list, /^server\tserver\/crates\/b\/src\/two_tests\.rs\tcounts_by_rule\t34$/m);
  assert.match(r.list, /^server\tserver\/crates\/a\/src\/two\.rs\tload\t20$/m);
});

test('a move that would make two lines one writes nothing', () => {
  const r = moveRun(LIST, 'server/crates/a/src/one.rs#load', 'server/crates/a/src/two.rs');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /two lines would be one: server server\/crates\/a\/src\/two\.rs load/);
  assert.equal(r.list, LIST);
});
