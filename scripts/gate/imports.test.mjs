// APP-5's import check (imports.mjs), by hand vectors: the imports a file names, their paths, the tiers read from the spec,
// each path's place by the owner map, and the breaks counted. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { breaks, mapFindings, mapOf, placeOf, resolve, specifiers, tiersOf } from './imports.mjs';

test('a file names its imports, static, re-exported, bare and dynamic', () => {
  const text = [
    "import { a } from './a';",
    "import type { B } from '../b.svelte';",
    "import C from './C.svelte';",
    "export { d } from './d';",
    "export * from './e';",
    "import './f.css';",
    "const g = await import('./g');",
    "import { untrack } from 'svelte';",
    '<p>import nothing from here</p>',
  ].join('\n');
  assert.deepEqual(specifiers(text), ['./a', '../b.svelte', './C.svelte', './d', './e', './f.css', './g', 'svelte']);
});

test('a relative import resolves to its file; a package to nothing', () => {
  const files = new Set(['src/lib/a.ts', 'src/lib/b.svelte.ts', 'src/lib/C.svelte', 'src/lib/records/index.ts', 'src/App.svelte']);
  const has = (p) => files.has(p);
  assert.equal(resolve('src/lib/x.ts', './a', has), 'src/lib/a.ts');
  assert.equal(resolve('src/lib/x.ts', './b.svelte', has), 'src/lib/b.svelte.ts');
  assert.equal(resolve('src/lib/x.ts', './C.svelte', has), 'src/lib/C.svelte');
  assert.equal(resolve('src/lib/x.ts', './records', has), 'src/lib/records/index.ts');
  assert.equal(resolve('src/lib/records/x.ts', '../../App.svelte', has), 'src/App.svelte');
  assert.equal(resolve('src/lib/x.ts', 'svelte', has), null);
});

test("the spec's sentence gives the tiers, lowest first", () => {
  const spec = "### APP-5 x\n\nThe owners' tiers, from the bottom: playing; library and\nrecords; crates, playlists and listening. More.";
  assert.deepEqual(tiersOf(spec), [['playing'], ['library', 'records'], ['crates', 'playlists', 'listening']]);
});

test("a tiers sentence the check can't read is an error, never a shorter order", () => {
  const lead = "The owners' tiers, from the bottom: ";
  for (const spec of [
    'APP-5 names no tiers here.',
    `${lead}playing;; records.`,
    `${lead}playing; records and .`,
    `${lead}playing; records`,
    `${lead}playing; records and playing.`,
    `${lead}playing; Records.`,
  ]) {
    assert.throws(() => tiersOf(spec), /tiers/, spec);
  }
});

test('a path stands in its folder, or where the owner map names it until it moves', () => {
  const owners = ['records', 'playing'];
  const map = new Map([['src/lib/AlbumMenu.svelte', 'records'], ['src/lib/player/', 'playing'], ['src/lib/api.ts', 'core']]);
  assert.equal(placeOf('src/App.svelte', map, owners), 'top');
  assert.equal(placeOf('src/guest/Guest.svelte', map, owners), 'top');
  assert.equal(placeOf('src/lib/records/RecordEdit.svelte', map, owners), 'records');
  assert.equal(placeOf('src/lib/core/api.ts', map, owners), 'core');
  assert.equal(placeOf('src/lib/generated/Album.ts', map, owners), 'core');
  assert.equal(placeOf('src/lib/wasm/brake.ts', map, owners), 'core');
  assert.equal(placeOf('src/lib/ui/Icon.svelte', map, owners), 'ui');
  assert.equal(placeOf('src/lib/AlbumMenu.svelte', map, owners), 'records');
  assert.equal(placeOf('src/lib/player/port.svelte.ts', map, owners), 'playing');
  assert.equal(placeOf('src/lib/api.ts', map, owners), 'core');
  assert.equal(placeOf('src/lib/Unnamed.svelte', map, owners), null);
  const settings = new Map([['src/lib/settings/Item.svelte', 'ui']]);
  assert.equal(placeOf('src/lib/settings/Item.svelte', settings, ['settings']), 'ui', "a file the map names leaves its owner's folder");
  assert.equal(placeOf('src/lib/settings/LibrariesPart.svelte', settings, ['settings']), 'settings');
});

