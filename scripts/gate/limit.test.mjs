// A gate step's time limit (scripts/gate/limit.sh; the dev cycle's audit, theme 12: the edits step hung 7,012 s until WSL
// crashed, and no step had a limit). A step over its limit is stopped with what it started, and answers 124; one within it
// answers its own status.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const LIMIT = fileURLToPath(new URL('./limit.sh', import.meta.url)).replaceAll('\\', '/');

const run = (script) => {
  const start = Date.now();
  const r = spawnSync('bash', ['-c', `. '${LIMIT}'\n${script}`], { encoding: 'utf8', timeout: 60_000 });
  return { out: r.stdout + r.stderr, seconds: (Date.now() - start) / 1000 };
};

test('a step within its limit answers its own status', () => {
  assert.match(run('run_limited 30 true; echo "rc=$?"').out, /rc=0/);
  assert.match(run('run_limited 30 false; echo "rc=$?"').out, /rc=1/);
  assert.match(run('f() { return 7; }; run_limited 30 f; echo "rc=$?"').out, /rc=7/);
});

test('a step over its limit is stopped, with what it started, and answers 124', () => {
  // The step a function, as gate.sh's are, which starts a child of its own and waits on it.
  const { out, seconds } = run('f() { sleep 40 & wait; }; run_limited 2 f; echo "rc=$?"');
  assert.match(out, /rc=124/, out);
  assert.match(out, /over its limit of 2 s/, out);
  assert.ok(seconds < 20, `stopped at its limit, not the child's end (${seconds} s)`);
});

test("a stopped step's child is gone too", () => {
  const { out } = run(
    `f() { sleep 40 & echo $! > "$T/child"; wait; }; T=$(mktemp -d); run_limited 2 f >/dev/null 2>&1; sleep 1; ` +
      `if [ ! -s "$T/child" ]; then echo no-child; elif kill -0 "$(cat "$T/child")" 2>/dev/null; then echo child-alive; else echo child-gone; fi`,
  );
  assert.match(out, /child-gone/, out);
});
