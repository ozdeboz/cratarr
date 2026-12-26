// Known failures (known.mjs): a failed step's log against the list. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { entriesOf, lineOf, matching } from './known.mjs';

const LIST = JSON.parse(readFileSync(new URL('./known-failures.json', import.meta.url), 'utf8'));
const PROXY = ['1:30:06 AM [vite] http proxy error: /api/players', 'Error: connect ECONNREFUSED 127.0.0.1:8080', '    at TCPConnectWrap'].join('\n');
const SIGN_IN = 'not ok 3 - a crate is made\n  error: page.waitForURL: Timeout 20000ms exceeded.';
const ids = (step, log) => matching(entriesOf(LIST), step, log).map((e) => e.id);

test('the sign-in timing out with the page\'s proxy refused is the known environment failure', () => {
  assert.deepEqual(ids('browser', `${SIGN_IN}\n-- the page's log, its end:\n${PROXY}`), ['page-proxy-refused']);
  assert.deepEqual(ids('contract', `${PROXY}\r\n${SIGN_IN}`), ['page-proxy-refused'], 'the contract run too, Windows line ends or not');
});

test('one sign alone is no match, nor a step the entry does not read', () => {
  assert.deepEqual(ids('browser', SIGN_IN), [], 'a sign-in timing out alone may be the change');
  assert.deepEqual(ids('browser', PROXY), []);
  assert.deepEqual(ids('page', `${SIGN_IN}\n${PROXY}`), []);
});

test('a compiler or a linker killed from outside is the environment, never a test', () => {
  for (const log of [
    'error: could not compile `cratarr-app` (lib test)\n\nCaused by:\n  process didn\'t exit successfully: `rustc --crate-name app` (signal: 9, SIGKILL: kill)',
    '  = note: collect2: fatal error: ld terminated with signal 9 [Killed]\n          compilation terminated.',
    'ERROR: failed to solve: process "/bin/sh -c cargo build" did not complete successfully: exit code: 137',
  ]) {
    assert.deepEqual(ids('server-tests', log), ['killed-from-outside'], log);
    assert.deepEqual(ids('image', log), ['killed-from-outside'], log);
  }
  assert.deepEqual(ids('server-tests', 'test a_killed_run_is_said ... FAILED\nprocess exited: signal: 6, SIGABRT'), []);
});

test("a match's line names it, its cause and what to do, indented under its step", () => {
  const [e] = entriesOf(LIST);
  assert.ok(e, 'the list read, its first entry the sign-in one');
  assert.equal(lineOf(e), `  known page-proxy-refused environment: ${e.do}`);
});

test('an entry out of shape is refused: no sign, a sign not a regular expression, an unknown cause, an id twice', () => {
  const one = { id: 'x', steps: ['browser'], signs: ['a'], cause: 'test', do: 'again' };
  assert.equal(entriesOf({ known: [one] }).length, 1);
  assert.throws(() => entriesOf({ known: [{ ...one, signs: [] }] }), /x: no sign/);
  assert.throws(() => entriesOf({ known: [{ ...one, signs: ['('] }] }), /x: a sign is no regular expression/);
  assert.throws(() => entriesOf({ known: [{ ...one, cause: 'weather' }] }), /x: cause weather/);
  assert.throws(() => entriesOf({ known: [one, one] }), /x: twice/);
});

test("the gate names a failed step's known failures in its summary", () => {
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  const step = gate.slice(gate.indexOf('\nstep() {'), gate.indexOf('\n}\n', gate.indexOf('\nstep() {')));
  assert.match(step, /scripts\/gate\/known\.mjs "\$name" "\$OUT\/\$name\.log"/);
  assert.match(step, /tee -a "\$OUT\/summary"/);
});
