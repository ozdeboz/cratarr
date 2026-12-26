// Every error a user sees is in the log (SCENARIOS-LOG LOG.2; the repository audit of 2026-12-10, item 2): a page's own error
// reaches the server's log through lib/core/pageLog, which the toast and Notice call as they show one. A line a component
// draws in its own look (`<p class="error" role="alert">`) said nothing to the log, so what a page showed stayed unknown
// (0.19.2's album item: "No page log line, so what the panel showed is unknown"). Each such line says its words to the log
// as it shows, as Notice does; a view's crash is said on this page's own log (lib/ui/PanelBoundary). The track menu's Details
// said "The file can't be read." for any failure, Cratarr out of reach and a slow answer too: it says what failed. Red first:
// twenty lines drew an error no log heard of.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { srcText as read, svelteFiles as svelte } from './harness/pageSource.ts';

/** Where an alert says itself to a log already: Notice, and a view's crash (lib/core/deviceLog). */
const SAID = ['lib/ui/Notice.svelte', 'lib/ui/PanelBoundary.svelte'];

test('every error line a component draws itself says its words to the log', () => {
  const unsaid = svelte('.')
    .filter((f) => !SAID.includes(f))
    .flatMap((f) =>
      read(f)
        .split('\n')
        .flatMap((line, i) => (/role="alert"/.test(line) && !/\{@attach shownLine\(/.test(line) ? [`${f}:${i + 1}`] : [])),
    );
  assert.deepEqual(unsaid, [], 'an error line no log hears of');
});

test('the error lines drawn without an alert are alerts, said to the log', () => {
  assert.match(read('lib/health/ReplaceTrackSheet.svelte'), /\{#if error\}\s*<p class="why" role="alert" \{@attach shownLine\(error, /, "the replace sheet's");
  assert.match(read('lib/health/HealthRenumber.svelte'), /\{#if error\}\s*<p class="muted" role="alert" \{@attach shownLine\(error, /, "the renumbering's");
});

test("the track menu's Details says what failed, in a Notice", () => {
  const menu = read('lib/records/TrackMenu.svelte');
  assert.doesNotMatch(menu, /The file can't be read\./, 'every failure said as a file that cannot be read');
  assert.match(menu, /\{:else if detailsFailed\}\s*<Notice text=\{detailsFailed\}/, "Details' failure in its own words");
});
