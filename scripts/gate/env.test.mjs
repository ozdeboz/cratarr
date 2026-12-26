// A machine's environment checked as code (env.mjs; the owner, 2026-12-15, by question): judged over inventories written
// here, its pins read from this repository. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { judge, pins, rustFrom } from './env.mjs';

const REPO = fileURLToPath(new URL('../../', import.meta.url));
const read = (path) => readFileSync(join(REPO, path), 'utf8');

const PIN = { node: '>=24', pnpm: '11.17.0', rust: '1.100.1' };
/** A machine with every tool as pinned. */
const MATCHING = { node: 'v24.24.0', pnpm: '11.17.0', packages: { wanted: 'a1', installed: 'a1' }, rust: 'rustc 1.100.1 (20ddd0171 2026-11-25)' };
const failed = (inventory) => judge(PIN, inventory).failed.join('\n');

test('a machine as pinned passes with nothing to report, and with a later node than the engines ask', () => {
  assert.deepEqual(judge(PIN, MATCHING), { failed: [], absent: [] });
  assert.deepEqual(judge(PIN, { ...MATCHING, node: 'v26.1.0' }), { failed: [], absent: [] });
});

test("a tool not here is reported, never failed: pnpm, the page's packages, Rust", () => {
  const { failed: none, absent } = judge(PIN, { ...MATCHING, pnpm: null, packages: { wanted: 'a1', installed: null }, rust: null });
  assert.deepEqual(none, []);
  assert.equal(absent.length, 3);
  assert.match(absent[0], /pnpm not here.*pnpm@11\.17\.0/);
  assert.match(absent[1], /not installed here.*pnpm install --frozen-lockfile/);
  assert.match(absent[2], /no Rust here.*1\.100\.1/);
});

test("the page's packages installed from another lockfile fail", () => {
  assert.match(failed({ ...MATCHING, packages: { wanted: 'a1', installed: 'b2' } }), /another web\/pnpm-lock\.yaml.*pnpm install --frozen-lockfile/);
});

test('a node older than the engines ask fails', () => {
  assert.match(failed({ ...MATCHING, node: 'v22.11.0' }), /node v22\.11\.0.*>=24/);
  assert.match(failed({ ...MATCHING, node: 'v23.11.1' }), /node v23\.11\.1/);
});

test("a pnpm other than packageManager's fails, and one here that does not run", () => {
  assert.match(failed({ ...MATCHING, pnpm: '10.30.1' }), /pnpm 10\.30\.1.*pnpm@11\.17\.0/);
  assert.match(failed({ ...MATCHING, pnpm: { failed: 'Usage Error: Network access disabled by the environment' } }), /pnpm did not run here.*Network access disabled.*pnpm@11\.17\.0/);
});

test("a Rust other than rust-toolchain.toml's fails, and one here that does not run", () => {
  assert.match(failed({ ...MATCHING, rust: 'rustc 1.99.0 (b940084d7 2026-09-28)' }), /rustc 1\.99\.0.*1\.100\.1/);
  assert.match(failed({ ...MATCHING, rust: 'rustc 1.100.10 (0123456789 2027-06-01)' }), /rustc 1\.100\.10/);
  const uninstalled = { failed: "error: toolchain '1.100.1-x86_64-unknown-linux-gnu' is not installed" };
  assert.match(failed({ ...MATCHING, rust: uninstalled }), /rustc did not run here.*is not installed.*pins 1\.100\.1/);
});

test('each difference is said at once, not only the first', () => {
  const all = { node: 'v22.11.0', pnpm: '10.30.1', packages: { wanted: 'a1', installed: 'b2' }, rust: 'rustc 1.99.0 (b940084d7 2026-09-28)' };
  assert.equal(judge(PIN, all).failed.length, 4);
});

test("a machine's Rust is the first line rustc -vV prints; not here, or not run, as it was read", () => {
  assert.equal(rustFrom('rustc 1.100.1 (20ddd0171 2026-11-25)\nbinary: rustc\nhost: x86_64-pc-windows-msvc\n'), 'rustc 1.100.1 (20ddd0171 2026-11-25)');
  assert.equal(rustFrom(null), null);
  assert.deepEqual(rustFrom({ failed: 'error: no default toolchain' }), { failed: 'error: no default toolchain' });
});

test('the pins are read from this repository', () => {
  const pin = pins(read);
  assert.match(pin.node, /^>=\d+/);
  assert.match(pin.pnpm, /^\d+\.\d+\.\d+$/);
  assert.match(pin.rust, /^\d+\.\d+\.\d+$/);
});

test('a pin not read fails, never passes, whatever is here', () => {
  const none = pins(() => '{}');
  assert.deepEqual(none, { node: undefined, pnpm: undefined, rust: undefined });
  for (const have of [MATCHING, { ...MATCHING, pnpm: null, rust: null }]) {
    const told = judge(none, have).failed;
    assert.equal(told.length, 3);
    for (const line of told) assert.match(line, /not read/);
  }
  assert.match(judge({ ...PIN, node: '^24' }, MATCHING).failed.join('\n'), /engines.node "\^24" not read/);
  assert.match(failed({ ...MATCHING, packages: { wanted: null, installed: 'a1' } }), /web\/pnpm-lock\.yaml not read/);
});
