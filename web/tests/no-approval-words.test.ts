// SD3: no approval words (SCENARIOS-DC2 SD3, SB1; lane E run 1 removed `/api/requests/decide`). The page's half: the fallbacks to
// "Approved" go (lib/requests/requestState.ts, its `standing` where the server's state says nothing more than wanted), the Queue list goes
// (lib/requests/requestLists.ts), RequestsPanel says no approval word, and the dead post (`decideRequests`) and its one use go. A source scan
// of the files named, as the scenario's `no_approval_words_remain` is (Discover's own "Approved" is page run 9's file: it waits).
// One button is called so again (the owner, 2026-12-26): Approve on a request that waits for an administrator (WNT-4), and the list of
// what waits so, for those who answer requests.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { apiSource } from './api-source.ts';

const read = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
const { standing, cardStanding } = await import('../src/lib/requests/requestState.ts');
/** The one button that says it. */
const WNT4 = 'label="Approve"';
const { REQUESTS_LISTS } = await import('../src/lib/requests/requestLists.ts');

test('SD3: a request wanted with nothing more said reads the server\'s own words, never "Approved"', () => {
  const said = (t: number) => `at ${t}`;
  const wanted = { status: 'approved', at: 5, state: { state: 'wanted' } as never };
  assert.equal(standing(wanted, said), 'On its way');
  assert.equal(standing({ status: 'approved', at: 5 }, said), 'On its way', 'a request just made, no state yet');
  assert.equal(cardStanding(wanted, said), 'On its way');
  for (const f of ['lib/requests/requestState.ts', 'lib/requests/requestLists.ts', 'lib/requests/RequestsPanel.svelte', 'lib/requests/requests.svelte.ts'])
    assert.doesNotMatch(read(f).replace(WNT4, ''), /'Approved'|"Approved"|>Approved|Approve\b|approve come here|Approved requests/, `${f}: an approval word`);
  assert.equal(read('lib/requests/RequestsPanel.svelte').split(WNT4).length, 2, 'the one button');
});

test('SD3: Requests has no Queue', () => {
  assert.deepEqual(REQUESTS_LISTS.map((l) => l.id), ['mine', 'waiting', 'lidarr', 'soulseek']);
  assert.ok(!REQUESTS_LISTS.some((l) => l.label === 'Queue' || l.name === 'Queue'));
  assert.doesNotMatch(read('App.svelte'), /'waiting' : 'mine'/, 'Requests opens on one\'s own');
});

test('SD3: the dead post to /api/requests/decide goes, and its use', () => {
  assert.doesNotMatch(apiSource(), /decideRequests|\/api\/requests\/decide/);
  assert.doesNotMatch(read('lib/requests/requests.svelte.ts'), /decideRequests|export async function decide\(/);
});
