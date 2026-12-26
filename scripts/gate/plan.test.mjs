// The plan check's rule (plan.mjs), by small made-up trees: run by the gate's fast tier (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { codesOf, findings, judge, rulesOf, windowFindings } from './plan.mjs';

const README = [
  '# Specification',
  '',
  '| Code | Topic | Page |',
  '| ---- | ----- | ---- |',
  '| SRV | The server as a whole | [The server](server.md#the-server-as-a-whole) |',
  '| DRV | Derived data | [The server](server.md#derived-data) |',
  '',
].join('\n');

const SERVER = [
  '# The server',
  '',
  '## Derived data',
  '',
  '### DRV-1 Built by a job',
  '',
  'Planned: 0.19.',
  '',
  'Also: J1, S3.4 (the plan\'s scenarios).',
  '',
  '### DRV-2 Rebuilds wait',
  '',
  'See DRV-1 and SRV-9.',
  '',
  '## The server as a whole',
  '',
  '### SRV-1 A request never waits',
  '',
  'Planned: 0.20.',
  '',
  '## History',
  '',
].join('\n');

const V19 = '# 0.19\n\n- *First half*: J1 (DRV-1).\n';
const V20 = [
  '# 0.20',
  '',
  '- *Whole-stack health*: SRV-1.',
  '- *The code shape, settled*: one landing.',
  '  - *Every tier earned*: a child, covered by its parent.',
  '',
  'Into 0.20, from 0.19:',
  '',
  '  - *Its second half*: S3.4.',
  '- *Flakes tracked, speed',
  '  held*: the ratchets.',
  '',
  '## Order',
  '',
  '- **B1** *The code shape, settled* (SRV-1).',
  '- **B2** *Whole-stack health*.',
  '- A, not B: *Flakes tracked,',
  '  speed held*.',
  '',
].join('\n');

const tree = (server = SERVER, v20 = V20) => ({
  readme: README,
  specs: [{ name: 'server.md', text: server }],
  versions: [
    { name: '0.19.md', version: '0.19', text: V19 },
    { name: '0.20.md', version: '0.20', text: v20 },
  ],
});

test("the index's table gives the codes", () => {
  assert.deepEqual(codesOf(README), ['SRV', 'DRV']);
});

test('a rule is read with its plan mark and its old ids', () => {
  const rules = rulesOf([{ name: 'server.md', text: SERVER }]);
  assert.deepEqual(rules.get('DRV-1'), { file: 'server.md', planned: '0.19', also: ['J1', 'S3.4'], count: 1 });
  assert.deepEqual(rules.get('DRV-2'), { file: 'server.md', planned: null, also: [], count: 1 });
  assert.equal(rules.size, 3);
});

test('an id cited with no rule is a finding, and so is a rule defined twice', () => {
  const twice = SERVER.replace('### DRV-2 Rebuilds wait', '### DRV-1 Rebuilds wait');
  const found = findings(tree(twice));
  assert.ok(found.includes('cite SRV-9 in server.md: no rule'), found.join('\n'));
  assert.ok(found.includes('rule DRV-1: defined 2 times'), found.join('\n'));
  assert.equal(found.filter((f) => f.startsWith('cite DRV-1') || f.startsWith('cite SRV-1 ')).length, 0, found.join('\n'));
});

test("an item its version's Order does not name is a finding; a child bullet and a title across lines are not", () => {
  const found = findings(tree());
  assert.ok(found.includes('order 0.20.md: *Its second half* not in its Order'), found.join('\n'));
  assert.equal(found.filter((f) => f.startsWith('order ')).length, 1, found.join('\n'));
});

test('a plan mark naming a version that does not hold the rule, while another does, is a finding', () => {
  const found = findings(tree());
  // DRV-1 is held by 0.19 (J1) and 0.20 (S3.4): its mark names one of them, no finding.
  assert.equal(found.filter((f) => f.startsWith('planned DRV-1')).length, 0, found.join('\n'));
  // SRV-1 says 0.20 and 0.20 names it: no finding. Moved to 0.21's file only, it is one.
  const moved = { ...tree(), versions: [...tree().versions.slice(0, 1), { name: '0.21.md', version: '0.21', text: '# 0.21\n\n- *X*: SRV-1.\n' }] };
  assert.ok(findings(moved).includes('planned SRV-1: says 0.20, held by 0.21'), findings(moved).join('\n'));
  // A rule with no mark is not judged.
  assert.equal(found.filter((f) => f.startsWith('planned DRV-2')).length, 0);
});

