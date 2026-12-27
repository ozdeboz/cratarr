// The gate's tiers and its proof (0.20, docs/plans.md "The gate by steps"). Each step's result is kept on the gate note of
// the commit's tree (`git notes --ref=gate` on the tree's id), one line a run: `<step> <status> <seconds>s ...`. A commit is
// proven for a tier when every step the tier requires has its latest result green for that tree, however the results were
// reached (one run of the tier, or steps run alone, on this commit or another of the same tree). Three tiers by purpose:
// check (a peer's work handed back unrun: the quick checks and the test steps its diff reaches), landing (everything a
// merge to trunk needs), release (landing with the release candidate, the upgrade rehearsal and the image's memory).
//
//   node scripts/gate/tiers.mjs required <tier> [paths file]     the steps, one a line, in the gate's order
//   node scripts/gate/tiers.mjs unproven <tier> <note file> [paths file] [<step>...]
//                                                               the required steps not green, one a line, but those named
//                                                               last where the tier goes on without them; exit 1 if any
//   node scripts/gate/tiers.mjs carried <tier> <base note file> [paths file]
//                                                               the steps a fix carries from its base's tree, one a line
//   node scripts/gate/tiers.mjs scheduled                       the weekly set, one a line
//   node scripts/gate/tiers.mjs landable <note file> <paths file> [<parent note file> <parent paths file>...]
//                                                               whether the tree may land (`landable`): what it rests
//                                                               on, exit 0; else the steps not green, one a line, exit 1
// A paths file holds `git diff --name-status -M`'s lines (a move keeps both its paths).

import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { ALWAYS, REACHED, TRIGGERED, changesOf, reach } from './reach.mjs';

/** Every step the gate knows, in its order. */
/** The route coverage (0.20's gate, the owner 2026-12-12): the server tests' and the browser suite's requests read against the
 * route table, so a landing's alone, after both; each tree its own. */
export const STEPS = [...ALWAYS, ...REACHED, 'routes', 'red', 'candidate', 'rehearsal', 'memory', 'contract', 'coverage'];

/** The weekly set (0.20's tiers and gaps): never blocking, a failure a finding. The dependencies' advisories read fresh, the
 * one-line edits timed against their median, the pure core's mutants, the stand-in held to the real server's answers. */
export const SCHEDULED = ['deny', 'edits', 'contract', 'coverage'];

/** The tiers by purpose. */
export const TIERS = ['check', 'landing', 'release'];

/** The steps `tier` requires of a diff changing `paths`, in STEPS' order. */
export function required(tier, paths) {
  const reached = reach(paths);
  const landing = [...ALWAYS, ...REACHED.filter((step) => !TRIGGERED.includes(step) || reached.includes(step)), 'routes', 'red'];
  const wanted = { check: [...ALWAYS, ...reached], landing, release: [...landing, 'candidate', 'rehearsal', 'memory'] }[tier];
  if (!TIERS.includes(tier) || !wanted) throw new Error(`no tier ${tier}: ${TIERS.join(', ')}`);
  return STEPS.filter((step) => wanted.includes(step));
}

/** The steps a fix carries from the tree before it (0.20's tiers and gaps: a small fix reruns only the steps it can reach):
 * those `tier` requires that `changes` cannot reach and that were green on the base's note. Never the quick checks, the
 * red run, nor what is built of the whole tree or measured on it (the image, the candidate, the rehearsal, the memory), nor
 * the browser suite: each proof runs it on its own machine (the owner, 2026-12-19). */
export function carried(tier, changes, baseNote) {
  const never = new Set([...ALWAYS, ...reach(changes), 'routes', 'red', 'image', 'candidate', 'rehearsal', 'memory', 'browser']);
  const base = results(baseNote);
  return required(tier, changes).filter((step) => !never.has(step) && base.get(step) === 0);
}

/** Each step's latest status in a gate note's text: step → status (a number). Lines that are no step's result are passed
 * over. */
export function results(note) {
  const latest = new Map();
  for (const line of note.split('\n')) {
    const m = line.match(/^(\S+) (\d+) \d+s\b/);
    if (m && STEPS.includes(m[1])) latest.set(m[1], Number(m[2]));
  }
  return latest;
}

/** The steps of `steps` not green in the note's latest proof itself (0.20's gate after the week of 2026-12-15, the owner
 * 2026-12-19: the browser and the routes in every proof, none left to another machine): the lines under its last `landing` or
 * `release` run's header up to the next run's, a step's latest there 0 and not carried from the tree before. A green from a
 * run of the steps apart, here or in a note fetched from another machine, is not the proof's. */
export function ranInLastProof(note, steps) {
  const lines = note.split('\n');
  const head = lines.findLastIndex((l) => /^(landing|release) \d{4}-/.test(l));
  if (head < 0) return [...steps];
  const next = lines.findIndex((l, i) => i > head && /^[a-z]+ \d{4}-\d\d-\d\dT/.test(l));
  const run = lines.slice(head + 1, next < 0 ? lines.length : next).filter((l) => !/ carried from tree /.test(l));
  return unproven(steps, results(run.join('\n')));
}

