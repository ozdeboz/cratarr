// The page's meaning check (scripts/gate/meaning.mjs; the owner, 2026-12-16, by question: "Yes, in 0.20's gate lines" and
// "List them, shrink by ruling"), by hand vectors: a placement's record and its findings, the owner map's whys the mover
// holds a move to, the record following a move by the mover or by hand, the split placing nothing by its lowest user alone,
// and the repository's own list. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  areaOf,
  astray,
  exportsOf,
  findings,
  recordAfter,
  recordOf,
  refusals,
  routeOwner,
  routeOwnersOf,
  statementsOf,
  tableFaults,
  whysOf,
} from './meaning.mjs';
import { rewritePaths } from './moves.mjs';
import { namedIn, pathHelpers, registered } from './routes.mjs';
import { placedBy, whysFile } from './split.mjs';

const FILES = new Set(['web/src/lib/core/rules.ts', 'web/src/lib/ui/dot.ts', 'web/src/lib/core/api.ts', 'web/src/lib/settings/calls.ts']);
const EXPORTS = { 'web/src/lib/core/api.ts': ['getTasks', 'getState'], 'web/src/lib/settings/calls.ts': ['getTheme'] };
const exportsIn = (path) => new Set(EXPORTS[path] ?? []);
const lists = fileURLToPath(new URL('./lists.mjs', import.meta.url));

test("a placement's line: its unit and its why; one with no why is wrong", () => {
  const { placed, wrong } = recordOf(['# unit\twhy', "web/src/lib/core/rules.ts\tthe preferences' own", 'web/src/lib/ui/dot.ts', 'web/src/lib/core/api.ts#getTasks\t ', ''].join('\n'));
  assert.deepEqual(placed, [{ unit: 'web/src/lib/core/rules.ts', why: "the preferences' own" }]);
  assert.deepEqual(wrong, ['no why: web/src/lib/ui/dot.ts', 'no why: web/src/lib/core/api.ts#getTasks']);
});

test('the names a module exports: declared ones, async functions, types, and an export list', () => {
  const text = ['export async function getA() {}', 'export const b = 1;', 'export type C = string;', 'export interface D {}', "export { e, f as g } from './x';", 'const h = 2;', 'export { h };'].join('\n');
  assert.deepEqual([...exportsOf(text)].sort(), ['C', 'D', 'b', 'e', 'g', 'getA', 'h']);
});

test('a placement by its readers is a finding while it stands; one by its meaning, or by a ruling, is none', () => {
  const placed = [
    { unit: 'web/src/lib/core/rules.ts', why: 'readers: its lowest user (abc123)' },
    { unit: 'web/src/lib/ui/dot.ts', why: 'ruled 2026-12-17: "a dot is ui\'s"' },
    { unit: 'web/src/lib/core/api.ts#getTasks', why: 'readers: a call goes to its lowest user (def456)' },
    { unit: 'web/src/lib/settings/calls.ts#getTheme', why: "the theme is settings'" },
  ];
  const { counts, wrong } = findings(placed, FILES, exportsIn);
  assert.deepEqual(wrong, []);
  assert.deepEqual([...counts.keys()].sort(), ['web/src/lib/core/api.ts#getTasks', 'web/src/lib/core/rules.ts']);
  assert.deepEqual([...counts.values()], [1, 1]);
});

test('a line naming nothing, or a unit given twice, is wrong whatever the list says', () => {
  const placed = [
    { unit: 'web/src/lib/core/gone.ts', why: 'x' },
    { unit: 'web/src/lib/settings/calls.ts#getGone', why: 'x' },
    { unit: 'web/src/lib/ui/dot.ts', why: 'x' },
    { unit: 'web/src/lib/ui/dot.ts', why: 'y' },
  ];
  assert.deepEqual(findings(placed, FILES, exportsIn).wrong, [
    'given twice: web/src/lib/ui/dot.ts',
    'names nothing: web/src/lib/core/gone.ts',
    'names nothing: web/src/lib/settings/calls.ts#getGone',
  ]);
});

