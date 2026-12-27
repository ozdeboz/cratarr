// LOOK-2: the notes of Discover's look as the page says them: those with a day, the day their picks are from, as the app says a day.
import test from 'node:test';
import assert from 'node:assert/strict';
import { noteWords } from '../src/lib/discover/noteWords.ts';
import { when } from '../src/lib/ui/when.ts';

test('a look says its notes, and the day its last picks are from', () => {
  const from = new Date(2026, 11, 20, 12).getTime() / 1000;
  const notes = ['ListenBrainz has made no recommendations for you yet.'];
  const dated = [{ text: "ListenBrainz didn't answer. Showing its new releases from", from }];
  assert.deepEqual(noteWords({ notes, dated }), [...notes, `ListenBrainz didn't answer. Showing its new releases from ${when(from)}.`]);
  assert.deepEqual(noteWords({ notes }), notes, 'words alone stay as they are');
});
