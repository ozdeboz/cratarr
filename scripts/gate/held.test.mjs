// The complexity step's answer (scripts/gate/held.mjs, decision 0117): run on fixture reports from the repository's root.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const sarif = (file, name, score) => ({
  ruleId: 'complexity:CognitiveComplexMethod',
  message: { text: `The function ${name} appears to be too complex based on Cognitive Complexity (complexity: ${score}). Defined complexity threshold for methods is set to '15'` },
  locations: [{ physicalLocation: { artifactLocation: { uri: `file:///x/${file}` }, region: { startLine: 10 } } }],
});

// One of cargo's lines for a finding of Clippy's, as its text is shown.
const clippy = (level, rendered) =>
  JSON.stringify({ reason: 'compiler-message', message: { level, code: { code: 'clippy::too_many_lines' }, message: 'this function has too many lines (140/100)', spans: [], rendered } });

const baseline = (...ids) =>
  `<?xml version="1.0" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues>\n${ids.map((id) => `    <ID>${id}</ID>\n`).join('')}  </CurrentIssues>\n</SmellBaseline>\n`;

function check(results, { status = '0', kept = [], fresh = kept, server = '0', said = [] } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'held-'));
  writeFileSync(join(dir, 'server.json'), said.join('\n'));
  if (server !== null) writeFileSync(join(dir, 'server-status'), server);
  writeFileSync(join(dir, 'android.sarif'), JSON.stringify({ runs: [{ results }] }));
  writeFileSync(join(dir, 'android-status'), status);
  writeFileSync(join(dir, 'android-baseline.xml'), baseline(...kept));
  writeFileSync(join(dir, 'android-baseline-fresh.xml'), baseline(...fresh));
  return spawnSync(process.execPath, ['scripts/gate/held.mjs', dir], { encoding: 'utf8' });
}

test("the server's is Clippy's own exit: a function over a limit that no expect holds fails, shown once", () => {
  const over = 'error: this function has too many lines (140/100)\n  --> crates/a/src/one.rs:10:1\n';
  const r = check([], { server: '101', said: [clippy('error', over), clippy('error', over), clippy('warning', 'warning: another\n')] });
  assert.equal(r.status, 1);
  assert.equal(r.stderr.split('this function has too many lines (140/100)').length, 2, 'once, though a file is checked for several targets');
  assert.match(r.stderr, /cargo clippy's status 101/);
  assert.doesNotMatch(r.stderr, /another/, "a warning is the warnings step's");
});

test("Clippy that never ran is no answer: no status fails", () => {
  const r = check([], { server: null });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /cargo clippy's status missing/);
});

test("Android's findings are detekt's to hold: one past its baseline fails, named", () => {
  const r = check([sarif('android/app/src/main/java/app/cratarr/MainActivity.kt', 'onCreate', 40)], { status: '2' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /past detekt's baseline \(android\/detekt-baseline\.xml\): android\/app\/src\/main\/java\/app\/cratarr\/MainActivity\.kt onCreate/);
});

test("nothing past what the tools hold passes", () => {
  const r = check([]);
  assert.equal(r.status, 0, r.stderr);
});

test("detekt's baseline only shrinks: an entry a fresh baseline lacks fails, named; one held still passes", () => {
  const held = 'CognitiveComplexMethod:MainActivity.kt$MainActivity$override fun onCreate(savedInstanceState: Bundle?)';
  const gone = 'CognitiveComplexMethod:Player.kt$Player$fun step()';
  assert.equal(check([], { kept: [held] }).status, 0, 'held and still found');
  const r = check([], { kept: [held, gone], fresh: [held] });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /no longer found, so out of android\/detekt-baseline\.xml: CognitiveComplexMethod:Player\.kt\$Player\$fun step\(\)/);
});

test("detekt failing to run is no answer: a status but 0 or 2 fails", () => {
  const r = check([], { status: '1' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /detekt's status 1/);
});
