// The stand-in's contract (e2e/contract.mjs), by hand vectors: shapes compared, not data; the stand-in's drift a finding,
// the server's keys it leaves out listed apart.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const mod = await import('../e2e/contract.mjs');

test('a value is known by its kind', () => {
  assert.equal(mod.kindOf(null), 'null');
  assert.equal(mod.kindOf([1]), 'array');
  assert.equal(mod.kindOf({ a: 1 }), 'object');
  assert.equal(mod.kindOf('x'), 'string');
  assert.equal(mod.kindOf(2), 'number');
  assert.equal(mod.kindOf(false), 'boolean');
});

test('the same shape with other data is no drift', () => {
  assert.deepEqual(mod.drift({ a: 1, b: 'x', c: [true] }, { a: 2, b: 'y', c: [false] }), { findings: [], alone: [] });
});

test("a key the server's answer has not is the stand-in's drift", () => {
  assert.deepEqual(mod.drift({ a: 1 }, { a: 1, z: true }), { findings: ["z: the stand-in's alone"], alone: [] });
});

test('a value of another type is drift', () => {
  assert.deepEqual(mod.drift({ a: 1 }, { a: '1' }), { findings: ["a: the server's number, the stand-in's string"], alone: [] });
});

test("the server's keys the stand-in leaves out are listed apart", () => {
  assert.deepEqual(mod.drift({ a: 1, b: 2 }, { a: 1 }), { findings: [], alone: ['b'] });
});

test("a list's items compared by their first, a path naming each step", () => {
  assert.deepEqual(mod.drift({ albums: [{ id: 1, title: 't' }] }, { albums: [{ id: 'x' }] }), {
    findings: ["albums[].id: the server's number, the stand-in's string"],
    alone: ['albums[].title'],
  });
  assert.deepEqual(mod.drift([{ a: 1 }], [{ a: 1, b: 1 }]), { findings: ["[].b: the stand-in's alone"], alone: [] });
});

test('a null fits any type, and an empty list says nothing of its items', () => {
  assert.deepEqual(mod.drift({ music: '/m' }, { music: null }), { findings: [], alone: [] });
  assert.deepEqual(mod.drift({ music: null }, { music: '/m' }), { findings: [], alone: [] });
  assert.deepEqual(mod.drift({ xs: [{ a: 1 }] }, { xs: [] }), { findings: [], alone: [] });
});

test('the calls are JSON routes the stand-in answers', () => {
  assert.ok(mod.CALLS.length > 0 && mod.CALLS.every((c: string) => c.startsWith('/api/') && !c.startsWith('/api/standin/')));
});

// Each call the contract asks is a GET the server has (its route table, the LK.0 list the scan holds to the router): a call
// the server dropped is a 405 that tests nothing (the weekly set's first contract run, 2026-12-12: /api/playlists).
test('each call the contract asks is a GET route of the server', async () => {
  const { readFileSync } = await import('node:fs');
  const gets = new Set(
    readFileSync(new URL('../../server/tests/get_lookups.txt', import.meta.url), 'utf8')
      .split('\n')
      .filter((l) => l.startsWith('GET '))
      .map((l) => l.split('|')[0].trim().slice(4)),
  );
  assert.deepEqual(mod.CALLS.filter((c: string) => !gets.has(c)), []);
});
