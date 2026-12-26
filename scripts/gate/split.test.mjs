// The hubs' split by owner (scripts/gate/split.mjs), by hand vectors: where each of a hub's exports goes (its lowest user's
// owner, core where core, ui, the shell or nothing uses it), and the move itself, by TypeScript's own Move to file, a
// Svelte file's script taken along as the language service sees it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as split from './split.mjs';

const { destOf, moveExports, usersOf } = split;
// lists (tier 0) below crates (1) below records (2).
const TIERS = [['lists'], ['crates'], ['records']];

test('the split has its functions', () => {
  for (const f of ['destOf', 'moveExports', 'usersOf', 'typescriptOf']) assert.equal(typeof split[f], 'function', f);
});

test("an export goes to its lowest user's owner; core where core or ui uses it, or only the shell, or nothing", () => {
  assert.equal(destOf(new Set(['records', 'crates']), TIERS), 'crates');
  assert.equal(destOf(new Set(['records']), TIERS), 'records');
  assert.equal(destOf(new Set(['records', 'ui']), TIERS), 'core');
  assert.equal(destOf(new Set(['core', 'lists']), TIERS), 'core');
  assert.equal(destOf(new Set(['top']), TIERS), 'core');
  assert.equal(destOf(new Set(), TIERS), 'core');
  assert.equal(destOf(new Set(['top', 'records']), TIERS), 'records', 'the shell may import an owner');
});

const HUB = 'src/lib/core/api.ts';
const FILES = {
  [HUB]: [
    "const base = '/api';",
    'export function request<T>(p: string): Promise<T> {',
    '  return fetch(base + p).then((r) => r.json());',
    '}',
    'const q = (s: string) => `?q=${s}`;',
    '/** A crate. */',
    'export const getCrate = (id: string) => request<number>(`/crates/${id}` + q(id));',
    'export const getRecord = (id: string) => request<string>(`/records/${id}`);',
    '',
  ].join('\n'),
  'src/lib/crates/view.ts': "import { getCrate, getRecord } from '../core/api';\nexport const v = () => [getCrate('a'), getRecord('b')];\n",
  'src/lib/records/Page.svelte':
    '<script lang="ts">\n  import { getRecord } from \'../core/api\';\n  const r = getRecord(\'x\');\n</script>\n\n<p>{r}</p>\n',
};

