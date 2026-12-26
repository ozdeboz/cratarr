// The browser tests on the stand-in (e2e/standin.mjs): the real page under Vite, its real service worker, a real browser, with
// no built server, so no cargo and no docker. What they prove stops at what the stand-in says; scripts/browser-e2e.sh is the
// real server.
//
//   pnpm run e2e:standin [e2e/some.e2e.mjs ...]        (Node 24)
//
// With no files named: every e2e file but the real server's (e2e/standinFiles.mjs, a first line `// e2e: real server`).
//
// CHROMIUM: a Chromium already on the machine; without it, the headless shell playwright-core pins (e2e/browser.mjs), installed
// by `pnpm exec playwright-core install --only-shell chromium`: never another build of it guessed. The gate's runs unset it.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { freePort, standIn } from './standin.mjs';
import { standinFiles } from './standinFiles.mjs';

const web = new URL('..', import.meta.url);

const folder = mkdtempSync(join(tmpdir(), 'cratarr-e2e-'));
const accounts = join(folder, 'accounts');
const [serverPort, pagePort] = [await freePort(), await freePort()];
const server = standIn(serverPort, accounts);
const vite = spawn(process.execPath, ['node_modules/vite/bin/vite.js', '--host', '127.0.0.1', '--port', String(pagePort), '--strictPort'], {
  cwd: web,
  env: { ...process.env, CRATARR_URL: `http://127.0.0.1:${serverPort}` },
  stdio: 'ignore',
});

let code = 1;
try {
  const page = `http://127.0.0.1:${pagePort}`;
  for (let i = 0; ; i++) {
    if (await fetch(`${page}/`).then((r) => r.ok, () => false)) break;
    if (i > 240) throw new Error('the page did not answer');
    await new Promise((r) => setTimeout(r, 250));
  }
  const files = process.argv.slice(2);
  // Force exit: a file's `after` that fails before it closes its browser would otherwise leave the run waiting for ever, holding the lock.
  const tests = spawn(process.execPath, ['--test', '--test-force-exit', '--test-concurrency=1', '--test-timeout=120000', ...(files.length ? files : standinFiles())], {
    cwd: web,
    env: { ...process.env, E2E_PAGE: page, E2E_ACCOUNTS: accounts },
    stdio: 'inherit',
  });
  code = await new Promise((done) => tests.on('exit', done));
} finally {
  vite.kill();
  server.closeAllConnections();
  server.close();
  rmSync(folder, { recursive: true, force: true });
}
process.exit(code);
