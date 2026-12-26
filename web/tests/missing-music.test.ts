// Health's Missing music (docs/explanation/records-and-copies.md): rows as Health has them, a library read-only, a track with a way to say what
// it is now, asked first as it is for good. The page reads the source: it takes a whole app to run.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { apiSource } from './api-source.ts';

const source = (file: string) => readFileSync(new URL(`../src/lib/${file}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');

test('a track of Missing music opens to its reconnecting, and nothing else on Health does', () => {
  // F28.2: what can be done for an item is one piece (lib/health/HealthItemTools) by one when-table (lib/health/healthTools), Health's row and a
  // record's sheet alike; Health keeps no tools of its own.
  const tools = source('health/HealthItemTools.svelte');
  assert.ok(tools.includes("{#if has('reconnect')}<div class=\"tool\"><HealthReconnect track={x.track!} title={x.title} ongone={ongone} /></div>{/if}"));
  assert.equal(tools.match(/<HealthReconnect /g)?.length, 1);
  assert.ok(source('health/healthTools.ts').includes("['reconnect', (p, x) => p === 'library:missing' && !!x.track],"));
  assert.equal(source('health/HealthPanel.svelte').match(/<HealthReconnect /g), null);
});

test('a row says since when, as the finding does', () => {
  assert.ok(source('health/HealthPanel.svelte').includes('x.since ? `since ${since(x.since)}` : null'));
});

test('a found track is asked about, as it is for good, and the report is read again once done', () => {
  const tool = source('health/HealthReconnect.svelte');
  assert.ok(tool.includes('onclick={() => (asking = t)}'), 'a tap asks');
  assert.ok(tool.includes('<ConfirmSheet') && tool.includes('onconfirm={() => reconnect(t)}'), 'by the sheet every question has');
  assert.ok(tool.includes('await reconnectTrack(track, t.id);\n      ongone();'));
});

test('the library is searched by what the track was, the words free to change', () => {
  const tool = source('health/HealthReconnect.svelte');
  assert.ok(tool.includes('let query = $state(untrack(() => title));'));
  assert.ok(tool.includes('<input bind:value={query}'));
});

test('it asks the server to take it', () => {
  assert.ok(apiSource().includes("post<ReconnectAnswer>(route('/api/missing/reconnect'), { track, to })"));
});
