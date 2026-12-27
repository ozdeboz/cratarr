// The page's own player over the table every player is held to (shared/queue-commands.json, whose `about` says how it reads): what
// Cratarr tells it, and the queue that makes (lib/playing/localPlayer, the real one, on tests/harness/fakeStream).
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { audio, fromRest, player, runFor, settle, track } from '../harness/fakeStream.ts';

const { local, namesUnheld, playOnCommand } = player;

type Left = { queue: string; playing: string | null; paused?: true; reports?: true };
type Case = { name: string; queue: string; playing: string; told?: Record<string, unknown>[]; after: Left; today?: { page?: Left } };
const { cases } = JSON.parse(readFileSync(new URL('../../../shared/queue-commands.json', import.meta.url), 'utf8')) as { cases: Case[] };

/** `"a b"` as tracks, each its letter's, with the letter as its entry. */
const tracks = (letters: string) => letters.split(' ').filter(Boolean).map((l) => ({ ...track(l, 100), entry: l }));
/** A command as the table writes it, made the wire's. */
const wire = (m: Record<string, unknown>) => (typeof m.tracks === 'string' ? { ...m, tracks: tracks(m.tracks) } : m);

/** What the page holds now, as the table writes it; what it shows playing is what is heard. */
function left(): Left {
  const playing = local.queue[local.index]?.entry ?? null;
  assert.equal(local.paused, audio.paused, 'shown as it stands');
  if (playing !== null || !audio.paused) assert.equal(audio.heard()?.track ?? null, playing, 'the track shown is the one heard');
  return { queue: local.queue.map((t) => t.entry).join(' '), playing, ...(playing !== null && audio.paused ? { paused: true as const } : {}) };
}

beforeEach(fromRest);

for (const c of cases.filter((x) => x.told))
  test(c.name, async () => {
    const queue = tracks(c.queue);
    playOnCommand({ command: 'play', tracks: queue, index: queue.findIndex((t) => t.entry === c.playing) });
    await settle();
    await runFor(1);
    let reports = false;
    for (const m of c.told!) {
      // Read before the command is carried out, as lib/playing/playOnTarget reads it.
      reports ||= namesUnheld(m);
      playOnCommand(wire(m));
      await settle();
      await runFor(1);
    }
    assert.deepEqual({ ...left(), ...(c.after.reports && reports ? { reports: true } : {}) }, c.today?.page ?? c.after);
  });
