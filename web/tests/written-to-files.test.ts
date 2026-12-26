// Catalogue's "Written to files" (decision 0097) offers what a review on the page can write: types and years (Health's "Files that
// differ from their types and years"). No page opens a review of the words, so none of them is offered or said to be written.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WRITTEN, writtenLine } from '../src/lib/settings/written.ts';

const kinds = (type: boolean, words: boolean) => [
  { kind: 'type' as const, write: type },
  { kind: 'year' as const, write: type },
  ...(['genre', 'style', 'mood', 'tag'] as const).map((kind) => ({ kind, write: words })),
];

test('Written to files offers types and years alone', () => {
  assert.deepEqual(WRITTEN.map((r) => r.name), ['Types and years']);
});

test('its row in Catalogue names what is written, a word switched on before not', () => {
  assert.equal(writtenLine(kinds(true, true)), 'Types and years');
  assert.equal(writtenLine(kinds(false, true)), 'Nothing');
  assert.equal(writtenLine(kinds(false, false)), 'Nothing');
});
