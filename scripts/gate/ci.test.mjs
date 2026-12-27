// GitHub's own run (.github/workflows/ci.yml) names the gate's steps it runs, on a clone of the public line: one commit a
// release, no history before it and no list of private words. A step that needs either can't answer there, so every run is red
// whatever the code is (0.20.0's snapshot, 2026-12-26: its nine other steps green). Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { STEPS } from './tiers.mjs';

/** What a public clone hasn't: the step, and what it reads. */
const NEEDS_THE_HOUSE = { privacy: 'the list of private words and the history since its baseline' };

/** The steps the workflow's own command runs. */
function stepsOf(text) {
  return [...text.matchAll(/^\s*- run: sh scripts\/gate\.sh steps ([a-z,-]+)\s*$/gm)].flatMap((m) => m[1].split(','));
}

test("GitHub's run names steps the gate has, none that needs what a public clone hasn't", () => {
  const steps = stepsOf(readFileSync(new URL('../../.github/workflows/ci.yml', import.meta.url), 'utf8').replaceAll('\r\n', '\n'));
  assert.ok(steps.length > 0, 'the workflow runs the gate by steps');
  assert.deepEqual(steps.filter((s) => !STEPS.includes(s)), [], 'steps the gate has');
  assert.deepEqual(steps.filter((s) => s in NEEDS_THE_HOUSE), [], "left to the landing and the pre-push hook, on the project's own machines");
});

test("GitHub's run asks what needs no list: no secret in the commits, and their form", () => {
  const steps = stepsOf(readFileSync(new URL('../../.github/workflows/ci.yml', import.meta.url), 'utf8').replaceAll('\r\n', '\n'));
  assert.deepEqual(['secrets', 'commits'].filter((s) => !steps.includes(s)), []);
});
