// Mutation testing on the pure core (0.20, decision 0114: a test that never fails when the code is broken is found by
// machine). cargo-mutants changes the rules' and the domain's code one way at a time (the Dockerfile's mutants stages) and a
// change no test notices is "missed". Today's are listed in mutants-known.txt, a list that only shrinks (the owner, by
// question): a new miss in a landing's diff fails it, and a miss gone fails until the list drops it. A miss is keyed by its file and
// what was changed, not its line, so an edit above it moves nothing; a key may stand more than once. An equivalent mutant,
// one no test can tell from the code (`|` for `^` on a bit set once, a clause the code before it implies), is rewritten away,
// never listed (the owner, 2026-12-13, by question).
//
//   node scripts/gate/mutants.mjs check|start|shrink <missed.txt> <list> [<tested.txt>]
//   node scripts/gate/mutants.mjs shards <k/K> <parallel>     (a slice's cargo-mutants shards, side by side)
//
// check: the answer above. start: writes the list from the misses now. shrink: drops the misses gone; it refuses while a
// new one stands. With tested.txt (the run's mutants: a landing's diff's) each answers only for the mutants the run tested.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** A missed mutant's key: cargo-mutants' `<file>:<line>:<col>: <what>` without its line and column. */
export function keyOf(line) {
  const m = line.trim().match(/^(.+?):\d+:\d+: (.+)$/);
  return m ? `${m[1]}: ${m[2]}` : line.trim();
}

/** The misses `missed` (cargo-mutants' lines) holds beyond `known` (keys), and the known ones it no longer holds, each key
 *  as often as it stands beyond the other. */
export function compare(missed, known, tested) {
  const inRun = tested ? new Set(tested.map(keyOf)) : null;
  const left = new Map();
  for (const key of known.filter((k) => !inRun || inRun.has(k))) left.set(key, (left.get(key) ?? 0) + 1);
  const found = [];
  for (const key of missed.map(keyOf)) {
    if (left.get(key)) left.set(key, left.get(key) - 1);
    else found.push(key);
  }
  const gone = [...left].flatMap(([key, count]) => Array(count).fill(key));
  return { found, gone };
}

/** The list after a run of some of the mutants (a landing's diff's): the known misses the run did not test, kept, and the run's own misses. */
export function rewritten(known, missed, tested) {
  const inRun = new Set(tested.map(keyOf));
  return [...known.filter((k) => !inRun.has(k)), ...missed.map(keyOf)].sort();
}

/** Slice `k/K` as `parallel` cargo-mutants shards of `K × parallel`, run side by side. */
export function shardsOf(slice, parallel) {
  const [k, of] = slice.split('/').map(Number);
  return Array.from({ length: parallel }, (_, i) => `${k * parallel + i}/${of * parallel}`);
}

const HEADER = [
  '# The pure core\'s missed mutants (scripts/gate/mutants.mjs): a change to the rules or the domain no test notices, by its',
  '# file and what was changed. A list that only shrinks: a test that catches one takes it off.',
];

const keysIn = (text) => text.split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [how, missedFile, list, testedFile] = process.argv.slice(2);
  if (how === 'shards') {
    console.log(shardsOf(missedFile, Number(list)).join(' '));
    process.exit(0);
  }
  const missed = keysIn(readFileSync(missedFile, 'utf8'));
  const known = existsSync(list) ? keysIn(readFileSync(list, 'utf8')) : [];
  const tested = testedFile ? keysIn(readFileSync(testedFile, 'utf8')) : null;
  const { found, gone } = compare(missed, known, tested);
  const write = (keys) => writeFileSync(list, [...HEADER, ...keys, ''].join('\n'));
  const after = () => (tested ? rewritten(known, missed, tested) : missed.map(keyOf).sort());
  if (how === 'start') {
    write(after());
  } else if (how === 'shrink' && !found.length) {
    write(after());
    console.log(`dropped ${gone.length}`);
  } else {
    for (const f of found) console.log(`missed, new: ${f}`);
    for (const g of gone) console.log(`caught now, drop it from the list: ${g}`);
    process.exitCode = found.length || gone.length || !['check', 'shrink'].includes(how) ? 1 : 0;
  }
}
