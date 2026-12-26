// APP-5's mover (moves.mjs), by hand vectors: where an owner's files go, an import rewritten when its file or its target
// moves, a path written out in a test or a list rewritten, what is left for a hand check, and the owner map's lines
// dropped. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { escapedNotes, mapWithout, movesFor, rewriteImports, rewritePaths } from './moves.mjs';

const MAP = new Map([
  ['src/lib/localPlayer.svelte.ts', 'playing'],
  ['src/lib/player/', 'playing'],
  ['src/lib/settings/Item.svelte', 'ui'],
  ['src/lib/AlbumMenu.svelte', 'records'],
]);
const FILES = [
  'src/lib/localPlayer.svelte.ts',
  'src/lib/player/clock.ts',
  'src/lib/player/port.svelte.ts',
  'src/lib/settings/Item.svelte',
  'src/lib/AlbumMenu.svelte',
  'src/lib/api.ts',
  'src/App.svelte',
];

test("an owner's files go into its folder: a loose file by its name, a folder whole, a file out of another owner's folder", () => {
  assert.deepEqual(movesFor(MAP, 'playing', FILES), {
    files: new Map([
      ['src/lib/localPlayer.svelte.ts', 'src/lib/playing/localPlayer.svelte.ts'],
      ['src/lib/player/clock.ts', 'src/lib/playing/player/clock.ts'],
      ['src/lib/player/port.svelte.ts', 'src/lib/playing/player/port.svelte.ts'],
    ]),
    folders: new Map([['src/lib/player', 'src/lib/playing/player']]),
  });
  assert.deepEqual(movesFor(MAP, 'ui', FILES).files, new Map([['src/lib/settings/Item.svelte', 'src/lib/ui/Item.svelte']]));
});

test('a move onto a file that is there, or two files onto one path, is refused', () => {
  assert.throws(() => movesFor(MAP, 'ui', [...FILES, 'src/lib/ui/Item.svelte']), /src\/lib\/ui\/Item\.svelte/);
  const twice = new Map([...MAP, ['src/lib/Item.svelte', 'ui']]);
  assert.throws(() => movesFor(twice, 'ui', [...FILES, 'src/lib/Item.svelte']), /src\/lib\/ui\/Item\.svelte/);
});

const MOVES = movesFor(MAP, 'playing', FILES);
const HAS = (p) => FILES.includes(p);

test('an import into a moved file is rewritten, its form kept: no extension, a .svelte module, a query', () => {
  const text = [
    "import { play } from './localPlayer.svelte';",
    "import { tick } from './player/clock';",
    "import port from './player/port.svelte.ts?url';",
    "import { get } from './api';",
  ].join('\n');
  assert.deepEqual(rewriteImports(text, 'src/lib/AlbumMenu.svelte', MOVES.files, HAS), {
    text: [
      "import { play } from './playing/localPlayer.svelte';",
      "import { tick } from './playing/player/clock';",
      "import port from './playing/player/port.svelte.ts?url';",
      "import { get } from './api';",
    ].join('\n'),
    notes: [],
  });
});

test('a moved file reaches out from its new folder; one moved beside it stays as written', () => {
  const text = [
    "import { get } from './api';",
    "import { tick } from './player/clock';",
    "import App from '../App.svelte';",
    "const w = new Worker(new URL('./player/clock.ts', import.meta.url));",
  ].join('\n');
  assert.equal(
    rewriteImports(text, 'src/lib/localPlayer.svelte.ts', MOVES.files, HAS).text,
    [
      "import { get } from '../api';",
      "import { tick } from './player/clock';",
      "import App from '../../App.svelte';",
      "const w = new Worker(new URL('./player/clock.ts', import.meta.url));",
    ].join('\n'),
  );
  assert.equal(rewriteImports("import { a } from './clock';", 'src/lib/player/port.svelte.ts', MOVES.files, HAS).text, "import { a } from './clock';");
});

test("an import of a file named as the owner's folder goes up to the file, never into the folder", () => {
  const files = ['src/lib/globalSearch.svelte.ts', 'src/lib/search.ts'];
  const moves = movesFor(new Map([['src/lib/globalSearch.svelte.ts', 'search']]), 'search', files).files;
  assert.deepEqual(rewriteImports("import { find } from './search';", 'src/lib/globalSearch.svelte.ts', moves, (p) => files.includes(p)), {
    text: "import { find } from '../search';",
    notes: ["src/lib/globalSearch.svelte.ts: '../search' names src/lib/search.ts beside the folder src/lib/search/; check it reaches the file"],
  });
});

