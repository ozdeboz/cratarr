// The flaky tests named from nextest's JUnit report (flaky.mjs), by hand vectors in its shape. Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { flakyOf } from './flaky.mjs';

const REPORT = [
  '<?xml version="1.0" encoding="UTF-8"?>',
  '<testsuites name="nextest-run" tests="4" failures="2" errors="0">',
  '  <testsuite name="cratarr-requests" tests="4" disabled="0" errors="0" failures="2">',
  '    <testcase name="app::soulseek::tests::slskd_gone" classname="cratarr-requests" timestamp="2026-12-10T05:00:00Z" time="0.2">',
  '      <failure type="test failure">test passed on a retry, failing as flaky</failure>',
  '      <flakyFailure type="test failure" timestamp="2026-12-10T05:00:00Z" time="0.1">port taken</flakyFailure>',
  '      <flakyFailure type="test failure" timestamp="2026-12-10T05:00:01Z" time="0.1">port taken</flakyFailure>',
  '    </testcase>',
  '    <testcase name="app::soulseek::tests::a_pass" classname="cratarr-requests" time="0.01">',
  '    </testcase>',
  '    <testcase name="app::turn::tests::always_broken" classname="cratarr-requests" time="0.3">',
  '      <failure type="test failure">assertion failed</failure>',
  '      <rerunFailure type="test failure" time="0.1">assertion failed</rerunFailure>',
  '    </testcase>',
  '    <testcase name="app::turn::tests::crashed_once" classname="cratarr-requests" time="0.3">',
  '      <flakyError type="SIGSEGV">killed</flakyError>',
  '    </testcase>',
  '    <testcase name="quiet" classname="cratarr-requests" time="0.0"/>',
  '  </testsuite>',
  '</testsuites>',
  '',
].join('\n');

test('a test that passed on a retry is named once, however many tries failed', () => {
  assert.deepEqual(flakyOf(REPORT), ['cratarr-requests app::soulseek::tests::slskd_gone', 'cratarr-requests app::turn::tests::crashed_once']);
});

test('a test that failed every try is failing, not flaky; a clean report names none', () => {
  assert.ok(!flakyOf(REPORT).some((t) => t.includes('always_broken')));
  assert.deepEqual(flakyOf('<testsuites><testsuite name="x"><testcase name="a" classname="x"/></testsuite></testsuites>'), []);
});

test("a name's escaped characters are read back", () => {
  const xml = '<testcase name="cases::&lt;u8&gt;::a &amp; b" classname="crate-&quot;q&quot;"><flakyFailure/></testcase>';
  assert.deepEqual(flakyOf(xml), ['crate-"q" cases::<u8>::a & b']);
});
