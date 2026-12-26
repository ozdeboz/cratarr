// CI's actions pinned by digest (the audit of 2026-12-10, M9): a tag can be moved to other code, a commit's sha cannot, so
// each `uses:` names a full commit sha, its release kept beside it as a comment for the reader and for updates. Run by the
// gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

/** Each `uses:` line of a workflow that names no full commit sha with its release beside it: `file:line: what it uses`. */
export function unpinned(file, text) {
  return text.split('\n').flatMap((line, i) => {
    const m = line.match(/^\s*(?:- )?uses:\s*(\S+)(.*)$/);
    if (!m || m[1].startsWith('./') || /^[\w.-]+\/[\w./-]+@[0-9a-f]{40}$/.test(m[1]) && /^\s+# v\d+(\.\d+)*$/.test(m[2])) return [];
    return [`${file}:${i + 1}: ${m[1]}`];
  });
}

test('a tag, a short sha or a sha with no release beside it is unpinned; a full sha with its release is not', () => {
  const sha = '11d5960a326750d5838078e36cf38b85af677262';
  const text = [
    '      - uses: actions/checkout@v4',
    `      - uses: actions/checkout@${sha} # v4.4.0`,
    `        uses: gradle/actions/setup-gradle@${sha} # v4.4.3`,
    '      - uses: actions/checkout@11d5960',
    `      - uses: actions/checkout@${sha}`,
    '      - uses: ./.github/actions/local',
    '      - run: echo uses: nothing',
  ].join('\n');
  assert.deepEqual(unpinned('ci.yml', text), ['ci.yml:1: actions/checkout@v4', 'ci.yml:4: actions/checkout@11d5960', `ci.yml:5: actions/checkout@${sha}`]);
});

test("every action CI's workflows use is pinned by its commit's sha", () => {
  const dir = new URL('../../.github/workflows/', import.meta.url);
  const found = readdirSync(dir)
    .filter((n) => /\.ya?ml$/.test(n))
    .flatMap((n) => unpinned(n, readFileSync(new URL(n, dir), 'utf8').replaceAll('\r\n', '\n')));
  assert.deepEqual(found, [], 'pin each by the sha of its release, the release as a comment');
});