test('a move says why: the mover refuses a file the owner map gives no why, or one placed by its readers', () => {
  const whys = whysOf(['# map', 'settings/OrderList.svelte\tui\ta generic list of switches', 'playing/reset.svelte.ts\tcore', 'player/\tplaying\treaders: the player reads them', ''].join('\n'));
  const moved = new Map([
    ['src/lib/settings/OrderList.svelte', 'src/lib/ui/OrderList.svelte'],
    ['src/lib/playing/reset.svelte.ts', 'src/lib/core/reset.svelte.ts'],
    ['src/lib/player/clock.ts', 'src/lib/playing/player/clock.ts'],
  ]);
  assert.deepEqual(refusals(moved, whys), [
    "no why: src/lib/playing/reset.svelte.ts (the owner map's third field says what the file means to its owner)",
    "placed by its readers: src/lib/player/clock.ts (a finding, which waits for the owner's ruling)",
  ]);
});

test("the record follows a move: a moved file's lines, its exports' too, take the move's why; a moved file with none gets one", () => {
  const before = [
    '# unit\twhy',
    'web/src/lib/playing/reset.svelte.ts\treaders: its lowest user (61a7d8677)',
    'web/src/lib/playing/reset.svelte.ts#pref\treaders: its own (abc123)',
    'web/src/lib/ui/dot.ts\tx',
    '',
  ].join('\n');
  const moved = new Map([
    ['src/lib/playing/reset.svelte.ts', 'src/lib/core/reset.svelte.ts'],
    ['src/lib/playing/resetKeys.ts', 'src/lib/core/resetKeys.ts'],
  ]);
  const whys = new Map([
    ['src/lib/playing/reset.svelte.ts', 'ruled 2026-12-16: "Core + ui", the preferences\' own reset'],
    ['src/lib/playing/resetKeys.ts', "the reset's own keys"],
  ]);
  assert.equal(
    recordAfter(before, moved, whys),
    [
      '# unit\twhy',
      'web/src/lib/core/reset.svelte.ts\truled 2026-12-16: "Core + ui", the preferences\' own reset',
      'web/src/lib/core/reset.svelte.ts#pref\truled 2026-12-16: "Core + ui", the preferences\' own reset',
      'web/src/lib/ui/dot.ts\tx',
      "web/src/lib/core/resetKeys.ts\tthe reset's own keys",
      '',
    ].join('\n'),
  );
});

test("the mover takes the list along too: a moved file's units, its exports' with it, sorted again", () => {
  const moves = { files: new Map([['src/lib/lists/quickCrate.ts', 'src/lib/crates/quickCrate.ts']]), folders: new Map() };
  const list = ['# unit\tcount', 'web/src/lib/core/shuffle.ts\t1', 'web/src/lib/lists/quickCrate.ts\t1', 'web/src/lib/lists/quickCrate.ts#make\t1', ''].join('\n');
  assert.equal(
    rewritePaths(list, moves, 'page-meaning.txt').text,
    ['# unit\tcount', 'web/src/lib/core/shuffle.ts\t1', 'web/src/lib/crates/quickCrate.ts\t1', 'web/src/lib/crates/quickCrate.ts#make\t1', ''].join('\n'),
  );
});