test('a glob in a moved file, or matching a moved file, is left for a hand check', () => {
  const glob = "const parts = import.meta.glob('./player/*.ts');";
  assert.deepEqual(rewriteImports(glob, 'src/lib/api.ts', MOVES.files, HAS).notes, [
    "src/lib/api.ts: import.meta.glob('./player/*.ts') reaches moved files; check it by hand",
  ]);
  assert.deepEqual(rewriteImports("import.meta.glob('./settings/*.svelte')", 'src/lib/api.ts', MOVES.files, HAS).notes, []);
  const ui = movesFor(MAP, 'ui', FILES).files;
  assert.deepEqual(rewriteImports("import.meta.glob('./settings/*Part.svelte')", 'src/lib/api.ts', ui, HAS).notes, [], 'a folder in common is not a match');
  assert.equal(rewriteImports("import.meta.glob(['./settings/*.svelte'])", 'src/lib/api.ts', ui, HAS).notes.length, 1);
});

test('a path written out (a test reading a file, a list naming it) is rewritten, a longer name left alone', () => {
  const text = [
    "import { play } from '../src/lib/localPlayer.svelte';",
    "readFileSync('web/src/lib/localPlayer.svelte.ts', 'utf8');",
    "web/src/lib/player/clock.ts\tcomplexity\t12",
    "readdirSync('src/lib/player')",
    "'src/lib/localPlayerless.ts'",
    "'src/lib/api.ts'",
  ].join('\n');
  assert.deepEqual(rewritePaths(text, MOVES, 'web/tests/x.test.ts'), {
    text: [
      "import { play } from '../src/lib/playing/localPlayer.svelte';",
      "readFileSync('web/src/lib/playing/localPlayer.svelte.ts', 'utf8');",
      "web/src/lib/playing/player/clock.ts\tcomplexity\t12",
      "readdirSync('src/lib/playing/player')",
      "'src/lib/localPlayerless.ts'",
      "'src/lib/api.ts'",
    ].join('\n'),
    notes: [],
  });
});

test('a path built at run time is left for a hand check', () => {
  assert.deepEqual(rewritePaths('const t = readFileSync(`../src/lib/${f}`);', MOVES, 'web/tests/y.test.ts').notes, [
    'web/tests/y.test.ts: `src/lib/${` builds a path at run time; check it by hand',
  ]);
});

const HELPER = "const src = (f: string) => readFileSync(new URL(`../src/lib/${f}`, import.meta.url), 'utf8');";

test("a test reading the lib's files through its own helper has the names it passes rewritten", () => {
  const text = [HELPER, "const a = src('localPlayer.svelte.ts');", 'const b = src("player/clock.ts");', "const c = src('api.ts');"].join('\n');
  assert.deepEqual(rewritePaths(text, MOVES, 'web/tests/z.test.ts'), {
    text: [HELPER, "const a = src('playing/localPlayer.svelte.ts');", 'const b = src("playing/player/clock.ts");', "const c = src('api.ts');"].join('\n'),
    notes: [],
  });
});

test('a helper given a name made at run time is left for a hand check, when the file names a moving file', () => {
  const text = [HELPER, "const FILES = [`${'localPlayer'}.svelte.ts`];", 'for (const f of FILES) src(f);'].join('\n');
  assert.deepEqual(rewritePaths(text, MOVES, 'web/tests/z.test.ts').notes, [
    'web/tests/z.test.ts: src(f) names a lib file at run time; check it by hand',
  ]);
  const none = [HELPER, "for (const f of ['api.ts', 'Cover.svelte']) src(f);"].join('\n');
  assert.deepEqual(rewritePaths(none, MOVES, 'web/tests/z.test.ts').notes, [], 'no moving file named: nothing to check');
});

test("a lib file's name written as a literal beside the helper (a list it loops over) is rewritten", () => {
  const text = [HELPER, "for (const [file] of [['localPlayer.svelte.ts', 'p'], ['api.ts', 'a']]) src(file);"].join('\n');
  assert.equal(
    rewritePaths(text, MOVES, 'web/tests/z.test.ts').text,
    [HELPER, "for (const [file] of [['playing/localPlayer.svelte.ts', 'p'], ['api.ts', 'a']]) src(file);"].join('\n'),
  );
});