test("a hub's exports move to their owners' calls.ts: importers, Svelte ones too, follow; the hub keeps what it shares", () => {
  const out = moveExports(FILES, HUB, new Map([['getCrate', 'crates'], ['getRecord', 'crates']]));
  assert.ok(!/getCrate|getRecord/.test(out.get(HUB)), out.get(HUB));
  assert.match(out.get(HUB), /export function request/);
  assert.match(out.get(HUB), /export const q =/, "a private helper the moved code uses is shared, not copied");
  const calls = out.get('src/lib/crates/calls.ts');
  assert.match(calls, /\/\*\* A crate\. \*\/\s*export const getCrate/, 'its doc comment goes with it');
  assert.match(calls, /export const getRecord/);
  assert.match(calls, /import \{ request, q \} from ["']\.\.\/core\/api["']/);
  assert.match(out.get('src/lib/crates/view.ts'), /import \{ getCrate, getRecord \} from ["']\.\/calls["']/);
  assert.doesNotMatch(out.get('src/lib/crates/view.ts'), /core\/api/);
  const page = out.get('src/lib/records/Page.svelte');
  assert.match(page, /^<script lang="ts">\n/);
  assert.match(page, /import \{ getRecord \} from ["']\.\.\/crates\/calls["']/);
  assert.match(page, /<\/script>\n\n<p>\{r\}<\/p>\n$/, "the Svelte file's markup stays as it was");
});

test('an export left where it is changes nothing', () => {
  assert.equal(moveExports(FILES, HUB, new Map()).size, 0);
});

test("an export's users: the owners whose files use it, and core where the hub's own code does (shared, it stays)", () => {
  const users = usersOf(FILES, HUB, TIERS.flat());
  assert.deepEqual([...users.get('getRecord')].sort(), ['crates', 'records']);
  assert.deepEqual([...users.get('getCrate')], ['crates']);
  assert.deepEqual([...users.get('request')], ['core'], 'the calls use it: the hub keeps it');
});

const KINDS = {
  'src/lib/generated/Work.ts': 'export type Work = { id: string };\n',
  [HUB]: [
    "import type { Work } from '../generated/Work';",
    'export type { Work };',
    'export function request<T>(p: string): Promise<T> {',
    '  return fetch(p).then((r) => r.json());',
    '}',
    'export type Entity = { id: string };',
    'let seen = 0;',
    'export const getWork = (id: string) => request<Work>(`/works/${id}`);',
    'export const count = () => (seen += 1);',
    '',
  ].join('\n'),
  'src/lib/crates/view.ts': "import { getWork, count, type Entity } from '../core/api';\nexport const v = (e: Entity) => [getWork(e.id), count()];\n",
};

test("a type the hub re-exports keeps its import; a type is imported as a type; what writes the hub's variables stays", () => {
  const ts = split.typescriptOf();
  const options = { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext, moduleResolution: ts.ModuleResolutionKind.Bundler, strict: true, noLib: true, verbatimModuleSyntax: true };
  const users = usersOf(KINDS, HUB, TIERS.flat(), options);
  assert.equal(destOf(users.get('count'), TIERS), 'core', 'it writes the hub\'s own variable');
  const out = moveExports(KINDS, HUB, new Map([['getWork', 'crates'], ['Entity', 'crates']]), options);
  assert.match(out.get(HUB), /import type \{ Work \} from '\.\.\/generated\/Work';\nexport type \{ Work \};/);
  const calls = out.get('src/lib/crates/calls.ts');
  assert.match(calls, /import type \{ Work \} from '\.\.\/generated\/Work'|import \{ type Work \} from/);
  assert.match(calls, /export type Entity/);
  assert.match(out.get('src/lib/crates/view.ts'), /import \{ count \} from '\.\.\/core\/api'/);
  assert.match(out.get('src/lib/crates/view.ts'), /import \{ getWork, type Entity \} from '\.\/calls'|import \{ type Entity, getWork \} from '\.\/calls'/);
});

test("a moved statement keeps its own text: the printer's style never; an inline import from core's folder reaches core", () => {
  const files = {
    'src/lib/core/rules.ts': 'export type View = { id: string };\n',
    [HUB]: [
      'export function request<T>(p: string, b?: unknown): Promise<T> {',
      '  return fetch(p, { body: JSON.stringify(b) }).then((r) => r.json());',
      '}',
      "export const approve = (items: { id: string; folder?: number }[]) => request<import('./rules').View>('/api/approve', { items });",
      '',
    ].join('\n'),
    'src/lib/crates/view.ts': "import { approve } from '../core/api';\nexport const v = () => approve([]);\n",
  };
  const out = moveExports(files, HUB, new Map([['approve', 'crates']]));
  assert.match(
    out.get('src/lib/crates/calls.ts'),
    /export const approve = \(items: \{ id: string; folder\?: number \}\[\]\) => request<import\('\.\.\/core\/rules'\)\.View>\('\/api\/approve', \{ items \}\);/,
  );
});

test("only the imports the moves add are merged: a file's own separate imports of one module stay as they were", () => {
  const files = {
    [HUB]: "export function request<T>(p: string): Promise<T> {\n  return fetch(p).then((r) => r.json());\n}\nexport const getCrate = (id: string) => request<number>(`/crates/${id}`);\n",
    'src/lib/core/cache.ts': 'export const a = 1;\nexport const b = 2;\n',
    'src/lib/records/view.ts': [
      "import { a } from '../core/cache';",
      '// The other one.',
      "import { b } from '../core/cache';",
      "import { getCrate } from '../core/api';",
      'export const v = () => [a, b, getCrate(1 + "")];',
      '',
    ].join('\n'),
  };
  const out = moveExports(files, HUB, new Map([['getCrate', 'crates']]));
  assert.match(out.get('src/lib/records/view.ts'), /^import \{ a \} from '\.\.\/core\/cache';\n\/\/ The other one\.\nimport \{ b \} from '\.\.\/core\/cache';\n/);
});
