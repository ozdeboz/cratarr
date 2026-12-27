// What is gated is written down for whoever changes something, a person or an agent (the owner, 2026-12-26: "do we have the
// appropriate documentation for agents so that they know what will be gated?"): CONTRIBUTING.md's table has one line a step the
// gate has, and AGENTS.md, which coding agents read by themselves, leads there. A step added with no line, or a line whose step
// is gone, fails here. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { STEPS } from './tiers.mjs';

const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

/** The steps CONTRIBUTING.md's table names, a row each: `| `step` | ... |` under "What is checked". */
function rows(text) {
  const at = text.indexOf('\n### What is checked\n');
  if (at < 0) return [];
  const rest = text.slice(at + 1);
  const end = rest.slice(4).search(/^##/m);
  return [...(end < 0 ? rest : rest.slice(0, end + 4)).matchAll(/^\| `([a-z-]+)` \|/gm)].map((m) => m[1]);
}

test('CONTRIBUTING.md has one line for each step of the gate, and none for a step that is gone', () => {
  assert.deepEqual(rows(read('CONTRIBUTING.md')).sort(), [...STEPS].sort());
});

test('AGENTS.md leads an agent to that table', () => {
  assert.match(read('AGENTS.md'), /\]\(CONTRIBUTING\.md#what-is-checked\)/);
});
