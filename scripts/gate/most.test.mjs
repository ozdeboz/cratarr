// The most memory in use while a gate step runs (scripts/gate/most.sh). The gate holds the machine's one heavy job, so what is
// in use meanwhile is the step's and what the machine had anyway.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const MOST = fileURLToPath(new URL('./most.sh', import.meta.url)).replaceAll('\\', '/');
const run = (script) => {
  const r = spawnSync('bash', ['-c', `. '${MOST}'\nMOST_POLL=1\nT=$(mktemp -d)\n${script}`], { encoding: 'utf8', timeout: 60_000 });
  return r.stdout + r.stderr;
};
/** A stand-in for /proc/meminfo with this much available of 1000 MB. */
const said = (mb) => `printf 'MemTotal: 1024000 kB\\nMemFree: 1024 kB\\nMemAvailable: %s kB\\n' ${mb * 1024} > "$T/info"`;

test('the most in use is kept, not the last', () => {
  const out = run(`${said(600)}\nMOST_INFO="$T/info" most_watch "$T/most" & w=$!\nsleep 2.5\n${said(200)}\nsleep 2.5\n${said(700)}\nsleep 2.5\nkill $w\ncat "$T/most"`);
  assert.equal(out.trim(), '800');
});

test('a system that does not say its memory leaves nothing', () => {
  assert.equal(run('MOST_INFO="$T/none" most_watch "$T/most" & wait $!\n[ -e "$T/most" ] && echo kept || echo nothing').trim(), 'nothing');
});

test('the watch ends with the shell that began it', () => {
  // The gate stopped from outside: its shell gone, with no word to the watch.
  const out = run(`${said(600)}\nbash -c '. "${MOST}"; MOST_POLL=1 MOST_INFO="'"$T"'/info" most_watch "'"$T"'/most" >/dev/null 2>&1 & echo $! > "'"$T"'/pid"; sleep 1.5'\nsleep 3\nif [ ! -s "$T/most" ]; then echo never-watched; elif kill -0 "$(cat "$T/pid")" 2>/dev/null; then echo still-there; else echo gone; fi`);
  assert.equal(out.trim(), 'gone');
});