test("the owner map's lines, notes passed over", () => {
  const text = '# The owner map\nAlbumMenu.svelte\trecords\nplayer/\tplaying\n\n';
  assert.deepEqual([...mapOf(text)], [['src/lib/AlbumMenu.svelte', 'records'], ['src/lib/player/', 'playing']]);
});

test("the map's own findings: a file with no place, a line naming nothing, an owner with no tier", () => {
  const files = ['src/lib/AlbumMenu.svelte', 'src/lib/Loose.ts', 'src/lib/player/port.ts', 'src/lib/records/x.ts', 'src/App.svelte'];
  const map = new Map([
    ['src/lib/AlbumMenu.svelte', 'records'],
    ['src/lib/player/', 'playing'],
    ['src/lib/Gone.ts', 'records'],
    ['src/lib/tape/', 'playing'],
  ]);
  assert.deepEqual(mapFindings(files, map, ['records']), [
    'map: src/lib/Gone.ts names no file',
    'map: src/lib/player/ goes to playing, which has no tier',
    'map: src/lib/tape/ goes to playing, which has no tier',
    'map: src/lib/tape/ names no folder',
    'no place: src/lib/Loose.ts (the owner map names no owner)',
  ]);
});

test('the imports that break APP-5, counted by kind and owners', () => {
  const tiers = [['playing'], ['playlists'], ['records', 'crates']];
  const place = (p) => (p.startsWith('src/lib/') ? p.split('/')[2] : 'top');
  const imports = [
    ['src/lib/records/Menu.svelte', 'src/lib/playlists/Pick.svelte'], // down, a file its door lists: fine
    ['src/lib/records/Menu.svelte', 'src/lib/playlists/pick.svelte.ts'], // the same door's other file: fine
    ['src/lib/records/Menu.svelte', 'src/lib/playlists/Step.svelte'], // down, past the index
    ['src/lib/records/Menu.svelte', 'src/lib/playlists/Item.svelte'], // the same pair again
    ['src/lib/playlists/View.svelte', 'src/lib/records/index.ts'], // up
    ['src/lib/records/Menu.svelte', 'src/lib/crates/index.ts'], // across
    ['src/lib/ui/MenuSheet.svelte', 'src/lib/playing/index.ts'], // ui to an owner
    ['src/lib/core/api.ts', 'src/lib/ui/toast.svelte.ts'], // core to ui
    ['src/lib/core/api.ts', 'src/lib/core/reach.svelte.ts'], // within core: fine
    ['src/lib/ui/Row.svelte', 'src/lib/core/prefs.svelte.ts'], // ui to core: fine
    ['src/lib/crates/Card.svelte', 'src/lib/ui/Icon.svelte'], // an owner to ui: fine
    ['src/lib/crates/Card.svelte', 'src/lib/crates/rules.ts'], // within an owner: fine
    ['src/App.svelte', 'src/lib/records/RecordEdit.svelte'], // the shell wires anything: fine
    ['src/lib/crates/Card.svelte', 'src/App.svelte'], // the lib to the shell
  ];
  assert.deepEqual(
    [...breaks(imports, place, tiers, (o) => new Set(o === 'playlists' ? ['src/lib/playlists/Pick.svelte', 'src/lib/playlists/pick.svelte.ts'] : []))].sort(),
    [
      ['across records -> crates', 1],
      ['inside records -> playlists', 2],
      ['up core -> ui', 1],
      ['up crates -> top', 1],
      ['up playlists -> records', 1],
      ['up ui -> playing', 1],
    ],
  );
});
