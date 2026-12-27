// The secrets step's own part (scripts/secrets-gate.sh, .gitleaks.toml): what it hands gitleaks, and the two rules of Cratarr's
// for what tells of a home. gitleaks itself is the Dockerfile's, so here a stand-in on the PATH reads what it is handed and finds
// one invented word; its own rules are its release's to test. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = (path) => fileURLToPath(new URL(path, import.meta.url));
/** gitleaks as the script calls it: `git` reads the range's patches, `dir` a folder's files; 1 where the word is, naming the file. */
const STAND_IN = `#!/bin/sh
kind=$1
for last in "$@"; do case "$last" in --log-opts=*) range=\${last#--log-opts=} ;; esac; done
case $kind in
  git) git log -p --format= "$range" | grep -q INVENTED-KEY && echo "a change" && exit 1 ;;
  dir) grep -rl INVENTED-KEY "$last" && exit 1 ;;
esac
exit 0
`;

/** The step's script in a repository of the test's own, whose commits after the first are \`commits\`: [message, a file's text]. */
function run(commits, range = 'HEAD~' + commits.length + '..HEAD') {
  const dir = mkdtempSync(join(tmpdir(), 'secrets-')).replaceAll('\\', '/');
  try {
    const env = { ...process.env, PATH: `${dir}/bin${delimiter}${process.env.PATH}` };
    const git = (...args) => spawnSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@invalid', ...args], { encoding: 'utf8', env });
    mkdirSync(join(dir, 'scripts'));
    mkdirSync(join(dir, 'bin'));
    writeFileSync(join(dir, 'bin/gitleaks'), STAND_IN);
    chmodSync(join(dir, 'bin/gitleaks'), 0o755);
    copyFileSync(HERE('../secrets-gate.sh'), join(dir, 'scripts/secrets-gate.sh'));
    git('init', '-q');
    git('commit', '-q', '--allow-empty', '-m', 'base');
    for (const [message, text] of commits) {
      writeFileSync(join(dir, 'a.txt'), text);
      git('add', 'a.txt');
      git('commit', '-q', '-m', message);
    }
    const last = git('rev-parse', 'HEAD').stdout.trim();
    const r = spawnSync('sh', ['scripts/secrets-gate.sh', range], { cwd: dir, encoding: 'utf8', env, timeout: 60_000 });
    return { status: r.status, said: `${r.stdout}${r.stderr}`, last };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('a key in a commit message is found, and whose message it is', () => {
  const { status, said, last } = run([['fine', 'fine\n'], ['A change\n\nwith INVENTED-KEY in it', 'fine too\n']]);
  assert.equal(status, 1, said);
  assert.ok(said.includes(last), said);
});

test('a key in a change is found, and one taken out again later', () => {
  const { status, said } = run([['one', 'INVENTED-KEY\n'], ['two', 'gone\n']]);
  assert.equal(status, 1, said);
});

test('nothing found is an answer, a range that holds no commit is none', () => {
  assert.equal(run([['one', 'fine\n']]).status, 0);
  assert.equal(run([['one', 'fine\n']], 'HEAD..HEAD').status, 1);
  assert.equal(run([['one', 'fine\n']], 'nowhere..HEAD').status, 1);
});

/** A rule of .gitleaks.toml by its id: what it catches in a line, none where its own list lets the value through. */
function caught(id, line) {
  const text = readFileSync(new URL('../../.gitleaks.toml', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
  const rule = text.split('[[rules]]').find((r) => r.includes(`id = "${id}"`)) ?? '';
  const [found, ...let_through] = [...rule.matchAll(/'''(.*?)'''/g)].map((m) => new RegExp(m[1]));
  const value = found?.exec(line)?.[1] ?? null;
  return value !== null && let_through.some((re) => re.test(value)) ? null : value;
}

// What these two catch is put together here, so the step finds nothing in this file.
test("a home network's address is found, an example's is not", () => {
  for (const at of ['192,168,7,42', '10,20,30,40', '172,20,1,9', '169,254,7,7'].map((a) => a.replaceAll(',', '.'))) assert.equal(caught('home-network-address', `the server at http://${at}:8080/`), at);
  for (const at of ['192.0.2.7', '198.51.100.7', '203.0.113.7', '8.8.8.8', '172.32.0.1', '1.10.20.30', '192.168.1.20']) {
    assert.equal(caught('home-network-address', `the server at http://${at}:8080/`), null, at);
  }
});

test("a path into someone's folder is found, an address of the page or a bare word is not", () => {
  const paths = ['see /home/<who>/notes.txt', 'in "/Users/<who>/Music/a.flac"', 'C:\\Users\\<who>\\a', "'C:\\\\Users\\\\<who>\\\\a'", '/mnt/c/Users/<who>/x'];
  for (const line of paths) assert.equal(caught('personal-folder', line.replace('<who>', 'robin')), 'robin', line);
  assert.equal(caught('personal-folder', 'see /home/someone/notes.txt'), null, 'an example');
  for (const line of ['/api/home/week/x', 'lib/home/CoverFlow.svelte', '`/home/key`', 'the ~/Music/ folder']) assert.equal(caught('personal-folder', line), null, line);
});