test('a lib path written without src/ is rewritten too; one inside a longer path left alone', () => {
  const text = [
    "card: 'lib/localPlayer.svelte.ts',",
    "clock: 'lib/player/clock',",
    "'src/lib/player/clock.ts'",
    "'elkjs/lib/localPlayer.svelte.ts'",
    "'lib/api.ts'",
  ].join('\n');
  assert.equal(
    rewritePaths(text, MOVES, 'web/tests/guard.test.ts').text,
    [
      "card: 'lib/playing/localPlayer.svelte.ts',",
      "clock: 'lib/playing/player/clock',",
      "'src/lib/playing/player/clock.ts'",
      "'elkjs/lib/localPlayer.svelte.ts'",
      "'lib/api.ts'",
    ].join('\n'),
  );
});

test('an import written escaped in a test (a regex of the source) naming an affected file is left for a hand check', () => {
  const text = [
    "assert.match(card, /import SnippetStrip from '\\.\\/SnippetStrip\\.svelte'/);",
    "assert.match(card, /from '\\.\\.\\/albums\\.svelte'/);",
    "assert.match(card, /from '\\.\\/Other\\.svelte'/);",
  ].join('\n');
  assert.deepEqual(escapedNotes(text, new Set(['SnippetStrip', 'albums']), 'web/tests/card.test.ts'), [
    'web/tests/card.test.ts: an escaped import of ./SnippetStrip.svelte, a moving file or one it imports; check it by hand',
    'web/tests/card.test.ts: an escaped import of ../albums.svelte, a moving file or one it imports; check it by hand',
  ]);
});

test("an escaped import of a file the moving files only import is a hand check only where the text reads one of its importers", () => {
  const importers = new Map([['recordPage', new Set(['RecordCard'])]]);
  const reads = (f) => [`const card = readFileSync('src/lib/${f}', 'utf8');`, "assert.match(card, /from '\\.\\.\\/recordPage'/);"].join('\n');
  assert.deepEqual(escapedNotes(reads('RecordCard.svelte'), new Set(['RecordCard']), 'web/tests/a.test.ts', importers), [
    'web/tests/a.test.ts: an escaped import of ../recordPage, a moving file or one it imports; check it by hand',
  ]);
  assert.deepEqual(escapedNotes(reads('Unmoved.svelte'), new Set(['RecordCard']), 'web/tests/b.test.ts', importers), []);
});

test("a string naming a moved file by its path from the lib (`/lib/…`), as a hook keyed on a URL, is rewritten", () => {
  const text = [
    "if (!url.endsWith('/lib/localPlayer.svelte.ts')) return next(url);",
    "const hit = url.includes(\"/lib/player/clock.ts\") || url === '/src/lib/player/port.svelte.ts';",
    "const other = url.endsWith('/lib/api.ts') || url.endsWith('/glib/localPlayer.svelte.ts');",
  ].join('\n');
  assert.equal(
    rewritePaths(text, MOVES, 'web/tests/harness/pageGlobals.ts').text,
    [
      "if (!url.endsWith('/lib/playing/localPlayer.svelte.ts')) return next(url);",
      "const hit = url.includes(\"/lib/playing/player/clock.ts\") || url === '/src/lib/playing/player/port.svelte.ts';",
      "const other = url.endsWith('/lib/api.ts') || url.endsWith('/glib/localPlayer.svelte.ts');",
    ].join('\n'),
  );
});

test("a test with a base at the lib (a URL or a path) has the lib-relative names it writes rewritten, keys too", () => {
  const url = [
    "const LIB = new URL('../src/lib/', import.meta.url);",
    "const read = (f: string) => readFileSync(new URL(f, LIB), 'utf8');",
    "const FILES = { 'localPlayer.svelte.ts': ['play'], 'api.ts': ['get'] };",
    "read('player/clock.ts');",
  ].join('\n');
  assert.equal(
    rewritePaths(url, MOVES, 'web/tests/menu.test.ts').text,
    [
      "const LIB = new URL('../src/lib/', import.meta.url);",
      "const read = (f: string) => readFileSync(new URL(f, LIB), 'utf8');",
      "const FILES = { 'playing/localPlayer.svelte.ts': ['play'], 'api.ts': ['get'] };",
      "read('playing/player/clock.ts');",
    ].join('\n'),
  );
  const path = "const LIB = fileURLToPath(new URL('../../src/lib', import.meta.url));\nreadFileSync(join(LIB, 'localPlayer.svelte.ts'));";
  assert.equal(
    rewritePaths(path, MOVES, 'web/tests/isolated/b.test.ts').text,
    "const LIB = fileURLToPath(new URL('../../src/lib', import.meta.url));\nreadFileSync(join(LIB, 'playing/localPlayer.svelte.ts'));",
  );
  const none = "const name = 'localPlayer.svelte.ts';";
  assert.equal(rewritePaths(none, MOVES, 'web/tests/c.test.ts').text, none, 'no base, no helper: a bare name is left');
});

