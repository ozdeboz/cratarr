// A release published to GitHub (the owner, 2026-12-14, by question): one snapshot commit on main, its tree the version
// tag's, a fast-forward of GitHub's main, its tree proven for the release tier; and the tag by its name. Hand-written cases.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { planOf } from './publish.mjs';

const MAIN = { sha: 'a'.repeat(40), tree: '1'.repeat(40) };
const TREE = '2'.repeat(40);
const published = new Map([['v0.17.0', MAIN.sha]]);

test('a new release: a snapshot of its tree on GitHub main, then main and its tag pushed', () => {
  assert.deepEqual(planOf({ tag: 'v0.19.6', tagTree: TREE, main: MAIN, remoteTags: published, proven: true }), {
    make: { parent: MAIN.sha, tree: TREE, message: 'Cratarr 0.19.6' },
    at: null,
    refs: ['refs/heads/main', 'refs/tags/v0.19.6'],
  });
});

test('main already carries its tree: only the tag, on that commit', () => {
  const main = { sha: MAIN.sha, tree: TREE };
  assert.deepEqual(planOf({ tag: 'v0.19.5', tagTree: TREE, main, remoteTags: published, proven: true }), {
    make: null,
    at: MAIN.sha,
    refs: ['refs/tags/v0.19.5'],
  });
});

test('a tree not proven for the release tier is refused', () => {
  const plan = planOf({ tag: 'v0.19.6', tagTree: TREE, main: MAIN, remoteTags: published, proven: false });
  assert.match(plan.refuse, /not proven for the release tier/);
});

test('only a version tag is published', () => {
  for (const tag of ['v0.19', 'release/0.19.6', 'vnext', '0.19.6']) {
    assert.match(planOf({ tag, tagTree: TREE, main: MAIN, remoteTags: published, proven: true }).refuse, /not a version's tag/, tag);
  }
});

test('a version not above every published one is refused, so main never goes back', () => {
  const later = new Map([['v0.17.0', MAIN.sha], ['v0.19.5', 'b'.repeat(40)]]);
  for (const tag of ['v0.19.4', 'v0.18.12', 'v0.9.99']) {
    assert.match(planOf({ tag, tagTree: TREE, main: MAIN, remoteTags: later, proven: true }).refuse, /not above v0\.19\.5/, tag);
  }
  assert.equal(planOf({ tag: 'v0.19.10', tagTree: TREE, main: MAIN, remoteTags: later, proven: true }).refuse, undefined);
});

test('a tag GitHub already holds: done where it is on main, else refused', () => {
  const main = { sha: MAIN.sha, tree: TREE };
  const done = new Map([['v0.19.5', MAIN.sha]]);
  assert.match(planOf({ tag: 'v0.19.5', tagTree: TREE, main, remoteTags: done, proven: true }).done, /already published/);
  const elsewhere = new Map([['v0.19.5', 'c'.repeat(40)]]);
  assert.match(planOf({ tag: 'v0.19.5', tagTree: TREE, main, remoteTags: elsewhere, proven: true }).refuse, /another commit/);
});

test('GitHub with no main is refused: a release is a fast-forward of it', () => {
  assert.match(planOf({ tag: 'v0.19.6', tagTree: TREE, main: null, remoteTags: new Map(), proven: true }).refuse, /no main/);
});
