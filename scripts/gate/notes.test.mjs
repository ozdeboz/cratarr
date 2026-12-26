// Release notes as code (notes.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cut, fragment, releases, section } from './notes.mjs';

const lines = (...ls) => ls.join('\n');

test("a fragment's kind, highlight and one line are read", () => {
  assert.deepEqual(fragment(lines('---', 'kind: fixed', '---', '**A record retires,** wherever its', 'last track went.', '')), {
    kind: 'fixed',
    highlight: false,
    line: '**A record retires,** wherever its last track went.',
  });
  assert.deepEqual(fragment(lines('---', 'kind: new', 'highlight: true', '---', 'Crates from a few words.')), {
    kind: 'new',
    highlight: true,
    line: 'Crates from a few words.',
  });
});

test('a fragment out of shape is refused, naming why', () => {
  const refused = [
    lines('kind: new', 'No front matter.'),
    lines('---', 'kind: added', '---', 'An unknown kind.'),
    lines('---', 'kind: new', 'highlight: yes', '---', 'A highlight that is no boolean.'),
    lines('---', 'kind: new', 'area: library', '---', 'A field it does not know.'),
    lines('---', 'kind: new', '---', ''),
    lines('---', 'kind: new', '---', 'One line,', '', 'then a second paragraph.'),
    lines('---', 'kind: new', '---', '- a list item, not a line'),
  ];
  for (const text of refused) assert.throws(() => fragment(text), undefined, text);
});

test("a release's section: highlights first, then new, changed and fixed, each by its fragments' ids", () => {
  const f = (id, kind, line, highlight = false) => ({ id, kind, highlight, line });
  const got = section('0.20.1', '2026-12-20', [f('b', 'fixed', 'Fix B.'), f('a', 'fixed', 'Fix A.'), f('c', 'new', 'Big.', true), f('d', 'changed', 'Moved.')]);
  assert.equal(got, lines('## 0.20.1 - 2026-12-20', '', '### Highlights', '', '- Big.', '', '### Changed', '', '- Moved.', '', '### Fixed', '', '- Fix A.', '- Fix B.', ''));
});

const LOG = lines(
  '# Changelog',
  '',
  'Every release, newest first.',
  '',
  '## 0.19.1 - 2026-12-09',
  '',
  '### Fixed',
  '',
  '- One.',
  '',
  '## 0.19.0 - 2026-12-01',
  '',
  '### New',
  '',
  '- Two.',
  '',
);

test("the changelog's releases are read newest first; one out of shape or out of order is refused", () => {
  assert.deepEqual(releases(LOG), [
    { version: '0.19.1', date: '2026-12-09', groups: ['Fixed'] },
    { version: '0.19.0', date: '2026-12-01', groups: ['New'] },
  ]);
  assert.throws(() => releases(LOG.replace('## 0.19.1 - 2026-12-09', '## 0.19.1')), /0\.19\.1/);
  assert.throws(() => releases(LOG.replace('### Fixed', '### Bugs')), /Bugs/);
  assert.throws(() => releases(LOG.replace('0.19.1 - 2026-12-09', '0.18.9 - 2026-12-09')), /order/);
  assert.throws(() => releases(LOG.replace('2026-12-09', '2026-11-09')), /order/);
});

test('the cut puts its release first and refuses one already there or older than the newest', () => {
  const s = section('0.20.0', '2026-12-20', [{ id: 'a', kind: 'new', highlight: false, line: 'Three.' }]);
  const after = cut(LOG, s);
  assert.deepEqual(releases(after).map((r) => r.version), ['0.20.0', '0.19.1', '0.19.0']);
  assert.ok(after.startsWith(lines('# Changelog', '', 'Every release, newest first.', '', '## 0.20.0 - 2026-12-20')));
  assert.throws(() => cut(after, s), /0\.20\.0/);
  assert.throws(() => cut(LOG, section('0.18.0', '2026-12-20', [{ id: 'a', kind: 'new', highlight: false, line: 'Old.' }])), /order/);
});