test('a hand move takes the placements along: the record and the list, an export following its file, each why kept', () => {
  const dir = mkdtempSync(join(tmpdir(), 'meaning-'));
  try {
    const record = join(dir, 'page-placements.txt');
    const list = join(dir, 'page-meaning.txt');
    writeFileSync(record, ['# unit\twhy', 'web/src/lib/lists/quickCrate.ts\treaders: a', 'web/src/lib/lists/quickCrate.ts#make\treaders: b', 'web/src/lib/lists/quickCrates.ts\tc', ''].join('\n'));
    writeFileSync(list, ['# unit\tcount', 'web/src/lib/lists/quickCrate.ts\t1', 'web/src/lib/lists/quickCrate.ts#make\t1', ''].join('\n'));
    for (const file of [record, list]) {
      const run = spawnSync(process.execPath, [lists, 'move', 'placements', file, 'web/src/lib/lists/quickCrate.ts', 'web/src/lib/crates/quickCrate.ts'], { encoding: 'utf8' });
      assert.equal(run.status, 0, run.stderr);
    }
    assert.equal(readFileSync(record, 'utf8'), ['# unit\twhy', 'web/src/lib/crates/quickCrate.ts\treaders: a', 'web/src/lib/crates/quickCrate.ts#make\treaders: b', 'web/src/lib/lists/quickCrates.ts\tc', ''].join('\n'));
    assert.equal(readFileSync(list, 'utf8'), ['# unit\tcount', 'web/src/lib/crates/quickCrate.ts\t1', 'web/src/lib/crates/quickCrate.ts#make\t1', ''].join('\n'));

    // The route table's keys follow the server's moves too, each owner and why kept.
    const routeTable = join(dir, 'page-route-owners.txt');
    writeFileSync(routeTable, ['# key\towner\twhy', 'server/crates/served/src/serve/access.rs\tsettings\tsign-in\'s access', '/api/subsonic/import\tlistening\tx', ''].join('\n'));
    const follow = spawnSync(process.execPath, [lists, 'move', 'placements', routeTable, 'server/crates/served/src/serve/access.rs', 'server/crates/accounts/src/access.rs'], { encoding: 'utf8' });
    assert.equal(follow.status, 0, follow.stderr);
    assert.equal(readFileSync(routeTable, 'utf8'), ['# key\towner\twhy', 'server/crates/accounts/src/access.rs\tsettings\tsign-in\'s access', '/api/subsonic/import\tlistening\tx', ''].join('\n'));

    // A move giving two lines one unit refuses, the record left as it was.
    const text = readFileSync(record, 'utf8');
    const run = spawnSync(process.execPath, [lists, 'move', 'placements', record, 'web/src/lib/lists/quickCrates.ts', 'web/src/lib/crates/quickCrate.ts'], { encoding: 'utf8' });
    assert.equal(run.status, 1);
    assert.match(run.stderr, /two lines would be one: web\/src\/lib\/crates\/quickCrate\.ts/);
    assert.equal(readFileSync(record, 'utf8'), text);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('the split places an export only where a why puts it: its lowest user alone places nothing', () => {
  const users = new Map([
    ['getTheme', new Set(['settings'])],
    ['getCards', new Set(['library', 'records'])],
    ['ping', new Set(['core'])],
  ]);
  const whys = whysFile(["getTheme\tsettings\tthe theme is settings'", 'getCards\tlibrary\treaders: its lowest user', 'getGone\tcore\tx', ''].join('\n'));
  const { plan, left, wrong } = placedBy(users, whys);
  assert.deepEqual([...plan], [['getTheme', 'settings']]);
  assert.deepEqual(left, ['ping'], 'no why, no move: it stays in the hub');
  assert.deepEqual(wrong, ['names no export of the hub: getGone', "placed by its readers: getCards (a finding, which waits for the owner's ruling)"]);
  assert.deepEqual(placedBy(users, whysFile('getTheme\tsetings\tthe theme\n'), new Set(['core', 'settings'])).wrong, ['no such owner: getTheme to setings']);
});

test("where the server registers a route: its crates' sources, a test file, a test module and another service's stand-in passed over; one path, one file", () => {
  const sources = new Map([
    ['server/crates/api/src/api/crates.rs', 'Router::new()\n    .route("/api/crates", get(list))\n    .route("/api/favorites/{source}", post(favorites))\n#[cfg(test)]\nmod tests {\n    fn t() { Router::new().route("/api/me", get(x)); }\n}\n'],
    ['server/crates/api/src/serve/accounts.rs', '.route("/api/me", get(me)).route("/api/users/{name}/role", put(role))'],
    ['server/crates/api/src/serve/served_tests_api.rs', '.route("/api/me", get(other))'],
    ['server/crates/fetchers/src/other.rs', '.route("/api/v0/searches", post(take))'],
    ['server/crates/requests/src/app/other.rs', '.route("/api/v0/searches", post(take))'],
  ]);
  const known = new Set(['/api/crates', '/api/favorites/{source}', '/api/me', '/api/users/{name}/role']);
  assert.deepEqual([...registered(sources, known)], [
    ['/api/crates', 'server/crates/api/src/api/crates.rs'],
    ['/api/favorites/{source}', 'server/crates/api/src/api/crates.rs'],
    ['/api/me', 'server/crates/api/src/serve/accounts.rs'],
    ['/api/users/{name}/role', 'server/crates/api/src/serve/accounts.rs'],
  ]);
  const twice = new Map([['server/crates/a/src/x.rs', '.route("/api/me", get(a))'], ['server/crates/b/src/y.rs', '.route("/api/me", get(b))']]);
  assert.throws(() => registered(twice, known), /\/api\/me is registered by server\/crates\/a\/src\/x\.rs and by server\/crates\/b\/src\/y\.rs/);
  assert.equal(areaOf('server/crates/api/src/api/crates.rs'), 'crates', "an area file is named by its owner");
  assert.equal(areaOf('server/crates/api/src/serve/accounts.rs'), 'server/crates/api/src/serve/accounts.rs', 'another by its path, the table its key');
});

test('the routes a call names: each the most specific, a shorter path a longer one named begins with dropped', () => {
  const named = namedIn(['/api/me', '/api/me/devices/{id}', '/api/users', '/api/users/{name}/role', '/api/crates/{id}', '/api/crates/order']);
  assert.deepEqual(named("request(`/api/me/devices/${encodeURIComponent(id)}`, { method: 'DELETE' })"), ['/api/me/devices/{id}']);
  assert.deepEqual(named('putJson(`/api/users/${encodeURIComponent(name)}/role`, { admin })'), ['/api/users/{name}/role']);
  assert.deepEqual(named("request('/api/me')"), ['/api/me']);
  assert.deepEqual(named("request('/api/crates/order')"), ['/api/crates/{id}', '/api/crates/order'], "a path another's pattern takes: both named");
  assert.deepEqual(named('const COVER_MAX = 12;'), []);
  assert.deepEqual([...pathHelpers(['export const albumPath = (source: string, album: string) => `/api/albums/${source}/${album}`;']).keys()], ['albumPath']);
});

test("a module's exported calls, each its statement to the next at the margin; a type, an import and a comment are none", () => {
  const text = [
    "import { request } from '../core/api';",
    '/** The crates. */',
    "export const getCrates = () => request('/api/crates');",
    'export type Crate = { id: string };',
    'export async function saveCrate(c: Crate) {',
    "  return request(`/api/crates/${c.id}`, { method: 'PUT' });",
    '}',
    '// Not a call.',
    "const local = '/api/hidden';",
    'export const ORDER = 3;',
  ].join('\n');
  assert.deepEqual(statementsOf(text), [
    { name: 'getCrates', text: "export const getCrates = () => request('/api/crates');" },
    { name: 'saveCrate', text: "export async function saveCrate(c: Crate) {\n  return request(`/api/crates/${c.id}`, { method: 'PUT' });\n}" },
    { name: 'ORDER', text: 'export const ORDER = 3;' },
  ]);
});

test("a call lives with its route's page owner: one out of it is a finding until a ruling's line; an area needs an owner", () => {
  const where = new Map([
    ['/api/crates', 'server/crates/api/src/api/crates.rs'],
    ['/api/favorites/{source}', 'server/crates/api/src/api/crates.rs'],
    ['/api/track/{source}/{id}', 'server/crates/api/src/api/records.rs'],
    ['/api/me', 'server/crates/api/src/serve/accounts.rs'],
    ['/api/guest/hello', 'server/crates/api/src/serve/guest.rs'],
  ]);
  const areaOfPath = (p) => (where.has(p) ? areaOf(where.get(p)) : null);
  const owners = new Set(['core', 'ui', 'crates', 'records', 'settings', 'playing']);
  const table = routeOwnersOf("# h\nserver/crates/api/src/serve/accounts.rs\tsettings\tan account's own\n").owners;
  const calls = [
    { unit: 'web/src/lib/crates/calls.ts#getCrates', owner: 'crates', routes: ['/api/crates'] },
    { unit: 'web/src/lib/settings/calls.ts#getMe', owner: 'settings', routes: ['/api/me'] },
    { unit: 'web/src/lib/core/api.ts#getMe', owner: 'core', routes: ['/api/me'] },
    { unit: 'web/src/lib/playing/calls.ts#getFavorites', owner: 'playing', routes: ['/api/favorites/{source}', '/api/track/{source}/{id}'] },
    { unit: 'web/src/lib/records/calls.ts#getHearts', owner: 'records', routes: ['/api/favorites/{source}', '/api/track/{source}/{id}'] },
    { unit: 'web/src/lib/playing/calls.ts#hello', owner: 'playing', routes: ['/api/guest/hello'] },
    { unit: 'web/src/lib/playing/calls.ts#gone', owner: 'playing', routes: ['/api/gone'] },
  ];
  const judged = astray(calls, areaOfPath, table, owners);
  assert.deepEqual(judged.astray, ['web/src/lib/core/api.ts#getMe', 'web/src/lib/playing/calls.ts#getFavorites', 'web/src/lib/records/calls.ts#getHearts']);
  assert.deepEqual(judged.faults, [
    'no file registers /api/gone, which web/src/lib/playing/calls.ts#gone reaches',
    'no page owner for the routes of server/crates/api/src/serve/guest.rs (page-route-owners.txt), which web/src/lib/playing/calls.ts#hello reaches',
  ]);
  const placed = [
    { unit: 'web/src/lib/core/api.ts#getMe', why: 'ruled 2026-12-17: "the signed-in user is the client\'s own"' },
    { unit: 'web/src/lib/records/calls.ts#getHearts', why: 'readers: x (abc123)' },
  ];
  const files = new Set(['web/src/lib/core/api.ts', 'web/src/lib/playing/calls.ts', 'web/src/lib/records/calls.ts']);
  const exported = { 'web/src/lib/core/api.ts': ['getMe'], 'web/src/lib/records/calls.ts': ['getHearts'] };
  const { counts } = findings(placed, files, (p) => new Set(exported[p] ?? []), judged.astray);
  assert.deepEqual([...counts.keys()].sort(), ['web/src/lib/playing/calls.ts#getFavorites', 'web/src/lib/records/calls.ts#getHearts']);
  assert.deepEqual(routeOwnersOf('server/crates/api/src/serve/along.rs\tplaying\n').wrong, [
    'page-route-owners.txt: server/crates/api/src/serve/along.rs: an owner and its why',
  ]);
  assert.deepEqual(routeOwnersOf('api/src/serve/along.rs\tplaying\tthe player along\n').wrong, [
    'page-route-owners.txt: api/src/serve/along.rs: a key is a server file (server/…) or a route prefix (/…)',
  ]);
});

test("a route prefix of the table goes before its file's line, the most specific first; every key names what the server registers", () => {
  const where = new Map([
    ['/api/subsonic/accounts', 'server/crates/api/src/serve/routes.rs'],
    ['/api/subsonic/import', 'server/crates/api/src/serve/routes.rs'],
    ['/api/subsonic/import/sources', 'server/crates/api/src/serve/routes.rs'],
    ['/api/subsonic/importer', 'server/crates/api/src/serve/routes.rs'],
  ]);
  const areaOfPath = (p) => (where.has(p) ? areaOf(where.get(p)) : null);
  const owners = new Set(['core', 'ui', 'settings', 'listening', 'playing']);
  const table = routeOwnersOf(
    [
      '# key\towner\twhy',
      'server/crates/api/src/serve/routes.rs\tsettings\tthe Subsonic accounts',
      "/api/subsonic/import\tlistening\tanother server's listening into an account",
      '/api/subsonic/import/sources\tplaying\tthe most specific prefix',
    ].join('\n'),
  ).owners;
  const ownerOf = (path) => routeOwner(path, areaOfPath, table, owners);
  assert.deepEqual(ownerOf('/api/subsonic/accounts'), { owner: 'settings' }, "its file's line");
  assert.deepEqual(ownerOf('/api/subsonic/import'), { owner: 'listening' }, 'the prefix itself');
  assert.deepEqual(ownerOf('/api/subsonic/import/sources'), { owner: 'playing' }, 'the most specific prefix');
  assert.deepEqual(ownerOf('/api/subsonic/importer'), { owner: 'settings' }, 'a prefix takes whole segments only');
  assert.deepEqual(ownerOf('/api/gone'), { fault: 'no file registers /api/gone' });

  const paths = [...where.keys()];
  const files = new Set(where.values());
  assert.deepEqual(tableFaults(table, paths, files, owners), []);
  const stale = routeOwnersOf(
    [
      "server/crates/served/src/serve/access.rs\tsettings\tsign-in's access, after the server moved it",
      '/api/subsonic/export\tlistening\ta prefix no route has',
      'server/crates/api/src/serve/routes.rs\tsetings\ta misspelt owner',
      'server/crates/api/src/api/listening.rs\tsettings\tan area named again',
    ].join('\n'),
  ).owners;
  assert.deepEqual(tableFaults(stale, paths, new Set([...files, 'server/crates/api/src/api/listening.rs']), owners), [
    'page-route-owners.txt: server/crates/served/src/serve/access.rs names nothing the server registers',
    'page-route-owners.txt: /api/subsonic/export names nothing the server registers',
    'page-route-owners.txt: server/crates/api/src/serve/routes.rs: setings is no page owner',
    "page-route-owners.txt: server/crates/api/src/api/listening.rs: an area's file names its owner itself",
  ]);
});

test("the repository's placements: none wrong, every finding on its list, the list only shrinking", () => {
  const repo = fileURLToPath(new URL('../..', import.meta.url));
  const tool = fileURLToPath(new URL('./meaning.mjs', import.meta.url));
  assert.doesNotThrow(() => execFileSync(process.execPath, [tool, 'check', repo], { stdio: 'pipe' }));
});
