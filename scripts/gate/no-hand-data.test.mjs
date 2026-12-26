// No script makes the server's data by hand (the owner, 2026-12-08: "the recommended standard best practices"). A data
// folder is the server's to write: its settings file's version and shape, the ids it gives libraries, the accounts it
// hashes. A copy written beside the code falls behind when the server moves on; on 2026-12-08 the browser suite's
// settings.json, still the first format, kept 0.20's server from starting at all. So the scripts that start a server
// (scripts/, the page's end-to-end suite) start it on an empty data folder and set it up the way a person does: accounts
// through /api/users, libraries through /api/settings. Red while any of them names one of the server's data files.
//
//   node --test scripts/gate/no-hand-data.test.mjs      (the gate's plan step)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

/** The server's own data files: what it writes in its data folder and reads at its start. */
const DATA = ['settings.json', 'subsonic-users.json', 'catalogue.sqlite', 'userdata.sqlite', 'library.sqlite'];
/** Where the scripts that start a server live. */
const PLACES = ['scripts', 'web/e2e'];

/** The files that read the server's data and write none of it, named here with why. The rehearsal's copy
 *  (scripts/gate/scrub.mjs, SRV-12) reads production's data folder into a new one, its personal data replaced: its fields
 *  list and its vectors name the data files as rules and fixtures, and no server starts on data written by hand. */
export const READERS = ['scripts/gate/scrub-fields.txt', 'scripts/gate/scrub.test.mjs'];

/** The files the guard reads: the places' files but its own and the readers. Pure. */
export function scanned(files) {
  return files.filter((f) => f !== 'scripts/gate/no-hand-data.test.mjs' && !READERS.includes(f));
}

/** Each line of `text` naming one of the data files: `file:line: name`. Pure. */
export function handData(file, text) {
  return text.split('\n').flatMap((line, i) => DATA.filter((d) => line.includes(d)).map((d) => `${file}:${i + 1}: ${d}`));
}

test('a line naming a data file is found, one finding a name', () => {
  assert.deepEqual(handData('s.sh', 'a\ncat > "$D/data/settings.json" <<JSON\nb'), ['s.sh:2: settings.json']);
  assert.deepEqual(handData('s.sh', 'printf x > subsonic-users.json; ls catalogue.sqlite'), ['s.sh:1: subsonic-users.json', 's.sh:1: catalogue.sqlite']);
  assert.deepEqual(handData('s.sh', 'curl -X PUT "$URL/api/settings"'), []);
});

test("the readers and the guard itself are not read, every other file is", () => {
  const files = ['scripts/gate.sh', 'scripts/gate/no-hand-data.test.mjs', ...READERS, 'web/e2e/a.e2e.mjs'];
  assert.deepEqual(scanned(files), ['scripts/gate.sh', 'web/e2e/a.e2e.mjs']);
});

test('no script that starts a server writes its data by hand', () => {
  const files = execFileSync('git', ['ls-files', ...PLACES], { encoding: 'utf8' }).split('\n').filter(Boolean);
  const found = scanned(files).flatMap((f) => handData(f, readFileSync(f, 'utf8')));
  assert.deepEqual(found, [], 'set it up through the API instead');
});
