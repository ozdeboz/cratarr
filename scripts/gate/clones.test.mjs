// The duplicated-code check counts code, not the attributes over it (the owner, 2026-12-15, by question). Two types that
// each say their own wire shape share their attribute stack and their header, and that stack alone was a clone. So a line
// made only of Rust attributes (`#[…]`, `#![…]`) or of a Kotlin annotation (`@Name`, `@Name(…)`) is skipped, in every
// codebase, by one setting in web/.jscpd.json (jscpd's own ignorePattern). jscpd drops that line's tokens and reads the
// code on either side of it on as one, so code shared between or after attributes is still a clone; an attribute on a line
// with code keeps that line counted. jscpd runs here with the repository's config, on pairs this test writes to a folder of
// their own.
//
//   node --test scripts/gate/clones.test.mjs      (the gate's plan step, after the page's install)
//
// It needs jscpd's binary for this machine, which the page's install brings in its platform's package. Without it the test
// fails, saying so: it never skips, as a skip would hide the rule.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const WEB = fileURLToPath(new URL('../../web/', import.meta.url));

/** jscpd with the repository's config on `files` (path → text, folders made as named) alone in a folder: each clone's two
 * files (by name, in order) and the lines it spans in the first. */
function clones(files) {
  const dir = mkdtempSync(join(tmpdir(), 'clones-'));
  try {
    const code = join(dir, 'code');
    mkdirSync(code);
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(code, name)), { recursive: true });
      writeFileSync(join(code, name), text);
    }
    const out = join(dir, 'out');
    const jscpd = join(WEB, 'node_modules', 'jscpd', 'run-jscpd.js');
    const run = spawnSync(process.execPath, [jscpd, '--config', join(WEB, '.jscpd.json'), '--output', out, '--silent', code], { cwd: WEB, encoding: 'utf8' });
    if (run.status !== 0) throw new Error(`jscpd did not run here (exit ${run.status}): ${run.error ?? ''}${run.stderr}`);
    return JSON.parse(readFileSync(join(out, 'jscpd-report.json'), 'utf8')).duplicates.map((c) => {
      const [first, second] = [c.firstFile, c.secondFile].sort((a, b) => basename(a.name).localeCompare(basename(b.name)));
      return { files: `${basename(first.name)} ${basename(second.name)}`, lines: [first.start, first.end] };
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** A wire type after another type, its attributes and header those of every refusal the page reads. */
const refusal = (before, field, variants) => `pub struct ${before} {
    pub ${field},
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Refused {
${variants}
}
`;

/** A test class under a stack of annotations, its one test its own. */
const annotated = (name, body) => `@RunWith(AndroidJUnit4::class)
@Config(sdk = [34, 35], manifest = Config.NONE, qualifiers = "en-rUS-w360dp")
@OptIn(ExperimentalCoroutinesApi::class, ExperimentalStdlibApi::class)
@Suppress("UNCHECKED_CAST", "DEPRECATION", "UNUSED_PARAMETER")
@LooperMode(LooperMode.Mode.PAUSED)
@Deprecated("old", ReplaceWith("newer(first, second)"))
class ${name} {
    ${body}
}
`;

test('a stack of attributes or annotations and a header, alike in two files, is no clone', () => {
  const found = clones({
    'keep.rs': refusal('CopySheet', 'folder: String', '    NeedsYear,\n    Other(String),'),
    'replace.rs': refusal('ReplaceCovers', 'current: Option<String>', '    Missing { path: PathBuf },\n    Busy,'),
    'KeepTest.kt': annotated('KeepTest', '@Test fun keeps() = assertEquals(1, keep())'),
    'ReplaceTest.kt': annotated('ReplaceTest', '@Test fun replaces() = assertTrue(replace().isEmpty())'),
  });
  assert.deepEqual(found, []);
});

/** Short runs of code between attribute lines, each run too short to be a clone alone. */
const steps = (only) => `pub fn only_${only}() -> u8 { 1 }

mod tests {
    #[test]
    fn first() {
        assert_eq!(parse("a b"), vec!["a", "b"]);
    }

    #[test]
    #[ignore = "slow"]
    fn second() {
        assert_eq!(parse("c d"), vec!["c", "d"]);
    }

    #[test]
    fn third() {
        assert_eq!(parse("e f"), vec!["e", "f"]);
    }
}
`;

/** Code between annotation lines. */
const pressed = (name) => `class ${name} {
    @Test
    @Suppress("UNCHECKED_CAST")
    fun steps() {
        val asked = RemoteVolume.press(null, 50, 1, 0L)
        assertEquals(55, asked.level)
        @Suppress("DEPRECATION")
        val again = RemoteVolume.press(asked, 50, 1, 10L)
        assertEquals(60, again.level)
        assertEquals(12, RemoteVolume.shown(again, 50, 10L))
    }
}
`;

/** Attributes each on a line with code. */
const inline = (only) => `pub fn only_${only}() -> u8 { 2 }
#[inline] pub fn shared(a: u32, b: u32) -> u32 { a.wrapping_add(b).rotate_left(3) ^ 0x5a5a }
#[must_use] pub fn other(a: &[u8]) -> Vec<u8> { a.iter().map(|x| x ^ 0x5a).collect() }
#[cfg(test)] const PAIRS: [(u8, u8); 2] = [(1, 2), (3, 4)];
#[allow(unused)] fn third(x: Option<u8>) -> u8 { x.unwrap_or_default() }
#[allow(dead_code)] fn fourth(y: u8) -> bool { y > 3 }
`;

test('code shared between or after attribute and annotation lines is still a clone, read on across them', () => {
  const found = clones({
    'steps_a.rs': steps('a'),
    'steps_b.rs': steps('b'),
    'StepsA.kt': pressed('StepsA'),
    'StepsB.kt': pressed('StepsB'),
    'inline_a.rs': inline('a'),
    'inline_b.rs': inline('b'),
  });
  assert.deepEqual(found.map((c) => c.files).sort(), ['StepsA.kt StepsB.kt', 'inline_a.rs inline_b.rs', 'steps_a.rs steps_b.rs']);
  const [first, last] = found.find((c) => c.files === 'steps_a.rs steps_b.rs').lines;
  assert.ok(first <= 5 && last >= 17, `one clone over the first test to the third, not cut at the attributes: lines ${first}-${last}`);
});

// A mover fixture is a tree as it is and the tree the mover should make of it (tools/code-shape/mover/tests/fixtures/<name>/
// in and out): its files are copies by design, each a test's input and answer, so a fixture's files are not read for
// duplicated code. The same code anywhere else still is.
test("a mover fixture's trees are no clone; the same code elsewhere still is", () => {
  const fixture = 'tools/code-shape/mover/tests/fixtures/moves';
  const found = clones({
    [`${fixture}/in/crates/a/src/util.rs`]: steps('a'),
    [`${fixture}/out/crates/b/src/util.rs`]: steps('a'),
    'server/crates/a/src/kept.rs': steps('a'),
    'server/crates/b/src/held.rs': steps('a'),
  });
  assert.deepEqual(found.map((c) => c.files).sort(), ['held.rs kept.rs']);
});

// A .svelte file is read three ways: its script as TypeScript, its markup as html, its style as css. The markup's reading
// keeps a script's and a style's tags but nothing between them, so two different scripts, or two different styles, read
// alike there, and a clone of shared markup ran on through the script above it or the style below it (two panels' 314
// lines, 2026-12-16: the owner, by question, "1 now"). The script is still read as TypeScript, so a script two files share
// is still a clone.

/** A component: its script, its markup and its style if any, each given without the tags around it. */
const component = (script, markup, style) =>
  `<script lang="ts">\n${script}</script>\n\n${markup}${style ? `\n<style>\n${style}</style>\n` : ''}`;
/** The line a component's markup starts on: after the script's tags, its lines and one empty line. */
const markupStart = (script) => script.split('\n').length + 3;

const downloadsScript = `  import { onMount } from 'svelte';
  let items: string[] = $state([]);
  let query = $state('');
  const title = 'Downloads';
  async function load() { const r = await fetch('/api/downloads'); items = await r.json(); }
  onMount(load);
  const shown = $derived(items.filter((i) => i.includes(query)).slice(0, 50));
`;
const requestsScript = `  import { requests, refresh } from './requests';
  let query = $state('');
  const title = 'Requests';
  let open = $state(false);
  function toggle(id: number) { open = !open; refresh(id).catch((e) => console.warn('refresh failed', e)); }
  const rows = $derived($requests.filter((r) => r.name.toLowerCase().startsWith(query.toLowerCase())));
`;
/** Two panels' shared opening: a glass bar with its crumbs, its close and its search. */
const opening = `<section class="panel">
  <header class="glass">
    <nav class="crumbs" aria-label="Where you are"><a href="/">Home</a> / <a href="/library">Library</a> / <span>{title}</span></nav>
    <button class="close" type="button" aria-label="Close" onclick={() => history.back()}>Close</button>
    <div class="tools"><input type="search" placeholder="Search" bind:value={query} /><button type="button">Go</button></div>
  </header>
`;
/** Two panels' shared closing: a bottom bar and the panel's end. */
const closing = `  <footer class="glass bottom">
    <button type="button" class="more" onclick={() => (open = !open)}>More</button>
    <span class="count" aria-live="polite">{count} of {total} shown, {hidden} hidden by your filters</span>
    <a class="all" href="/library/all?sort=added&amp;order=desc">Everything</a>
  </footer>
</section>
`;
const downloadsList = '  <ul>{#each shown as i}<li>{i}</li>{/each}</ul>\n</section>\n';
const requestsTable = '  <table>{#each rows as r}<tr onclick={() => toggle(r.id)}><td>{r.name}</td></tr>{/each}</table>\n</section>\n';

test("a svelte file's different script above or style below is no part of a clone of its markup", () => {
  const above = clones({
    'DownloadsPanel.svelte': component(downloadsScript, opening + downloadsList),
    'RequestsPanel.svelte': component(requestsScript, opening + requestsTable),
  });
  assert.deepEqual(above.map((c) => c.files), ['DownloadsPanel.svelte RequestsPanel.svelte']);
  const start = markupStart(downloadsScript);
  assert.ok(above[0].lines[0] >= start, `the shared opening alone, from line ${start}: lines ${above[0].lines.join('-')}`);

  const downloads = '<section class="panel">\n' + downloadsList.replace('</section>\n', '') + closing;
  const below = clones({
    'DownloadsPanel.svelte': component(downloadsScript, downloads, '  .panel { display: grid; gap: 0.5rem; }\n  ul { list-style: none; margin: 0; padding: 0; }\n  .more { font-weight: 600; color: var(--accent); }\n'),
    'RequestsPanel.svelte': component(requestsScript, '<section class="panel">\n' + requestsTable.replace('</section>\n', '') + closing, '  .panel { display: flex; flex-direction: column; }\n  table { border-collapse: collapse; width: 100%; }\n'),
  });
  assert.deepEqual(below.map((c) => c.files), ['DownloadsPanel.svelte RequestsPanel.svelte']);
  const end = markupStart(downloadsScript) + downloads.split('\n').length - 2;
  assert.ok(below[0].lines[1] <= end, `the shared closing alone, to line ${end}: lines ${below[0].lines.join('-')}`);
});

test('a script two svelte files share is still a clone, read as TypeScript', () => {
  const shared = `  import { onMount } from 'svelte';
  let items: string[] = $state([]);
  let query = $state('');
  async function load() { const r = await fetch('/api/items?limit=200&order=added'); items = await r.json(); }
  onMount(load);
  const shown = $derived(items.filter((i) => i.toLowerCase().includes(query.toLowerCase())).slice(0, 50));
  function pick(i: string) { query = i; void load(); }
`;
  const found = clones({
    'OneList.svelte': component(shared, '<ul>{#each shown as i}<li>{i}</li>{/each}</ul>\n'),
    'TwoList.svelte': component(shared, '<ol class="two">{#each shown as i}<li><button onclick={() => pick(i)}>{i}</button></li>{/each}</ol>\n'),
  });
  assert.deepEqual(found.map((c) => c.files), ['OneList.svelte TwoList.svelte']);
  const [first, last] = found[0].lines;
  assert.ok(first >= 2 && last <= markupStart(shared) - 3, `the script's lines alone: ${first}-${last}`);
});

// A Rust file's imports say what it reads, not what it does: two parts of one store that read the same types open with the
// same `use` lines, and those lines alone were a clone (S11's landing, 2026-12-18: the owner, by question, "Ignore use
// lines"). So a file's own `use` statement, at the start of its line (`pub use` too, and one over several lines), is
// skipped like an attribute line. One inside a function or a module's block is indented and counted as the code it sits in,
// so code that differed only by its local imports does not read on as one: measured, no pair rises.

/** A store part: the same imports above code of its own. */
const part = (code) => `use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::{AccountId, FolderKey};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
pub use anyhow::{Context, Result};
use rusqlite::{
    Connection,
    OptionalExtension,
    params,
};
use super::super::{UserData, Stale, now, now_ms};

${code}
`;

test('the same use statements above code of its own are no clone', () => {
  const found = clones({
    'account.rs': part('pub fn settings_in(c: &Connection, user: &AccountId) -> Result<i64> { Ok(c.last_insert_rowid() + user.0) }\n'),
    'visuals.rs': part('pub fn look_of(ud: &UserData, at: Duration) -> Option<String> { ud.look(at.as_secs()).ok().flatten() }\n'),
  });
  assert.deepEqual(found, []);
});

/** Shared code under its own imports, a `use` of its own inside it counted as its code. */
const shared = (imports) => `${imports}

pub fn tables(c: &rusqlite::Connection) -> Vec<String> {
    let mut q = c.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name").unwrap();
    use std::collections::BTreeSet;
    let seen: BTreeSet<String> = q.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    seen.into_iter().filter(|n| !n.starts_with("sqlite_")).map(|n| n.to_lowercase()).collect()
}
`;

test('code two files share under different imports is still a clone', () => {
  const found = clones({
    'opening.rs': shared('use std::path::Path;\nuse crate::catalogue::Catalogue;'),
    'userdata.rs': shared('use std::sync::Arc;\nuse cratarr_core::db::step::Step;\nuse super::open_steps::for_tests;'),
  });
  assert.deepEqual(found.map((c) => c.files), ['opening.rs userdata.rs']);
});

// A Kotlin file's imports say what it reads, as Rust's do: the Android app's unit tests open with the same `package` line
// and the same imports of JSON and JUnit, and those lines alone were a clone (0.19.9 merged into 0.20: PageStartTest and
// QueueKeptTest, 9 lines; Downloads.kt and Kept.kt, 6). So a file's own `package` line and `import` lines, at the start of
// their lines, are skipped like Rust's `use` lines, and code two files share below them is still a clone.

/** An Android unit test: the same package and imports above a test of its own. */
const unitTest = (name, body) => `package app.cratarr

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class ${name} {
    ${body}
}
`;

test('the same package and import lines above code of its own are no clone', () => {
  const found = clones({
    'PageStartTest.kt': unitTest('PageStartTest', '@Test fun startsAtTheTrackTapped() = assertEquals(2, PageStart.index(JSONArray("[1,2,3]"), 1))'),
    'QueueKeptTest.kt': unitTest('QueueKeptTest', '@Test fun keepsWhatIsAhead() = assertTrue(QueueKept.kept(JSONObject(), File("q")).isEmpty())'),
  });
  assert.deepEqual(found, []);
});

/** Shared Kotlin code under its own package and imports. */
const sharedKt = (head) => `${head}

internal fun heldBack(list: JSONArray, from: Int): List<String> {
    val out = ArrayList<String>(list.length())
    for (i in from until list.length()) {
        val item = list.getJSONObject(i)
        val id = item.optString("id", "").trim()
        if (id.isEmpty() || id.startsWith("local:")) continue
        if (item.optBoolean("hidden", false)) continue
        out.add(id)
    }
    return out.distinct().take(200)
}
`;

test('Kotlin code two files share under different imports is still a clone', () => {
  const found = clones({
    'Downloads.kt': sharedKt('package app.cratarr\n\nimport org.json.JSONArray\nimport androidx.media3.exoplayer.offline.Download'),
    'Kept.kt': sharedKt('package app.cratarr.kept\n\nimport org.json.JSONArray\nimport androidx.work.WorkManager\nimport java.io.File'),
  });
  assert.deepEqual(found.map((c) => c.files), ['Downloads.kt Kept.kt']);
});
