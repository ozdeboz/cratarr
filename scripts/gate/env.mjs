// A machine's environment checked as code (the owner, 2026-12-15, by question): before a machine's work counts, each tool
// it has is the one this repository pins. A tool that is here must match its pin; one that is not here is reported, not
// failed (each machine installs what its work runs, by practice outside the repository); a pin that cannot be read fails.
//
//   node scripts/gate/env.mjs      what is not here, then each difference, each on a line of its own with what mends it;
//                                  exit 1 if anything here differs from its pin
//
// Each tool against the repository's own pin:
//   node      at least web/package.json's engines.node (">=N", ">=N.N" or ">=N.N.N")
//   pnpm      web/package.json's packageManager (pnpm@X.Y.Z), as `pnpm --version` says in web/
//   packages  the page's install made from web/pnpm-lock.yaml as it is now: pnpm keeps the lockfile it installed from as
//             web/node_modules/.pnpm/lock.yaml, and the two are the same text (line ends aside)
//   Rust      rust-toolchain.toml's channel, as `rustc -vV` says at the repository's root
// Reading changes nothing: rustup is told not to install what the toolchain file names (RUSTUP_AUTO_INSTALL=0), and corepack
// not to fetch a pnpm (COREPACK_ENABLE_NETWORK=0). What a machine has is read by running each tool; judge() compares it with
// the pins, pure, and env.test.mjs runs it over inventories written by hand.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

/** The repository's pins, each read from its own file (`read(path)`): node's least version, pnpm's and Rust's; a pin not
 * there is undefined, which judge() fails. */
export function pins(read) {
  const page = JSON.parse(read('web/package.json'));
  return {
    node: page.engines?.node,
    pnpm: /^pnpm@([^+]+)/.exec(page.packageManager ?? '')?.[1],
    rust: /^\s*channel\s*=\s*"([^"]+)"/m.exec(read('rust-toolchain.toml'))?.[1],
  };
}

/** "v24.24.0", "24.1" or "24" as three numbers; null when it is no version. */
function version(text) {
  const m = /^v?(\d+)(?:\.(\d+))?(?:\.(\d+))?$/.exec(text ?? '');
  return m ? [m[1], m[2] ?? 0, m[3] ?? 0].map(Number) : null;
}

function older(have, least) {
  const at = have.findIndex((n, i) => n !== least[i]);
  return at >= 0 && have[at] < least[at];
}

/** The machine (`have`: its node; its pnpm and rustc as each printed, null when not here, `{ failed }` when here and it did
 * not run; the page's lockfile and the one its packages came from, as digests) against the pins: what differs (`failed`)
 * and what is not here (`absent`), each with what mends it. */
export function judge(pin, have) {
  const failed = [];
  const absent = [];
  const least = version(/^>=\s*(\S+)$/.exec(pin.node ?? '')?.[1]);
  if (!least) failed.push(`web/package.json's engines.node ${JSON.stringify(pin.node)} not read: this check reads ">=N"`);
  else {
    const node = version(have.node);
    if (!node || older(node, least)) failed.push(`node ${have.node}: web/package.json's engines ask for ${pin.node}`);
  }
  const pnpm = `web/package.json's packageManager pins pnpm@${pin.pnpm} (corepack enable runs it as pinned)`;
  if (!pin.pnpm) failed.push(`web/package.json's packageManager not read: this check reads "pnpm@X.Y.Z"`);
  else if (have.pnpm == null) absent.push(`pnpm not here: ${pnpm}`);
  else if (typeof have.pnpm !== 'string') failed.push(`pnpm did not run here (${have.pnpm.failed}): ${pnpm}`);
  else if (have.pnpm !== pin.pnpm) failed.push(`pnpm ${have.pnpm}: ${pnpm}`);
  const { wanted, installed } = have.packages ?? {};
  if (!wanted) failed.push('web/pnpm-lock.yaml not read');
  else if (!installed) absent.push(`the page's packages are not installed here: in web, pnpm install --frozen-lockfile`);
  else if (installed !== wanted) failed.push(`the page's packages were installed from another web/pnpm-lock.yaml: in web, pnpm install --frozen-lockfile`);
  const rust = `rust-toolchain.toml pins ${pin.rust}`;
  if (!pin.rust) failed.push("rust-toolchain.toml's channel not read");
  else if (have.rust == null) absent.push(`no Rust here (rustc at the repository's root): ${rust}`);
  else if (typeof have.rust !== 'string') failed.push(`rustc did not run here (${have.rust.failed}): ${rust}`);
  else if (!have.rust.startsWith(`rustc ${pin.rust} `)) failed.push(`${have.rust}: ${rust}`);
  return { failed, absent };
}

/** The Rust `rustc -vV` names on its first line; not here (null) or not run (`{ failed }`) as it was read. */
export function rustFrom(printed) {
  return typeof printed === 'string' ? printed.split('\n')[0].trim() : printed;
}

/** What a tool prints, run in `cwd`: null when it is not on this machine, `{ failed }` (its first word on why) when it is and
 * did not run. Windows runs a launcher (pnpm.cmd) only through its shell, which tells a command it cannot find from one that
 * failed by no exit code of its own; where.exe tells. The arguments are this file's own, never a caller's. */
function printed(command, args, cwd, env = {}) {
  const windows = process.platform === 'win32';
  if (windows && spawnSync('where', [command], { encoding: 'utf8' }).status !== 0) return null;
  const options = { cwd, env: { ...process.env, ...env }, encoding: 'utf8', timeout: 60_000 };
  const run = windows ? spawnSync([command, ...args].join(' '), { ...options, shell: true }) : spawnSync(command, args, options);
  if (run.error?.code === 'ENOENT') return null;
  if (run.status === 0) return run.stdout.trim();
  return { failed: (run.stderr || run.stdout || String(run.error ?? `exit ${run.status}`)).trim().split('\n')[0] };
}

/** A lockfile's text, line ends aside, as a digest; null when there is none. */
function lockfile(path) {
  return existsSync(path) ? createHash('sha256').update(readFileSync(path, 'utf8').replaceAll('\r\n', '\n')).digest('hex') : null;
}

/** This machine, as its tools say. */
export function inventory(repo) {
  const web = join(repo, 'web');
  return {
    node: process.version,
    pnpm: printed('pnpm', ['--version'], web, { COREPACK_ENABLE_NETWORK: '0' }),
    packages: { wanted: lockfile(join(web, 'pnpm-lock.yaml')), installed: lockfile(join(web, 'node_modules', '.pnpm', 'lock.yaml')) },
    rust: rustFrom(printed('rustc', ['-vV'], repo, { RUSTUP_AUTO_INSTALL: '0' })),
  };
}

function main() {
  const repo = fileURLToPath(new URL('../../', import.meta.url));
  const { failed, absent } = judge(pins((path) => readFileSync(join(repo, path), 'utf8')), inventory(repo));
  for (const line of absent) console.log(`env: ${line}`);
  for (const line of failed) console.error(`env: ${line}`);
  if (!failed.length) console.log(`env: ${absent.length ? 'what is here is' : "node, pnpm, the page's packages and Rust are"} as this repository pins it`);
  return failed.length ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