// The audit of 2026-12-10: 24 marks named a version no version file held (rules of later themes marked 0.20), and 17 named
// 0.19 after it shipped; the check saw neither.
const marked = (...rules) =>
  SERVER.replace('## History', [...rules.flatMap(([id, mark]) => [`### ${id} Kept`, '', `Planned: ${mark}`, '']), '## History'].join('\n'));

test('a plan mark no version file holds is a finding; a theme not yet numbered is not judged', () => {
  const found = findings(tree(marked(['DRV-3', '0.20.'], ['DRV-4', 'later (Interface text).'])));
  assert.ok(found.includes('planned DRV-3: says 0.20, held by none'), found.join('\n'));
  assert.equal(found.filter((f) => f.startsWith('planned DRV-4')).length, 0, found.join('\n'));
});

test('a plan mark naming a version already shipped is a finding, a point release by its own number', () => {
  const v19 = ['# 0.19', '', '- *First half*: J1 (DRV-1), DRV-3, DRV-4.', ''].join('\n');
  const t = tree(marked(['DRV-3', '0.19.2.'], ['DRV-4', '0.19.1.']));
  const found = findings({ ...t, versions: [{ name: '0.19.md', version: '0.19', text: v19 }, t.versions[1]], version: '0.19.1' });
  assert.ok(found.includes('planned DRV-1: says 0.19, shipped in 0.19.1'), found.join('\n'));
  assert.ok(found.includes('planned DRV-4: says 0.19.1, shipped in 0.19.1'), found.join('\n'));
  assert.equal(found.filter((f) => f.startsWith('planned DRV-3') || f.startsWith('planned SRV-1')).length, 0, found.join('\n'));
  // With no version given, nothing is judged shipped.
  assert.equal(findings(t).filter((f) => f.includes('shipped')).length, 0);
});

test('a mark of a later point release not yet numbered (0.19.x) waits until the next version ships', () => {
  const v19 = ['# 0.19', '', '- *First half*: J1 (DRV-1), DRV-3.', ''].join('\n');
  const t = tree(marked(['DRV-3', '0.19.x, after 0.19.0.']));
  const at = (version) => findings({ ...t, versions: [{ name: '0.19.md', version: '0.19', text: v19 }, t.versions[1]], version }).filter((f) => f.startsWith('planned DRV-3'));
  assert.deepEqual(at('0.19.0'), [], 'its version has shipped, its point releases have not');
  assert.deepEqual(at('0.19.4'), []);
  assert.deepEqual(at('0.20.0'), ['planned DRV-3: says 0.19.x, shipped in 0.20.0']);
});

// The audit of 2026-12-10 (I10): 0.20's file named CPY-7 only in "B11 Moved out: … (CPY-7 …)", and the check read that as
// holding it. A note of what moved out, or a paragraph of what is out of a version, holds nothing; its children neither.
const withoutSrv1 = (...lines) =>
  V20.replace('- *Whole-stack health*: SRV-1.', ['- *Whole-stack health*: none yet.', ...lines].join('\n')).replace(' settled* (SRV-1).', ' settled*.');
const heldBy = (v20) => findings(tree(SERVER, v20)).filter((f) => f.startsWith('planned SRV-1'));

test('a note of what moved out holds no rule, nor a paragraph of what is out, nor their children', () => {
  const none = ['planned SRV-1: says 0.20, held by none'];
  assert.deepEqual(heldBy(withoutSrv1('- **B11** Moved out: *X* is 0.21\'s (SRV-1; the owner).')), none);
  assert.deepEqual(heldBy(withoutSrv1('- *X*, moved out to a later theme (the owner, by question:', '  SRV-1 with it).')), none);
  assert.deepEqual(heldBy(withoutSrv1('  - Moved out (the owner, "what is essential"): flakes to 0.21,', '    - *Y*: SRV-1.')), none);
  assert.deepEqual(heldBy(withoutSrv1('', 'Out of 0.20 (the owner, the review): Fresh and SRV-1', 'form a later theme.', '')), none);
});

test('a rule named beside a note of what moved out is still held', () => {
  assert.deepEqual(heldBy(withoutSrv1('- *X*: SRV-1; the rest moved out (the owner).')), []);
  assert.deepEqual(heldBy(withoutSrv1('- **B11** Moved out: *Z* (the owner).', '- *X*: SRV-1.')), []);
  assert.deepEqual(heldBy(withoutSrv1('', 'Out of 0.20: Fresh.', '', 'Kept: SRV-1.')), []);
});

