// web/e2e/signinGuard.mjs: the browser suite fails fast once a sign-in has failed (the owner, 2026-12-11).
import assert from 'node:assert/strict';
import { mkdtempSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { guarded } from '../../web/e2e/signinGuard.mjs';

const marker = () => join(mkdtempSync(join(tmpdir(), 'signin-guard-')), 'broken');

test('a sign-in that failed once fails every later one at once, naming the first', async () => {
  const m = marker();
  await assert.rejects(guarded(m, async () => { throw new Error('page.waitForURL: Timeout 20000ms exceeded.\n  at signInOnly'); }), /Timeout 20000ms/);
  let tried = false;
  await assert.rejects(guarded(m, async () => { tried = true; }), /failed earlier in this run, so not tried: page\.waitForURL: Timeout 20000ms exceeded\.$/);
  assert.equal(tried, false);
});

test('a sign-in that works leaves nothing kept', async () => {
  const m = marker();
  assert.equal(await guarded(m, async () => 'in'), 'in');
  assert.equal(existsSync(m), false);
});

test('with no file named, a failure is its own', async () => {
  await assert.rejects(guarded(undefined, async () => { throw new Error('no'); }), /^Error: no$/);
  assert.equal(await guarded(undefined, async () => 2), 2);
});