test('a helper putting lib/ before a name, over a base at src/, is a helper over the lib', () => {
  const text = [
    "const SRC = new URL('../src/', import.meta.url);",
    "const read = (f: string) => readFileSync(new URL(f, SRC), 'utf8');",
    'const lib = (f: string) => read(`lib/${f}`);',
    "const a = lib('localPlayer.svelte.ts');",
    "const b = read('lib/player/clock.ts');",
  ].join('\n');
  assert.equal(
    rewritePaths(text, MOVES, 'web/tests/typed.test.ts').text,
    [
      "const SRC = new URL('../src/', import.meta.url);",
      "const read = (f: string) => readFileSync(new URL(f, SRC), 'utf8');",
      'const lib = (f: string) => read(`lib/${f}`);',
      "const a = lib('playing/localPlayer.svelte.ts');",
      "const b = read('lib/playing/player/clock.ts');",
    ].join('\n'),
  );
});

test('a sorted list of paths stays sorted when a rewrite moves one out of order; an unsorted one keeps its order', () => {
  const text = [
    'assert.deepEqual(callers.sort(), [',
    "  'lib/AlbumMenu.svelte',",
    "  'lib/localPlayer.svelte.ts',",
    "  'lib/mixer.ts',",
    ']);',
    "const odd = ['lib/zeta.ts', 'lib/localPlayer.svelte.ts'];",
  ].join('\n');
  assert.equal(
    rewritePaths(text, MOVES, 'web/tests/record-sheet.test.ts').text,
    [
      'assert.deepEqual(callers.sort(), [',
      "  'lib/AlbumMenu.svelte',",
      "  'lib/mixer.ts',",
      "  'lib/playing/localPlayer.svelte.ts',",
      ']);',
      "const odd = ['lib/zeta.ts', 'lib/playing/localPlayer.svelte.ts'];",
    ].join('\n'),
  );
});

test("a gate list's lines follow the move as lists.mjs moves them: a clone pair the move turns round sorted again, the lines in order", () => {
  const clones = ['# file\tfile\tlines', 'web/src/lib/AlbumMenu.svelte\tweb/src/lib/api.ts\t7', 'web/src/lib/localPlayer.svelte.ts\tweb/src/lib/mixer.ts\t9', ''].join('\n');
  assert.equal(
    rewritePaths(clones, MOVES, 'clones.txt').text,
    ['# file\tfile\tlines', 'web/src/lib/AlbumMenu.svelte\tweb/src/lib/api.ts\t7', 'web/src/lib/mixer.ts\tweb/src/lib/playing/localPlayer.svelte.ts\t9', ''].join('\n'),
  );
  const knip = ['# file\tkind\tname\tcount', 'web/src/lib/localPlayer.svelte.ts\texports\tlocal\t1', 'web/src/lib/mixer.ts\texports\tlevel\t1', ''].join('\n');
  assert.equal(
    rewritePaths(knip, MOVES, 'knip.txt').text,
    ['# file\tkind\tname\tcount', 'web/src/lib/mixer.ts\texports\tlevel\t1', 'web/src/lib/playing/localPlayer.svelte.ts\texports\tlocal\t1', ''].join('\n'),
  );
});

test("a listing of the lib's top folder is left for a hand check: a moved file leaves it", () => {
  const text = "const LIB = new URL('../src/lib/', import.meta.url);\nfor (const f of readdirSync(LIB).filter((f) => f.endsWith('.svelte'))) read(f);";
  assert.deepEqual(rewritePaths(text, MOVES, 'web/tests/menu.test.ts').notes, [
    "web/tests/menu.test.ts: readdirSync(LIB) lists the lib's top folder, which a moved file leaves; check it by hand",
  ]);
  const deep = "const LIB = new URL('../src/lib/', import.meta.url);\nfor (const f of readdirSync(LIB, { recursive: true }) as string[]) read(f);";
  assert.deepEqual(rewritePaths(deep, MOVES, 'web/tests/menu.test.ts').notes, [], 'a recursive listing keeps a moved file');
});

test("the owner's lines leave the owner map, the notes and the others kept", () => {
  const text = '# The owner map\nAlbumMenu.svelte\trecords\nlocalPlayer.svelte.ts\tplaying\nplayer/\tplaying\n';
  assert.equal(mapWithout(text, 'playing'), '# The owner map\nAlbumMenu.svelte\trecords\n');
});
