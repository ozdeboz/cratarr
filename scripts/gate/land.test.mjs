// Nothing lands untested (docs/plans.md, "The gate after the week of 2026-12-15"): an update of a protected branch to a
// tree whose gate note has no passed landing is refused, however it is made (a merge, a fast-forward, a reset, update-ref,
// a rebase, a push), unless the owner's override is given; a note carries to a tree whose diff from a proven parent is
// prose, once the steps reading prose (privacy, plan) are green on it. Deletions and refs outside the protected ones pass.
// Here a repository of the test's own, its notes written by the test, the privacy check standing in.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { landable, prose, required } from './tiers.mjs';

const HERE = (path) => fileURLToPath(new URL(path, import.meta.url));
// Every step a landing can require, the triggered ones too: a proven note, whatever the base's diff reaches.
const STEPS_GREEN = required('landing', ['(no base)']).map((step) => `${step} 0 1s`).join('\n');
// A landing run's own block: its browser and routes count only there (tiers.mjs ranInLastProof).
const PROVEN = `landing 2026-12-19T00:00:00Z test\n${STEPS_GREEN}`;
const READ_PROSE = 'secrets 0 1s\ncommits 0 1s\nprivacy 0 1s\nplan 0 1s';

/** A repository with the landing's hooks and scripts, a base commit on main proven for landing, and release/0.1 made
 * before the hooks: its git, a commit maker and a prover. */
function repo() {
  const dir = mkdtempSync(join(tmpdir(), 'land-')).replaceAll('\\', '/');
  const put = (path, text) => {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), text);
  };
  const copy = (from, to, exec = false) => {
    mkdirSync(dirname(join(dir, to)), { recursive: true });
    copyFileSync(HERE(from), join(dir, to));
    if (exec) chmodSync(join(dir, to), 0o755);
  };
  copy('./tiers.mjs', 'scripts/gate/tiers.mjs');
  copy('./reach.mjs', 'scripts/gate/reach.mjs');
  copy('./landable.sh', 'scripts/gate/landable.sh');
  copy('../hooks/reference-transaction', 'scripts/hooks/reference-transaction', true);
  copy('../hooks/landing-run.sh', 'scripts/hooks/landing-run.sh');
  copy('../hooks/pre-push', 'scripts/hooks/pre-push', true);
  // The privacy check standing in: these tests are the landing's, and the real one builds its checker.
  put('scripts/hooks/privacy-run.sh', 'privacy_run() { cat >/dev/null; return 0; }\n');
  put('server/a.rs', 'fn a() {}\n');
  put('docs/notes.md', 'Notes.\n');
  const git = (args, env = {}) => {
    const r = spawnSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@invalid', ...args], {
      encoding: 'utf8',
      env: { ...process.env, ...env },
      timeout: 60_000,
    });
    return { status: r.status, out: `${r.stdout ?? ''}${r.stderr ?? ''}` };
  };
  const sha = (rev) => git(['rev-parse', rev]).out.trim();
  const commit = (path, text) => {
    put(path, text);
    git(['add', '-A']);
    git(['commit', '-q', '-m', `change ${path}`]);
    return sha('HEAD');
  };
  const prove = (rev, note = PROVEN) => git(['notes', '--ref=gate', 'add', '-f', '-m', note, `${rev}^{tree}`]);
  git(['init', '-q', '-b', 'main']);
  git(['add', '-A']);
  git(['commit', '-q', '-m', 'base']);
  git(['branch', 'release/0.1']);
  git(['config', 'core.hooksPath', 'scripts/hooks']);
  prove('main');
  return { dir, git, sha, commit, prove, base: sha('main') };
}

test('a tree lands on its own proof, or on a parent proof across prose its readers have read', () => {
  assert.deepEqual(landable(PROVEN, ['server/a.rs'], []), { left: [], from: null });
  assert.deepEqual(landable(STEPS_GREEN, ['server/a.rs'], []).left, ['browser', 'routes'], 'steps run apart are no proof');
  const docs = [{ note: PROVEN, changes: ['docs/plans.md'] }];
  assert.deepEqual(landable('', ['docs/plans.md'], docs).left, ['secrets', 'commits', 'privacy', 'plan'], 'what reads prose reruns');
  assert.deepEqual(landable(READ_PROSE, ['docs/plans.md'], docs), { left: [], from: 0 });
  assert.notDeepEqual(landable(READ_PROSE, ['server/a.rs'], [{ note: PROVEN, changes: ['server/a.rs'] }]).left, []);
  assert.notDeepEqual(landable(READ_PROSE, ['docs/plans.md'], [{ note: '', changes: ['docs/plans.md'] }]).left, []);
  assert.notDeepEqual(landable(READ_PROSE, ['docs/plans.md'], [{ note: STEPS_GREEN, changes: ['docs/plans.md'] }]).left, []);
  assert.ok(prose(['README.md']) && prose(['docs/plans.md']), 'Markdown no test step reads');
  for (const read of ['docs/whats-new-0.20.md', 'CONTRIBUTING.md', 'docs/reference/spec/server.md', 'server/a.rs']) {
    assert.ok(!prose([read]), `${read} is read by a test step`);
  }
});

