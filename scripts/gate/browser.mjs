// The browser step's results in the gate note (0.20's flakes tracked, the browser half; the owner, 2026-12-11, by question):
// the tests' JUnit report read into lines under the step's own, the run's environment beside them, and a setup failure (the
// server, its facts, the accounts, the page, the first sign-in) marked apart from a test's.
//
//   node scripts/gate/browser.mjs lines <report folder>    the step's lines from its env.txt, setup and junit.xml
//   node scripts/gate/browser.mjs env <web folder>         env.txt's one line: the OS build and the tools' versions
//   node scripts/gate/browser.mjs pinned <web folder>      the Chromium playwright-core pins, launched once; missing, red with its
//                                                          install line (the browser step's first, before the image)

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { release, type } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { attribute } from './flaky.mjs';

/** A file's own name, from a path with either slash. */
const nameOf = (path) => (path ?? '').split(/[\\/]/).pop();

/** A JUnit report's tests (node's junit reporter): each `{ file, name, failed }`, its suites before its name, a skipped one
 *  left out. */
export function testsOf(xml) {
  const suites = [];
  const out = [];
  let open = null;
  const done = () => {
    if (open && !open.skipped) out.push({ file: open.file, name: open.name, failed: open.failed });
    open = null;
  };
  for (const [, close, tag, attrs, self] of xml.matchAll(/<(\/?)(testsuite|testcase|failure|skipped)\b([^>]*?)(\/?)>/g)) {
    if (tag === 'testsuite') {
      if (close) suites.pop();
      else if (!self) suites.push(attribute(attrs, 'name'));
    } else if (tag === 'testcase') {
      if (close) done();
      else {
        open = { file: nameOf(attribute(attrs, 'file')), name: [...suites, attribute(attrs, 'name')].join(' › '), failed: false, skipped: false };
        if (self) done();
      }
    } else if (open && !close) open[tag === 'failure' ? 'failed' : 'skipped'] = true;
  }
  return out;
}

/** The environment's line from its versions, each `name=value`, a version not known `?`. */
export function envLine(v) {
  const shown = (x) => (x ? String(x).trim().replace(/\s+/g, '_') : '?');
  return `env ${['os', 'docker', 'node', 'vite', 'chromium'].map((k) => `${k}=${shown(v[k])}`).join(' ')}`;
}

/** The step's lines: the environment, then the setup's failure, or the tests' count and each failed test by file and name. */
export function linesOf({ env, setup, junit }) {
  const lines = [`  ${env?.trim() || 'env ?'}`];
  if (setup?.trim()) return [...lines, `  setup failed: ${setup.trim()}`];
  if (junit === null || junit === undefined) return [...lines, '  setup failed: no test ran'];
  const tests = testsOf(junit);
  const failed = tests.filter((t) => t.failed);
  return [
    ...lines,
    `  tests ${tests.length}: ${tests.length - failed.length} passed, ${failed.length} failed`,
    ...failed.map((t) => `  failed ${t.file} › ${t.name}`),
  ];
}

/** What a command answers, or null where it answers nothing. */
function asked(command, args) {
  try {
    return execFileSync(command, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return null;
  }
}

/** The machine's environment, with the page's tools as `web` has them installed. */
function environment(web) {
  const json = (f) => (existsSync(f) ? JSON.parse(readFileSync(f, 'utf8')) : null);
  const shell = json(join(web, 'node_modules', 'playwright-core', 'browsers.json'))?.browsers?.find((b) => b.name === 'chromium-headless-shell');
  const chromium = process.env.CHROMIUM ? asked(process.env.CHROMIUM, ['--version'])?.match(/\d+(\.\d+)+/)?.[0] : shell?.browserVersion;
  return {
    os: `${type()} ${release()}`,
    docker: asked('docker', ['version', '--format', '{{.Server.Version}}']),
    node: process.versions.node,
    vite: json(join(web, 'node_modules', 'vite', 'package.json'))?.version,
    chromium,
  };
}

/** The browser and the routes in every proof (0.20's gate after the week of 2026-12-15, the owner 2026-12-19): the Chromium
 *  playwright-core pins (`pins`: its version and the headless shell's), launched once as the gate's runs launch it, headless and
 *  with no executable named, so never CHROMIUM's. `{ ok, said }`: its version, or why it is missing and the line installing
 *  it; a missing browser is the step's failure, never a skip. */
export async function preflight(launch, pins) {
  try {
    const browser = await launch({ headless: true });
    const version = browser.version();
    await browser.close();
    return { ok: true, said: `chromium ${version} (playwright-core ${pins.core})` };
  } catch (e) {
    const said = [
      `Playwright's Chromium ${pins.version} (headless shell, as playwright-core ${pins.core} pins) is not on this machine:`,
      '  cd web && pnpm exec playwright-core install --only-shell chromium',
      `  (${String(e?.message ?? e).split('\n')[0]})`,
    ];
    return { ok: false, said: said.join('\n') };
  }
}

/** What playwright-core in `web` pins: its own version and its headless shell's. */
function pinsOf(web) {
  const json = (f) => JSON.parse(readFileSync(join(web, 'node_modules', 'playwright-core', f), 'utf8'));
  const shell = json('browsers.json').browsers.find((b) => b.name === 'chromium-headless-shell');
  return { core: json('package.json').version, version: shell?.browserVersion ?? '?' };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [how, folder] = process.argv.slice(2);
  const read = (f) => (existsSync(join(folder, f)) ? readFileSync(join(folder, f), 'utf8') : null);
  if (how === 'env') console.log(envLine(environment(folder)));
  else if (how === 'lines') for (const l of linesOf({ env: read('env.txt'), setup: read('setup'), junit: read('junit.xml') })) console.log(l);
  else if (how === 'pinned') {
    const core = pathToFileURL(join(folder, 'node_modules', 'playwright-core', 'index.mjs')).href;
    const { chromium } = await import(core);
    const { ok, said } = await preflight((options) => chromium.launch(options), pinsOf(folder));
    (ok ? console.log : console.error)(said);
    process.exitCode = ok ? 0 : 1;
  } else {
    console.error('usage: browser.mjs lines <report folder> | env <web folder> | pinned <web folder>');
    process.exitCode = 2;
  }
}
