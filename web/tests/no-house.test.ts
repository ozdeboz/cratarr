// The page as built holds no house's address or name (the owner, 2026-10-29: no hard-coded IP addresses or other
// house-specific endpoints in builds; the audit of 2026-12-10, M8). The server's image, the desktop app and the Android app
// each carry the same web/dist, so the page's build checks it where it is made (scripts/check-no-house.mjs).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { houseHits } from '../scripts/check-no-house.mjs';

/** The hits in a made-up built page of `files` (name → text). */
function hits(files: Record<string, string>, env: Record<string, string> = {}): string[] {
  const dir = mkdtempSync(join(tmpdir(), 'page-'));
  try {
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, name)), { recursive: true });
      writeFileSync(join(dir, name), text);
    }
    return houseHits(dir, env);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('a private address in the built page is a hit, by file and line', () => {
  assert.deepEqual(hits({ 'assets/index.js': 'let a=1;\nfetch("http://10.1.2.3:8080/api")' }), ['assets/index.js:2']);
  assert.deepEqual(hits({ 'assets/deep/a.css': 'x{}', 'index.html': '<a href="http://169.254.0.9/">' }), ['index.html:1']);
});

test("the settings' examples, minified property access and a library's own names are not", () => {
  const page = ['e.local&&t.local', 'javaemul.internal.Foo;nodespacing.internal', '"192.168.1.5" "192.168.1.10" "172.19.0.0/16"'];
  assert.deepEqual(hits({ 'assets/index.js': page.join('\n') }), []);
});

test('an example beside another private address is still a hit', () => {
  assert.deepEqual(hits({ 'a.js': '"192.168.1.5" "192.168.1.55"' }), ['a.js:1']);
});

test("a house's own names come from CRATARR_HOUSE_PATTERNS where the build runs", () => {
  const page = { 'a.js': 'x\nconnect("wss://cellar.example.net")' };
  assert.deepEqual(hits(page), []);
  assert.deepEqual(hits(page, { CRATARR_HOUSE_PATTERNS: 'nothing\\.here, cellar\\.example\\.net' }), ['a.js:2']);
});

test('pictures and other binary files are not read', () => {
  assert.deepEqual(hits({ 'skies/a.png': '10.1.2.3', 'b.bin': 'a\u000010.1.2.3' }), []);
});
