// The owners' declared doors (scripts/gate/fronts.mjs), by hand vectors: each owner's door.txt lists the files owners above
// it may import, written first from the imports that reach it today. No barrel: an importer names the file it takes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as fronts from './fronts.mjs';

const { doorsOf, doorOf } = fronts;
const L = 'src/lib/';
// lists (tier 2) below crates and records (tier 3).
const TIERS = [['lists'], ['crates', 'records']];

test('the declared doors have their functions', () => {
  for (const f of ['doorsOf', 'doorOf']) assert.equal(typeof fronts[f], 'function', f);
});

test("a door's text: its files, one a line from the owner's folder, # lines notes", () => {
  assert.deepEqual([...doorOf('lists', '# a note\nlistFilter.svelte.ts\n\nsheet/Row.svelte\n')].sort(), [
    `${L}lists/listFilter.svelte.ts`,
    `${L}lists/sheet/Row.svelte`,
  ]);
  assert.deepEqual([...doorOf('lists', '')], []);
});

test('each lower owner gets a door of the files owners above take from it, sorted; nothing else changes', () => {
  const files = new Map([
    [`${L}crates/CrateEditor.svelte`, "<script lang=\"ts\">\n  import ConditionList from '../lists/ConditionList.svelte';\n  import { parse } from '../lists/listFilter.svelte';\n</script>\n"],
    [`${L}records/a.ts`, "import { parse } from '../lists/listFilter.svelte';\nconst lazy = () => import('../lists/kinds');\n"],
    [`${L}lists/ConditionList.svelte`, '<p></p>\n'],
    [`${L}lists/listFilter.svelte.ts`, 'export function parse() {}\n'],
    [`${L}lists/kinds.ts`, 'export const a = 1;\n'],
    [`${L}lists/inner.ts`, 'export const b = 1;\n'],
  ]);
  const doors = doorsOf(files, TIERS);
  assert.deepEqual([...doors.keys()], [`${L}lists/door.txt`]);
  assert.equal(
    doors.get(`${L}lists/door.txt`),
    [
      "# lists' door: the files owners above it may import (APP-5; scripts/gate/fronts.mjs wrote it from the imports of the day).",
      'ConditionList.svelte',
      'kinds.ts',
      'listFilter.svelte.ts',
      '',
    ].join('\n'),
    'a lazy import names a file of the door too; a file no one above takes stays out',
  );
});

test('not in a door: imports within an owner, across or up the tiers, into core or ui', () => {
  const files = new Map([
    [`${L}crates/a.ts`, "import { r } from '../records/r';\nimport { b } from './b';\nimport { c } from '../core/api';\n"],
    [`${L}lists/up.ts`, "import { a } from '../crates/a';\n"],
    [`${L}records/r.ts`, 'export const r = 1;\n'],
    [`${L}crates/b.ts`, 'export const b = 1;\n'],
    [`${L}core/api.ts`, 'export const c = 1;\n'],
  ]);
  assert.equal(doorsOf(files, TIERS).size, 0);
});

test("a door already there keeps its lines and gains today's", () => {
  const files = new Map([
    [`${L}crates/a.ts`, "import { k } from '../lists/kinds';\n"],
    [`${L}lists/kinds.ts`, 'export const k = 1;\n'],
    [`${L}lists/old.ts`, 'export const o = 1;\n'],
    [`${L}lists/door.txt`, '# kept\nold.ts\n'],
  ]);
  assert.equal(doorsOf(files, TIERS).get(`${L}lists/door.txt`).split('\n').slice(1).join('\n'), 'kinds.ts\nold.ts\n');
});

test("a door's line for a file no longer there goes; a door no one imports through today keeps its files that are there", () => {
  const files = new Map([
    [`${L}crates/a.ts`, "import { k } from '../lists/kinds';\n"],
    [`${L}lists/kinds.ts`, 'export const k = 1;\n'],
    [`${L}lists/door.txt`, '# kept\nmoved.ts\nkinds.ts\n'],
    [`${L}listening/kept.ts`, 'export const o = 1;\n'],
    [`${L}listening/door.txt`, '# kept\nkept.ts\nmoved.ts\n'],
  ]);
  const doors = doorsOf(files, [['lists', 'listening'], ['crates']]);
  assert.equal(doors.get(`${L}lists/door.txt`).split('\n').slice(1).join('\n'), 'kinds.ts\n');
  assert.equal(doors.get(`${L}listening/door.txt`).split('\n').slice(1).join('\n'), 'kept.ts\n');
});
