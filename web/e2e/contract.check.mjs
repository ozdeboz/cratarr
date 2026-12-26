// The stand-in's contract run (0.20's tiers and gaps; e2e/contract.mjs): the real server the browser suite starts
// (E2E_SERVER, its accounts in E2E_ACCOUNTS) and the stand-in started here, each signed in as `ann`, asked the same calls; a
// shape the stand-in gives that the server never does fails the run. Not an `*.e2e.mjs`: neither browser run takes it. The
// gate's weekly contract step runs it, where a failure is a finding, never a block:
//
//   E2E_FILES=e2e/contract.check.mjs sh scripts/browser-e2e.sh <image>
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { CALLS, drift } from './contract.mjs';
import { freePort, standIn } from './standin.mjs';

/** `name`'s password in an accounts file (`name password` a line). */
const password = (file, name) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .map((l) => l.trim().split(' '))
    .find(([n]) => n === name)?.[1];

/** A session cookie for `name` on `server`, signed in as the page's form does. */
async function signIn(server, name, pass) {
  const r = await fetch(`${server}/signin`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded', Origin: server },
    body: new URLSearchParams({ username: name, password: pass ?? '' }),
    redirect: 'manual',
  });
  const cookie = (r.headers.getSetCookie?.() ?? []).map((c) => c.split(';')[0]).join('; ');
  assert.ok(cookie, `${name} signed in on ${server}: ${r.status}`);
  return cookie;
}

async function answer(server, cookie, call) {
  const r = await fetch(`${server}${call}`, { headers: { Cookie: cookie, Origin: server } });
  assert.ok(r.ok, `${call} on ${server}: ${r.status}`);
  return r.json();
}

test("the stand-in says nothing in a shape the real server does not", async () => {
  const real = process.env.E2E_SERVER;
  assert.ok(real && process.env.E2E_ACCOUNTS, 'E2E_SERVER and E2E_ACCOUNTS: run through scripts/browser-e2e.sh');
  const dir = mkdtempSync(join(tmpdir(), 'cratarr-contract-'));
  const accounts = join(dir, 'accounts');
  const port = await freePort();
  const stand = standIn(port, accounts);
  const standin = `http://127.0.0.1:${port}`;
  try {
    const realCookie = await signIn(real, 'ann', password(process.env.E2E_ACCOUNTS, 'ann'));
    const standCookie = await signIn(standin, 'ann', password(accounts, 'ann'));
    const findings = [];
    for (const call of CALLS) {
      const d = drift(await answer(real, realCookie, call), await answer(standin, standCookie, call));
      findings.push(...d.findings.map((f) => `${call} ${f}`));
      if (d.alone.length) console.log(`${call}: the server's alone (not a finding): ${d.alone.join(', ')}`);
    }
    assert.deepEqual(findings, [], 'the stand-in drifts from the real server');
  } finally {
    stand.close();
    rmSync(dir, { recursive: true, force: true });
  }
});
