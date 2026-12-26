// One machine, one heavy job (scripts/gate/heavy-lock.sh; the dev cycle's audit, theme 9): the lock lived in a past
// session's temporary folder, which the system empties, no one checked that its holder still ran (a stopped run's lock
// cost about 6 h), and the gate took none. Here: taken by one, refused to another while its holder runs, freed only by its
// holder, and taken over from a holder that is gone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const LOCK = fileURLToPath(new URL('./heavy-lock.sh', import.meta.url)).replaceAll('\\', '/');
const fresh = () => join(mkdtempSync(join(tmpdir(), 'heavy-')), 'heavy.lock').replaceAll('\\', '/');
const sh = (lock, script) => {
  const r = spawnSync('bash', ['-c', `. '${LOCK}'\nHEAVY_LOCK='${lock}'\n${script}`], { encoding: 'utf8', timeout: 60_000 });
  return r.stdout + r.stderr;
};

test('taken by one; its file names its holder', () => {
  const lock = fresh();
  assert.match(sh(lock, 'heavy_take "gate abc" 0; echo "rc=$?"; cat "$HEAVY_LOCK"'), /rc=0[\s\S]*pid=\d+ gate abc/);
});

test('refused to another while its holder runs, with who holds it', () => {
  const lock = fresh();
  // A holder that runs: a shell's process, as a gate or rt.sh is.
  const out = sh(
    lock,
    'sleep 30 & h=$!; echo "pid=$h gate first" > "$HEAVY_LOCK"; heavy_take "rt second" 0; echo "rc=$?"; cat "$HEAVY_LOCK"; kill $h',
  );
  assert.match(out, /rc=1/, out);
  assert.match(out, /held by gate first/, out);
  assert.match(out, /pid=\d+ gate first\n/, 'the holder keeps it');
});

test('taken over from a holder that is gone', () => {
  const lock = fresh();
  // A process that ran and ended: its pid is free.
  const gone = spawnSync('bash', ['-c', 'echo $$'], { encoding: 'utf8' }).stdout.trim();
  writeFileSync(lock, `pid=${gone} rt stopped\n`);
  const out = sh(lock, 'heavy_take "gate next" 0; echo "rc=$?"; cat "$HEAVY_LOCK"');
  assert.match(out, /rc=0/, out);
  assert.match(out, /its holder is gone/, out);
  assert.match(out, /gate next/, out);
});

test('a holder that names no process is waited for, never taken over', () => {
  const lock = fresh();
  // An older script's line ("<lane> <run> <mode> <pid> <stamp>"): who holds it cannot be judged, so it is held.
  writeFileSync(lock, 'a-lane run test 1234 120000\n');
  const out = sh(lock, 'heavy_take "gate" 0; echo "rc=$?"; cat "$HEAVY_LOCK"');
  assert.match(out, /rc=1/, out);
  assert.match(out, /a-lane run test/, out);
});

test('freed only by its holder', () => {
  const lock = fresh();
  writeFileSync(lock, `pid=${process.pid} someone else\n`);
  sh(lock, 'heavy_free');
  assert.ok(existsSync(lock), "another's lock stays");
  const out = sh(
    lock,
    'rm -f "$HEAVY_LOCK"; heavy_take "mine" 0 && [ -e "$HEAVY_LOCK" ] && echo taken; heavy_free; [ -e "$HEAVY_LOCK" ] && echo kept || echo freed',
  );
  assert.match(out, /taken[\s\S]*freed/, out);
});

test('waits for a holder that ends, then takes it', () => {
  const lock = fresh();
  const out = sh(
    lock,
    '(heavy_take "first" 0; sleep 3; heavy_free) & sleep 1; HEAVY_POLL=1 heavy_take "second" 30; echo "rc=$?"; cat "$HEAVY_LOCK"; wait',
  );
  assert.match(out, /rc=0/, out);
  assert.match(out, /second/, out);
});