/** The steps of `steps` whose latest result is missing or not 0. */
export function unproven(steps, latest) {
  return steps.filter((step) => latest.get(step) !== 0);
}

/** Of the steps still wanted, `left`, those a tier's answer here waits for. `away`: the steps this machine cannot answer (privacy,
 * where no list of names is held). A check goes on without them; a landing and a release wait for every one, so neither is ever
 * proven by a machine that could not ask. */
export function waitsFor(tier, left, away) {
  return tier === 'check' ? left.filter((step) => !away.includes(step)) : left;
}

/** The always-run steps that read prose: secrets and privacy read every added line and message, commits every message, plan the
 * docs. The owner's rule carries a note to a tree whose diff no step reads; a prose diff is read by these, so by that rule
 * itself they run on it again, and every other step of a landing carries (docs/plans.md, nothing lands untested). */
export const READS_PROSE = ['secrets', 'commits', 'privacy', 'plan'];

/** Whether `changes` is prose no step but READS_PROSE reads: each path Markdown or under docs/, reaching no test step (a
 * what's-new page reaches the server's steps, the server's spec and CONTRIBUTING.md its tests, as reach.mjs says). */
export function prose(changes) {
  const paths = changes.flatMap((c) => (typeof c === 'string' ? [c] : [c.from, c.to]));
  return paths.length > 0 && paths.every((p) => p.endsWith('.md') || p.startsWith('docs/')) && reach(changes).length === 0;
}

/** Whether a tree may land on a protected branch (docs/plans.md, "The gate after the week of 2026-12-15": nothing lands
 * untested): its own note (`note`, the diff from its first parent `changes`) proves landing, the browser and the routes
 * green in its latest proof itself (ranInLastProof); or a parent's tree proves it so (`parents`, each its note and the
 * diff from it), that diff is prose, and READS_PROSE are green on the tree's own note. The steps still wanted (none when
 * it may land), and the parent it rests on (its index; null on its own proof). */
export function landable(note, changes, parents) {
  const proof = (text, diff) => {
    const left = unproven(required('landing', diff), results(text));
    return [...left, ...ranInLastProof(text, ['browser', 'routes']).filter((step) => !left.includes(step))];
  };
  const own = proof(note, changes);
  if (!own.length) return { left: [], from: null };
  for (const [i, parent] of parents.entries()) {
    if (!prose(parent.changes) || proof(parent.note, parent.changes).length) continue;
    return { left: unproven(READS_PROSE, results(note)), from: i };
  }
  return { left: own, from: null };
}

/** A file's lines, none where no file is named. */
function lines(file) {
  return file ? readFileSync(file, 'utf8').split('\n').filter(Boolean) : [];
}

/** A diff's changes from a paths file (`git diff --name-status -M`'s lines). */
function changes(file) {
  return changesOf(lines(file));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [mode, tier, a, b, ...away] = process.argv.slice(2);
  if (mode === 'landable') {
    const [note, paths, ...rest] = process.argv.slice(3);
    const parents = [];
    for (let i = 0; i + 1 < rest.length; i += 2) parents.push({ note: readFileSync(rest[i], 'utf8'), changes: changes(rest[i + 1]) });
    const { left, from } = landable(readFileSync(note, 'utf8'), changes(paths), parents);
    console.log(left.length ? left.join('\n') : from === null ? 'proven for landing' : `carried from parent ${from + 1}: prose`);
    process.exitCode = left.length ? 1 : 0;
  } else if (mode === 'required') {
    console.log(required(tier, changes(a)).join('\n'));
  } else if (mode === 'unproven') {
    const note = a ? readFileSync(a, 'utf8') : '';
    const left = unproven(required(tier, changes(b)), results(note));
    // A proof's own browser and routes (the owner, 2026-12-19): green elsewhere is not this proof's.
    if (tier !== 'check') left.push(...ranInLastProof(note, ['browser', 'routes']).filter((s) => !left.includes(s)));
    const open = waitsFor(tier, left, away);
    if (open.length) console.log(open.join('\n'));
    process.exitCode = open.length ? 1 : 0;
  } else if (mode === 'carried') {
    const steps = carried(tier, changes(b), a ? readFileSync(a, 'utf8') : '');
    if (steps.length) console.log(steps.join('\n'));
  } else if (mode === 'scheduled') {
    console.log(SCHEDULED.join('\n'));
  } else {
    console.error('required <tier> [paths file] | unproven <tier> <note file> [paths file] [<step>...] | carried <tier> <base note file> [paths file] | scheduled | landable <note file> <paths file> [<note file> <paths file>...]');
    process.exitCode = 2;
  }
}
