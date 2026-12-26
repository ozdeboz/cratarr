// The times of builds and checks made by hand (scripts/timed.sh): each a line of one file a machine, read with the gate's own
// by scripts/gate/history.mjs.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { byHand } from './history.mjs';

const TIMED = fileURLToPath(new URL('../timed.sh', import.meta.url)).replaceAll('\\', '/');
const fresh = () => join(mkdtempSync(join(tmpdir(), 'timed-')), 'kept', 'times.tsv').replaceAll('\\', '/');
const timed = (file, ...args) => spawnSync('sh', [TIMED, ...args], { encoding: 'utf8', timeout: 60_000, env: { ...process.env, TIMES: file } });

test("a piece of work writes one line, and answers its own output and status", () => {
  const file = fresh();
  const ok = timed(file, 'dev-instance', 'image', 'sh', '-c', 'echo built; sleep 1');
  assert.deepEqual([ok.status, ok.stdout], [0, 'built\n']);
  assert.equal(timed(file, 'dev-instance', 'image', 'sh', '-c', 'exit 7').status, 7);
  assert.ok(existsSync(file), 'its folder made with it');
  const lines = readFileSync(file, 'utf8').trimEnd().split('\n').map((l) => l.split('\t'));
  assert.deepEqual(lines.map((l) => [l[2], l[3], l[5]]), [['dev-instance', 'image', '0'], ['dev-instance', 'image', '7']]);
  assert.match(lines[0][0], /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
  const [time, ...rest] = byHand(readFileSync(file, 'utf8'));
  assert.deepEqual([time.name, rest.length], ['dev-instance image', 0], 'as the history reads it: the failed one is no time');
  assert.ok(time.seconds >= 1 && time.seconds < 30, `${time.seconds} s`);
});

test('work whose time cannot be kept is done all the same', () => {
  // A folder stands where the file would.
  const taken = mkdtempSync(join(tmpdir(), 'timed-')).replaceAll('\\', '/');
  const r = timed(taken, 'a', 'b', 'sh', '-c', 'echo done; exit 3');
  assert.deepEqual([r.status, r.stdout], [3, 'done\n']);
  assert.match(r.stderr, /its time is not kept/);
});