test('a merge of an unproven tree onto a protected branch is refused, a proven one lands', () => {
  const { git, sha, commit, prove, base } = repo();
  git(['switch', '-q', '-c', 'work']);
  const work = commit('server/a.rs', 'fn a() { 1; }\n');
  git(['switch', '-q', 'main']);
  const merged = git(['merge', '--no-ff', '-m', 'merge work', 'work']);
  assert.notEqual(merged.status, 0, merged.out);
  assert.match(merged.out, /landing: refs\/heads\/main/);
  assert.equal(sha('main'), base, 'main stays');
  git(['reset', '-q', '--hard', 'main']);
  prove(work);
  const ff = git(['merge', '-q', '--ff-only', 'work']);
  assert.equal(ff.status, 0, ff.out);
  assert.equal(sha('main'), work);
});

test('a fast-forward, a reset, update-ref and a rebase are each refused to an unproven commit', () => {
  const { git, sha, commit, base } = repo();
  git(['switch', '-q', '-c', 'work']);
  commit('server/a.rs', 'fn a() { 2; }\n');
  git(['switch', '-q', 'main']);
  const tries = [
    ['merge', '-q', '--ff-only', 'work'],
    ['reset', '-q', '--hard', 'work'],
    ['update-ref', 'refs/heads/main', 'work'],
    ['rebase', '-q', 'work'],
  ];
  for (const args of tries) {
    const r = git(args);
    assert.notEqual(r.status, 0, `${args.join(' ')}: ${r.out}`);
    assert.equal(sha('main'), base, `${args.join(' ')}: main stays`);
    git(['rebase', '--abort']);
    git(['switch', '-q', '-f', 'main']);
  }
});

test('a prose change on a proven tree carries once privacy and plan read it; code does not', () => {
  const { git, sha, commit, prove } = repo();
  git(['switch', '-q', '-c', 'wording']);
  const wording = commit('docs/notes.md', 'Notes, reworded.\n');
  git(['switch', '-q', 'main']);
  const unread = git(['merge', '-q', '--ff-only', 'wording']);
  assert.notEqual(unread.status, 0, unread.out);
  assert.match(unread.out, /privacy/);
  assert.match(unread.out, /plan/);
  prove(wording, READ_PROSE);
  const read = git(['merge', '-q', '--ff-only', 'wording']);
  assert.equal(read.status, 0, read.out);
  assert.equal(sha('main'), wording);
  git(['switch', '-q', '-c', 'code']);
  const code = commit('server/a.rs', 'fn a() { 3; }\n');
  prove(code, READ_PROSE);
  git(['switch', '-q', 'main']);
  const refused = git(['merge', '-q', '--ff-only', 'code']);
  assert.notEqual(refused.status, 0, refused.out);
  assert.equal(sha('main'), wording);
});

test("the owner's override lets an update through, its words kept on the tree's note", () => {
  const { git, sha, commit } = repo();
  git(['switch', '-q', '-c', 'work']);
  const work = commit('server/a.rs', 'fn a() { 4; }\n');
  const r = git(['update-ref', 'refs/heads/main', work], { GATE_LAND_OVERRIDE: 'the owner, by question' });
  assert.equal(r.status, 0, r.out);
  assert.equal(sha('main'), work);
  assert.match(git(['notes', '--ref=gate', 'show', `${work}^{tree}`]).out, /landing-override .*the owner, by question/);
});

test('a deletion and the refs outside the protected ones pass untouched', () => {
  const { git, sha, commit, base } = repo();
  git(['switch', '-q', '-c', 'work']);
  const work = commit('server/a.rs', 'fn a() { 5; }\n');
  assert.equal(git(['branch', '-D', 'release/0.1']).status, 0, 'a protected branch deleted');
  assert.equal(git(['update-ref', 'refs/peer/x', work]).status, 0, 'a fetch into refs/peer');
  assert.equal(git(['branch', 'feature', work]).status, 0, 'a branch of no one');
  git(['config', 'cratarr.landedRefs', 'refs/heads/landed']);
  assert.equal(git(['update-ref', 'refs/heads/main', work]).status, 0, 'main is not protected once the globs say otherwise');
  assert.notEqual(git(['update-ref', 'refs/heads/landed', work]).status, 0, 'the glob given is');
  assert.notEqual(sha('main'), base);
});

test('a push to a protected branch of a remote refuses an unproven commit', () => {
  const { dir, git, commit, prove } = repo();
  const remote = `${dir}-remote.git`;
  spawnSync('git', ['init', '-q', '--bare', remote]);
  git(['switch', '-q', '-c', 'work']);
  const work = commit('server/a.rs', 'fn a() { 6; }\n');
  const refused = git(['push', '-q', remote, 'work:refs/heads/main']);
  assert.notEqual(refused.status, 0, refused.out);
  assert.match(refused.out, /landing: refs\/heads\/main/);
  prove(work);
  const pushed = git(['push', '-q', remote, 'work:refs/heads/main']);
  assert.equal(pushed.status, 0, pushed.out);
});
