// The mover's dry run (tools/code-shape/dry-run.sh): the base archived into a folder of its own, the mover run there with
// the tables the folder holds, its `gate` lines run in the moved tree from its root (moves keep every list), then the
// lists' checks; a line a step with its status. Here a stand-in mover and stand-in list tools, in a repository of the
// test's own.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const DRY = fileURLToPath(new URL('../../tools/code-shape/dry-run.sh', import.meta.url));
const slash = (p) => p.replaceAll('\\', '/');

// A list tool that writes what it was asked, a line a call, in the folder it runs from.
const ASKING = (name) =>
  `import { appendFileSync } from 'node:fs';\nappendFileSync('asked.txt', ['${name}', ...process.argv.slice(2)].join(' ') + '\\n');\n`;

// The mover, standing in: its arguments written beside it, a gate line per list step, a split's report as it was given.
const MOVER = (status) => `#!/bin/sh
printf '%s\\n' "$@" > "$(dirname "$0")/mover-args.txt"
[ ${status} = 0 ] || exit ${status}
report=; prev=
for a in "$@"; do [ "$prev" = --clones-report ] && report=$a; prev=$a; done
printf 'moved\\tcrates/a/src/x.rs\\tcrates/b/src/x.rs\\n'
printf 'gate\\tscripts/gate/complexity.mjs\\tmove\\tcomplexity.txt\\tserver/crates/a/src/x.rs\\tserver/crates/b/src/x.rs\\n'
printf 'gate\\tscripts/gate/lists.mjs\\tsplit\\tclones\\t%s\\tclones.txt\\tserver/crates/a/src/y.rs\\tserver/crates/b/src/y.rs\\n' "$report"
`;

// The plan's tables beside target-units.tsv, each an empty one here; the handles table is B1a's own.
const TABLES = ['renames', 'places', 'new-crates', 'lifts', 'lifts-calls', 'traits', 'trait-uses', 'test-moves'];
const HANDLES = "b\tcrates/b/src/db.rs#db/BDb#\tb's handle\n";

/** A repository holding the dry run and a tree to move, a stand-in mover answering `status` and the tables beside it
 * (each of the plan's, less `missing`): the dry run's output, its status and the folders. */
function dryRun(status, { missing = [] } = {}) {
  const dir = slash(mkdtempSync(join(tmpdir(), 'dry-')));
  const put = (path, text) => {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), text);
  };
  put('repo/scripts/gate/complexity.mjs', ASKING('complexity.mjs'));
  put('repo/scripts/gate/lists.mjs', ASKING('lists.mjs'));
  put('repo/server/Cargo.toml', '[workspace]\n');
  put('repo/docs/reference/spec/server.md', '# The server\n');
  mkdirSync(join(dir, 'repo/tools/code-shape'), { recursive: true });
  copyFileSync(DRY, join(dir, 'repo/tools/code-shape/dry-run.sh'));
  const git = (...args) => spawnSync('git', ['-C', `${dir}/repo`, '-c', 'user.name=t', '-c', 'user.email=t@invalid', ...args]);
  git('init', '-q');
  git('add', '-A');
  git('commit', '-q', '-m', 'base');
  put('mover/mover.sh', MOVER(status));
  chmodSync(join(dir, 'mover/mover.sh'), 0o755);
  const tables = { ...Object.fromEntries(TABLES.map((t) => [t, ''])), 'target-units': 'unit\tfrom\tto\tlines\twhy\n', handles: HANDLES };
  for (const [name, text] of Object.entries(tables)) if (!missing.includes(name)) put(`tables/${name}.tsv`, text);
  put('index.scip', '');
  const out = `${dir}/out`;
  const args = ['--mover', `${dir}/mover/mover.sh`, '--base', 'HEAD', '--index', `${dir}/index.scip`, '--tables', `${dir}/tables`];
  const clones = 'mkdir -p .gate/clones && echo {} > .gate/clones/jscpd-report.json';
  const r = spawnSync('sh', [`${dir}/repo/tools/code-shape/dry-run.sh`, ...args, '--out', out, '--b1a', '--no-scores', '--clones', clones], {
    encoding: 'utf8',
    timeout: 120_000,
  });
  return { r, dir, out };
}

test('the mover runs on the archived base with the tables there, and its list steps run in the moved tree', () => {
  const { r, dir, out } = dryRun(0);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.deepEqual(r.stdout.trim().split('\n'), [
    'archive\t0',
    'mover\t0',
    'jscpd\t0',
    'list: complexity.mjs move complexity.txt\t0',
    'list: lists.mjs split clones\t0',
    'check: clones\t0',
    'check: ratchet\tskipped',
  ]);
  const given = readFileSync(`${dir}/mover/mover-args.txt`, 'utf8').trim().split('\n');
  const after = (flag) => given[given.indexOf(flag) + 1] ?? '';
  assert.match(after('--root'), /\/out\/tree\/server$/);
  assert.match(after('--plan'), /\/tables\/target-units\.tsv$/);
  const flags = { 'new-crates': 'crates' };
  for (const name of TABLES) assert.equal(after(`--${flags[name] ?? name}`), `${dir}/tables/${name}.tsv`);
  assert.match(after('--handles'), /\/tables\/handles\.tsv$/, 'B1a holds the handle-bound methods by the handles table');
  assert.match(after('--spec'), /\/out\/tree\/docs\/reference\/spec\/server\.md$/);
  assert.equal(after('--prefix'), 'server');
  assert.ok(given.includes('--b1a'), given.join(' '));
  const asked = readFileSync(`${out}/tree/asked.txt`, 'utf8').trim().split('\n');
  assert.equal(asked.length, 3, asked.join('\n'));
  assert.equal(asked[0], 'complexity.mjs move complexity.txt server/crates/a/src/x.rs server/crates/b/src/x.rs');
  assert.match(asked[1], /^lists\.mjs split clones \S*\/out\/tree\/\.gate\/clones\/jscpd-report\.json clones\.txt server\/crates\/a\/src\/y\.rs server\/crates\/b\/src\/y\.rs$/);
  assert.equal(asked[2], 'lists.mjs check clones .gate/clones/jscpd-report.json clones.txt');
});

test('a mover that fails stops the dry run with its status', () => {
  const { r } = dryRun(4);
  assert.equal(r.status, 4, r.stdout + r.stderr);
  assert.deepEqual(r.stdout.trim().split('\n'), ['archive\t0', 'mover\t4']);
});

test('B1a with no handles table in the folder is refused before anything runs', () => {
  const { r, dir } = dryRun(0, { missing: ['handles'] });
  assert.equal(r.status, 2, r.stdout + r.stderr);
  assert.equal(r.stdout, '');
  assert.match(r.stderr, /handles\.tsv/);
  assert.throws(() => readFileSync(`${dir}/mover/mover-args.txt`), 'the mover never ran');
});

test("a folder without one of the plan's tables is refused by its names before anything runs", () => {
  const { r, dir } = dryRun(0, { missing: ['renames', 'trait-uses'] });
  assert.equal(r.status, 2, r.stdout + r.stderr);
  assert.equal(r.stdout, '');
  assert.match(r.stderr, /tables\/renames\.tsv: not there/);
  assert.match(r.stderr, /tables\/trait-uses\.tsv: not there/);
  assert.throws(() => readFileSync(`${dir}/mover/mover-args.txt`), 'the mover never ran');
});
