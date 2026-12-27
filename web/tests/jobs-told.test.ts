// Who is told of a finished conversion (W13, X5; lib/requests/jobsTold): an administrator of every one, a user only of those their own
// page queued, each with its Undo, which is theirs to use.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const { queuedHere, toldOf } = await import('../src/lib/requests/jobsTold.ts');

const job = (album_id: string, from: string | null = 'incoming', undo = `u-${album_id}`) => ({ source: 'cratarr', album_id, from, undo, title: album_id });

test('an administrator is told of every finished conversion', () => {
  assert.deepEqual(toldOf([job('al-1'), job('al-2')], true, []).map((j) => j.album_id), ['al-1', 'al-2']);
});

test('a user only of the conversions their page queued, each with its own Undo', () => {
  const told = toldOf([job('al-1'), job('al-2'), job('al-3')], false, [{ source: 'cratarr', album_id: 'al-2', from: 'incoming' }]);
  assert.deepEqual(told.map((j) => j.undo), ['u-al-2']);
  assert.deepEqual(toldOf([job('al-1')], false, []), [], 'nothing queued here: nothing told');
});

test('a user is told of every job of theirs that says who queued it, from whichever page they queued it', () => {
  const theirs = { ...job('al-4'), by: 'ann' };
  assert.deepEqual(toldOf([theirs, job('al-5')], false, []).map((j) => j.album_id), ['al-4'], 'theirs, though this page queued none');
});

test('a job is known by its record, and by its copy where both name one', () => {
  assert.ok(queuedHere([{ source: 'cratarr', album_id: 'al-2' }], job('al-2', 'incoming')));
  assert.ok(queuedHere([{ source: 'cratarr', album_id: 'al-2', from: 'incoming' }], job('al-2', null)));
  assert.ok(!queuedHere([{ source: 'cratarr', album_id: 'al-2', from: 'music' }], job('al-2', 'incoming')), 'another copy of it');
  assert.ok(!queuedHere([{ source: 'other', album_id: 'al-2' }], job('al-2')), 'another server');
});

test('a queued record says what it is at: what it waits for where that is its own, else its conversion', async () => {
  const told = (await import('../src/lib/requests/jobsTold.ts')) as { atWork?: (j: { state: string; why: string | null; done: number; total: number }) => string };
  assert.ok(told.atWork, 'one place says it');
  const job = { state: 'waiting', why: null, done: 0, total: 9 };
  assert.equal(told.atWork(job), 'Waiting to convert');
  assert.equal(told.atWork({ ...job, why: 'Track 2, "Low Tide", is damaged. A good copy is looked for.' }), 'Track 2, "Low Tide", is damaged. A good copy is looked for.');
  assert.equal(told.atWork({ ...job, state: 'converting', done: 4 }), 'Converting 4 of 9');
});