// A point release's items live in the runway's point-release list, docs/plans.md (decision 0112, amended 2026-12-04), not in
// a version file: a rule marked for one is held by that release's entry there (the owner, 2026-12-24, by question).
const PLANS = [
  '# Plans',
  '',
  '### For a point release (from 0.19\'s release branch)',
  '',
  '- **0.20.1, decided** (the owner, 2026-12-21: a fix): repeat in a lane (DRV-3).',
  '  Red first.',
  '',
  '- **0.20.2, decided** (the owner): the other half, written once on the moved code',
  '  and held there (DRV-4).',
  '',
  '### Later, in rough order',
  '',
  '- **The tape engine on every device**: DRV-5 and DRV-6.',
  '',
].join('\n');
const planned = (plans, ...rules) => findings({ ...tree(marked(...rules)), plans }).filter((f) => f.startsWith('planned DRV-'));

test("a point release's mark is held by that release's entry in the runway's point-release list", () => {
  assert.deepEqual(planned(PLANS, ['DRV-3', '0.20.1.']), []);
  // The entry's lines under its first are its own.
  assert.deepEqual(planned(PLANS, ['DRV-4', '0.20.2.']), []);
  // Given no plans, the same mark is held by none.
  assert.deepEqual(planned(undefined, ['DRV-3', '0.20.1.']), ['planned DRV-3: says 0.20.1, held by none']);
});

test("another release's entry, a theme's bullet or a version's mark is not that release's: each a finding", () => {
  assert.deepEqual(planned(PLANS, ['DRV-4', '0.20.1.']), ['planned DRV-4: says 0.20.1, held by 0.20.2']);
  assert.deepEqual(planned(PLANS, ['DRV-5', '0.20.1.']), ['planned DRV-5: says 0.20.1, held by none']);
  assert.deepEqual(planned(PLANS, ['DRV-3', '0.20.']), ['planned DRV-3: says 0.20, held by 0.20.1']);
});

test('an id the plans cite with no rule is a finding', () => {
  const found = findings({ ...tree(), plans: `${PLANS}\n- **0.20.3, decided**: SRV-9 again.\n` });
  assert.ok(found.includes('cite SRV-9 in plans.md: no rule'), found.join('\n'));
  assert.equal(found.filter((f) => f.startsWith('cite DRV-')).length, 4, found.join('\n'));
});

test('the list held: a new finding fails, one gone asks to be dropped, the same passes', () => {
  assert.deepEqual(judge(['a', 'b'], ['a', 'b']), []);
  assert.deepEqual(judge(['a'], ['a', 'c']), ['new: c']);
  assert.deepEqual(judge(['a', 'b'], ['a']), ['gone: b (drop it: plan.mjs shrink)']);
});

// SRV-15: SRV-9's window and the start check's vectors (tests/vectors/opening.json) say the same.
const srv9 = (versions) => ({
  name: 'server.md',
  text: `# The server\n\n### SRV-9 0.20 opens what came before\n\n0.20 opens data a ${versions} Cratarr wrote.\n\nPlanned: 0.20.\n\n- **Given:** an install last run on 0.17.\n`,
});
const vector = (version, expect) => ({ name: version, version, expect });
const opening = { vectors: [vector('0.18.12', 'upgrade'), vector('0.19.0', 'upgrade'), vector('0.17.0', 'stop'), { name: 'fresh', version: null, expect: 'fresh' }] };

test('the window SRV-9 states and the vectors in step: no finding', () => {
  assert.deepEqual(windowFindings([srv9('0.18.x or 0.19.x')], opening), []);
});

test('a window moved in SRV-9 alone: each version the two disagree on is a finding', () => {
  assert.deepEqual(windowFindings([srv9('0.19.x or 0.20.x')], opening), [
    'window 0.18: a vector opens it, SRV-9 does not name it',
    'window 0.18: the version below the window, no vector stops it',
    'window 0.20: SRV-9 names it, no vector opens it',
  ]);
});

test('no vectors, or no window in SRV-9: a finding each', () => {
  assert.deepEqual(windowFindings([srv9('0.18.x or 0.19.x')], null), ['window: no start check vectors (tests/vectors/opening.json)']);
  assert.deepEqual(windowFindings([{ name: 'server.md', text: '# The server\n' }], opening), ['window: no SRV-9 rule naming versions as 0.18.x']);
});

test('the tree without vectors given is not judged on its window', () => {
  assert.equal(findings(tree()).filter((f) => f.startsWith('window')).length, 0);
});
