// The browser step's results in the gate note (browser.mjs). Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { envLine, linesOf, preflight, testsOf } from './browser.mjs';

// node's junit reporter, as `node --test --test-reporter=junit` writes it (Windows' file names too).
const JUNIT = `<?xml version="1.0" encoding="utf-8"?>
<testsuites>
	<testcase name="a crate is made" time="0.01" classname="test" file="/w/web/e2e/crates.e2e.mjs"/>
	<testsuite name="the queue" time="0.2" disabled="0" errors="0" tests="2" failures="1" skipped="0" hostname="h">
		<testcase name="a track &amp; its album" time="0.1" classname="test" file="C:\\w\\web\\e2e\\queue.e2e.mjs" failure="x">
			<failure type="testCodeFailure" message="no">[Error]</failure>
		</testcase>
		<testcase name="a later one" time="0.0" classname="test" file="/w/web/e2e/queue.e2e.mjs">
			<skipped type="skipped" message="true"/>
		</testcase>
	</testsuite>
	<!-- tests 3 -->
</testsuites>
`;
const ENV = 'env os=MINGW64_NT-10.0-26100 docker=29.1.0 node=24.22.1 vite=7.3.0 chromium=143.0.7499.4';

test("a JUnit report's tests by file and name, a failure marked, a skipped one left out", () => {
  assert.deepEqual(testsOf(JUNIT), [
    { file: 'crates.e2e.mjs', name: 'a crate is made', failed: false },
    { file: 'queue.e2e.mjs', name: 'the queue › a track & its album', failed: true },
  ]);
});

test("the environment's line, a version not known a question mark", () => {
  assert.equal(envLine({ os: 'MINGW64_NT-10.0-26100', docker: '29.1.0', node: '24.22.1', vite: '7.3.0', chromium: '143.0.7499.4' }), ENV);
  assert.equal(envLine({ os: 'Linux 7.0.0', docker: null, node: '24.22.1', vite: undefined, chromium: '' }), 'env os=Linux_7.0.0 docker=? node=24.22.1 vite=? chromium=?');
});

test('a run whose tests ran: its count, then each failed test', () => {
  assert.deepEqual(linesOf({ env: ENV, setup: null, junit: JUNIT }), [
    `  ${ENV}`,
    '  tests 2: 1 passed, 1 failed',
    '  failed queue.e2e.mjs › the queue › a track & its album',
  ]);
});

test("a setup failure is marked apart from a test's, and no report at all is one", () => {
  assert.deepEqual(linesOf({ env: ENV, setup: 'the server did not answer\n', junit: null }), [`  ${ENV}`, '  setup failed: the server did not answer']);
  assert.deepEqual(linesOf({ env: null, setup: null, junit: null }), ['  env ?', '  setup failed: no test ran']);
});

test('the browser run writes its report, and the gate reads a step\'s report into its lines', () => {
  const e2e = readFileSync(new URL('../browser-e2e.sh', import.meta.url), 'utf8');
  assert.match(e2e, /--test-reporter=junit --test-reporter-destination="\$REPORT\/junit\.xml"/);
  assert.match(e2e, /> "\$REPORT\/setup"/, 'a setup failure written apart');
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  const step = gate.slice(gate.indexOf('\nstep() {'), gate.indexOf('\n}\n', gate.indexOf('\nstep() {')));
  assert.match(step, /scripts\/gate\/browser\.mjs lines "\$OUT\/\$name-report"/);
});

// The browser and the routes in every proof (0.20's gate after the week of 2026-12-15, the owner 2026-12-19): the gate's
// browser runs use the Chromium playwright-core pins, installed on the machine that proves; missing, the step is red with the
// line that installs it, never a skip.
test("no pinned browser: red, saying the version playwright-core pins and the line that installs it", async () => {
  const pins = { core: '1.64.1', version: '143.0.7499.4' };
  const missing = await preflight(async () => {
    throw new Error("browserType.launch: Executable doesn't exist at ~/.cache/ms-playwright/chromium_headless_shell-1200");
  }, pins);
  assert.equal(missing.ok, false);
  assert.match(missing.said, /Chromium 143\.0\.7499\.4 \(headless shell, as playwright-core 1\.64\.1 pins\)/);
  assert.match(missing.said, /is not on this machine/);
  assert.match(missing.said, /cd web && pnpm exec playwright-core install --only-shell chromium/);
  assert.match(missing.said, /Executable doesn't exist/, "the launcher's own words kept");
  let closed = false;
  const there = await preflight(async (options) => {
    assert.equal(options.executablePath, undefined, "playwright-core's own build, never CHROMIUM's");
    assert.equal(options.headless, true);
    return { version: () => '143.0.7499.4', close: async () => (closed = true) };
  }, pins);
  assert.deepEqual(there, { ok: true, said: 'chromium 143.0.7499.4 (playwright-core 1.64.1)' });
  assert.ok(closed, 'the browser closed after');
});

test("gate.sh's browser step checks the pinned browser first and runs both suites with CHROMIUM unset", () => {
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  const body = gate.slice(gate.indexOf('\nbrowser() {'), gate.indexOf('\n}', gate.indexOf('\nbrowser() {')));
  const pinned = body.indexOf('browser.mjs pinned');
  assert.ok(pinned >= 0 && pinned < body.indexOf('image'), 'the check before the image');
  assert.match(body, /\(unset CHROMIUM && E2E_ROUTES_HEARD=/, "the real server's run on the pinned build");
  assert.match(body, /unset CHROMIUM && js node e2e\/standin-run\.mjs/, "the stand-in's run on it too");
  const standin = readFileSync(new URL('../../web/e2e/standin-run.mjs', import.meta.url), 'utf8');
  assert.doesNotMatch(standin, /sort\(\)\.reverse\(\)/, 'no newest headless shell guessed: the pinned one or CHROMIUM');
});
