// The page says shared (the point release's wording in docs/plans.md): Settings' Libraries names the
// main library as the music everyone here shares. This reads the source where a page needs a whole app to run.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { srcText as source } from './harness/pageSource.ts';

test('Libraries names the main library as the music everyone here shares', () => {
  const page = source('lib/settings/LibrariesPart.svelte');
  assert.ok(
    page.includes(
      '"Main library: the music everyone here shares, every one equal; the first in this list is where music goes when nothing else is said. Incoming: new music waiting to be heard and added.";',
    ),
    "Use's more, the whole sentence",
  );
  assert.doesNotMatch(page, /household/i);
});
