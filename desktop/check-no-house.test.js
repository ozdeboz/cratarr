// The house check reads the page the package carries (`npm test`; the gate's light finding, 2026-12-12): page/ is copied
// from web/dist and shipped as resources/page, so the copy itself is checked before electron-builder, whatever build it came
// from. A page folder holding a private address fails `npm run check`, the hit named by file and line only; the settings' own
// example address, and an address inside a picture or a binary file, pass. The addresses are made as the test runs, in a
// folder of its own.
'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');
const { spawnSync } = require('node:child_process');

/** A private address, and the settings' own example of one, made here so that no source holds them. */
const PRIVATE = ['192', '168', '7', '23'].join('.');
const EXAMPLE = ['192', '168', '1', '5'].join('.');

/** `npm run check` over a page folder of its own holding `files` (its path inside → text or bytes): its exit code and words. */
function checked(files) {
  const page = fs.mkdtempSync(path.join(os.tmpdir(), 'cratarr-page-'));
  try {
    for (const [name, body] of Object.entries(files)) {
      fs.mkdirSync(path.dirname(path.join(page, name)), { recursive: true });
      fs.writeFileSync(path.join(page, name), body);
    }
    const run = spawnSync(process.execPath, [path.join(__dirname, 'check-no-house.js'), page], { encoding: 'utf8' });
    return { status: run.status, said: run.stderr };
  } finally {
    fs.rmSync(page, { recursive: true, force: true });
  }
}

test('a page folder holding a private address fails the check, the hit named by file and line only', () => {
  const run = checked({ 'index.html': '<!doctype html>\n<p>Cratarr</p>\n', 'assets/app.js': `let a = 1;\nfetch("http://${PRIVATE}:4533/");\n` });
  assert.equal(run.status, 1, run.said);
  assert.match(run.said, /^page\/assets\/app\.js:2: a house-specific address or name$/m);
  assert.ok(!run.said.includes(PRIVATE), 'the address itself is never said');
});

test("the settings' example address, a picture and a binary file pass", () => {
  const binary = Buffer.concat([Buffer.from([0, 1, 2]), Buffer.from(PRIVATE)]);
  const run = checked({ 'assets/settings.js': `placeholder: "${EXAMPLE}"\n`, 'icon.png': PRIVATE, 'data.bin': binary });
  assert.equal(run.status, 0, run.said);
});
