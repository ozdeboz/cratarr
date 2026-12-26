// The rehearsal copy's rules (scrub.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fieldsOf, historyTimes, pathOf, pseudonym, ruleOf, scrubJson, scrubValue } from './scrub.mjs';

const NL = String.fromCharCode(10);
const FIELDS = fieldsOf(
  [
    '# a comment',
    'column *.user account',
    'column *.rel path',
    'column plays.at time',
    'column *.at keep',
    'column userdata:playlist.name playlist',
    'column *.name keep',
    'table sessions:sessions drop',
    'table diagnostics:* runtime',
    'file settings.json json',
    'file *.bak* drop',
    'folder users accounts',
    'folder cover-cache keep',
    'json settings.json sources[].values.api_key clear',
    'json settings.json sources[].libraries[].path path',
    'json settings.json version keep',
    'json queues.json *.owner account',
    'json queues.json *.tracks[] keep',
    'map queues.json . player',
    'jsonkey path path',
    'jsonkey user account',
  ].join(NL),
);

test('a column takes its store and table first, then its table, then any table', () => {
  assert.equal(ruleOf(FIELDS, 'userdata', 'playlist', 'name'), 'playlist');
  assert.equal(ruleOf(FIELDS, 'catalogue', 'artists', 'name'), 'keep');
  assert.equal(ruleOf(FIELDS, 'userdata', 'plays', 'at'), 'time');
  assert.equal(ruleOf(FIELDS, 'catalogue', 'facts', 'at'), 'keep');
  assert.equal(ruleOf(FIELDS, 'userdata', 'plays', 'heard_secs'), undefined, 'a column with no rule has none');
});

test('the list names tables, files and folders by their rule', () => {
  assert.equal(FIELDS.tables.get('sessions:sessions'), 'drop');
  assert.equal(FIELDS.tables.get('diagnostics:*'), 'runtime');
  assert.deepEqual(FIELDS.files, [
    { glob: 'settings.json', rule: 'json' },
    { glob: '*.bak*', rule: 'drop' },
  ]);
  assert.deepEqual(FIELDS.folders, [
    { glob: 'users', rule: 'accounts' },
    { glob: 'cover-cache', rule: 'keep' },
  ]);
});

const SECRET = 'a key for the tests';

test('a name becomes its kind and ten hex, the same name the same', () => {
  const one = pseudonym(SECRET, 'account', 'someone');
  assert.match(one, /^account-[0-9a-f]{10}$/);
  assert.equal(pseudonym(SECRET, 'account', 'someone'), one);
  assert.notEqual(pseudonym(SECRET, 'account', 'someone else'), one);
  assert.notEqual(pseudonym(SECRET, 'player', 'someone'), one.replace('account', 'player'), 'the kind is in the key');
  assert.notEqual(pseudonym('another copy', 'account', 'someone'), one, 'each copy its own key');
  assert.equal(pseudonym(SECRET, 'account', null), null);
  assert.equal(pseudonym(SECRET, 'account', ''), '');
});

test('a path keeps its shape and extension, each part the same everywhere', () => {
  const whole = pathOf(SECRET, '/music/Some Artist/Some Album/01 A Song.flac');
  const parts = whole.split('/');
  assert.equal(parts.length, 5);
  assert.equal(parts[0], '', 'still absolute');
  assert.match(parts[4], /^p-[0-9a-f]{10}\.flac$/);
  assert.equal(pathOf(SECRET, 'Some Artist/Some Album'), parts.slice(2, 4).join('/'), 'a folder part is the same in a relative path');
  assert.equal(pathOf(SECRET, 7), 7, 'not a path, kept');
});

test("history's times keep their order and nothing else, in each value's own form", () => {
  const times = historyTimes([1700000500, 1700000000, 1700000000, '2023-11-14T22:20:00Z', null, 1700000250000]);
  const after = [1700000000, 1700000250000, 1700000500].map((v) => times.get(v));
  assert.ok(after[0] < after[1] / 1000 && after[1] / 1000 < after[2], 'seconds and milliseconds in one order');
  assert.ok(after[0] < 1600000000, 'no real time left');
  assert.equal(Number.isInteger(after[2]), true);
  assert.match(times.get('2023-11-14T22:20:00Z'), /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
  assert.equal(times.has(null), false);
});

test('a value by its rule', () => {
  assert.equal(scrubValue(SECRET, FIELDS, 'keep', 'x', new Map()), 'x');
  assert.equal(scrubValue(SECRET, FIELDS, 'clear', 'a secret', new Map()), '');
  assert.equal(scrubValue(SECRET, FIELDS, 'clear', null, new Map()), null);
  assert.equal(scrubValue(SECRET, FIELDS, 'clear', 5, new Map()), 5, 'a number is no secret text');
  assert.equal(scrubValue(SECRET, FIELDS, 'time', 10, new Map([[10, 3]])), 3);
  assert.equal(scrubValue(SECRET, FIELDS, 'path', 'a/b.mp3', new Map()), pathOf(SECRET, 'a/b.mp3'));
  assert.equal(scrubValue(SECRET, FIELDS, 'account', 'someone', new Map()), pseudonym(SECRET, 'account', 'someone'));
  const json = JSON.parse(scrubValue(SECRET, FIELDS, 'json', JSON.stringify({ user: 'someone', path: 'a/b', at: 1, x: '/abs/c' }), new Map()));
  assert.deepEqual(json, { user: pseudonym(SECRET, 'account', 'someone'), path: pathOf(SECRET, 'a/b'), at: 1, x: pathOf(SECRET, '/abs/c') });
  assert.equal(scrubValue(SECRET, FIELDS, 'json', 'not json', new Map()), 'not json');
  assert.throws(() => scrubValue(SECRET, FIELDS, 'nonsense', 'x', new Map()), /nonsense/);
});

test("a JSON file's values by their paths, a map's keys by its rule, a path with no rule found", () => {
  const settings = { version: 3, sources: [{ values: { api_key: 'k' }, libraries: [{ path: '/m/x' }] }], naming: 'n' };
  const s = scrubJson(SECRET, FIELDS, 'settings.json', settings);
  assert.deepEqual(s.value, { version: 3, sources: [{ values: { api_key: '' }, libraries: [{ path: pathOf(SECRET, '/m/x') }] }], naming: 'n' });
  assert.deepEqual(s.unknown, ['naming']);
  const queues = { Kitchen: { owner: 'someone', tracks: [{ name: 'A Song' }] } };
  const q = scrubJson(SECRET, FIELDS, 'queues.json', queues);
  assert.deepEqual(q.value, { [pseudonym(SECRET, 'player', 'Kitchen')]: { owner: pseudonym(SECRET, 'account', 'someone'), tracks: [{ name: 'A Song' }] } });
  assert.deepEqual(q.unknown, []);
});
