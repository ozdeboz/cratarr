// The memory step's course (0.20: the image's memory and speed on record): which runs, in which order, what is made again, and
// when it ends. The runs are measured by tools/image-memory/measure.py and judged by memory.mjs; the loads, the figures, the
// known warnings and the releases compared with are in memory.json beside this file.
//
// First this image's runs of every load, the loads mixed, so what the machine does meanwhile falls on all alike. Then what the
// verdict asks for: a release with too few runs on this machine as it is, then the releases an image lies above, in turn with it.
// A void run is made again, REDO a load at most; a run of this image that was killed or broke ends the step. Each run has a
// ceiling (memory.mjs, `ceilingOf`), and one ended at it is not made again. An image's first run in which a job waits for memory
// runs out, so how long is known once; its later ones of that load are ended a minute into the wait.
//
//   node scripts/gate/memory-step.mjs <repo> <commit> <work folder> <notes file> <summary file>
//       the commit's image (cratarr:gate-<commit>) measured and judged; each record a line of the summary, the samples and the
//       logs packed under ~/.cratarr/memory/<session>. <notes file> holds the earlier notes' text. Exit 1 where it failed or
//       was not measured; a finding is on the note and in the answer, never a failure. Linux alone: elsewhere not measured here

import { execFileSync, spawnSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, hostname, release } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { AT_CEILING, FORMAT, brokenBy, ceilingOf, counted, lineOf, recordsOf, verdictOf } from './memory.mjs';

/** The void runs of a load made again, an image and a round. */
const REDO = 2;

/** The runs of `loads` for `images`, `{ image, load }` each, in order: every load spread over the whole, and in each load the
 *  images one after the other, the one that went last going first the next time. A load measured `along` with others has none. */
export function orderOf(loads, images) {
  const own = loads.filter((l) => !l.along);
  const rounds = Math.max(...own.map((l) => l.runs));
  const due = (load, i) => Math.floor(((i + 1) * load.runs) / rounds) - Math.floor((i * load.runs) / rounds);
  const turns = new Map(own.map((l) => [l.name, 0]));
  return Array.from({ length: rounds }, (_, i) => i).flatMap((i) => {
    const from = i % own.length;
    return [...own.slice(from), ...own.slice(0, from)]
      .filter((load) => due(load, i))
      .flatMap((load) => {
        const turn = turns.get(load.name);
        turns.set(load.name, turn + 1);
        return (turn % 2 ? [...images].reverse() : images).map((image) => ({ image, load: load.name }));
      });
  });
}

/** The step's course: the verdict (`verdictOf`), its runs measured by `measure(image, load, { ceiling, cut })` (its records, one a
 *  load it measured; `ceiling` the seconds it may take, `cut` whether a job's wait for memory ends it) and each handed to `keep` with whose, where and when. `past` holds the runs on record of the `references`;
 *  `ours` and each of them is `{ name, tree, commit }`, `id` this session, `now()` the time as text. */
export function session({ loads, figures, warnings, series, here, ours, references, past, measure, keep, id, now }) {
  const records = [...past];
  const of = (image, round) => records.filter((r) => r.tree === image.tree && r.session === id && r.round === round);
  const broken = () => records.some((r) => r.tree === ours.tree && r.session === id && brokenBy(r).length);
  const alike = (r) => Object.entries({ ...series, ...here }).every(([k, v]) => r[k] === v);
  const take = (image, load, round) => {
    const cut = records.some((r) => r.tree === image.tree && r.session === id && r.load === load && r.waits?.length > 0);
    for (const measured of measure(image, load, { ceiling: ceilingOf(records.filter(alike), load), cut })) {
      const whose = { format: FORMAT, commit: image.commit, tree: image.tree, session: id, round, at: now() };
      const record = { ...whose, ...here, ...series, ...measured };
      records.push(record);
      keep(record);
    }
  };
  /** The runs of these loads for these images, and the void ones again; ended at once where this image broke. */
  const play = (wanted, images, round) => {
    for (const { image, load } of orderOf(wanted, images)) {
      take(image, load, round);
      if (broken()) return;
    }
    for (const image of images) {
      for (const load of wanted) {
        if (of(image, round).some((r) => r.cut === AT_CEILING && ['start', load.name].includes(r.load))) continue;
        for (let again = 0; again < REDO && counted(of(image, round), load).short; again += 1) {
          take(image, load.name, round);
          if (broken()) return;
        }
      }
    }
  };
  /** The loads to run for the names asked: one measured along with others is run with the first compared one. */
  const carrying = (names) => {
    const compared = loads.filter((l) => !l.along && !l.alone);
    const found = compared.filter((l) => names.includes(l.name));
    return found.length ? found : compared.slice(0, 1);
  };
  const judge = () => verdictOf({ records, tree: ours.tree, session: id, series, here, references, loads, figures, warnings });

  play(loads.filter((l) => !l.along), [ours], 1);
  let verdict = judge();
  // Each round once a release: the verdict says `not measured` where a round left too few, and asks for none again.
  for (const round of [1, 2]) {
    const asked = verdict.measure.filter((m) => m.round === round);
    if (verdict.state !== 'measure' || !asked.length) continue;
    const releases = references.filter((r) => asked.some((m) => m.tree === r.tree));
    play(carrying(asked.flatMap((m) => m.loads)), round === 1 ? releases : [ours, ...releases], round);
    verdict = judge();
  }
  return verdict;
}

const TOOL = fileURLToPath(new URL('../../tools/image-memory/measure.py', import.meta.url));
const said = (what, ...args) => execFileSync(what, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }).trim();

/** The step on this machine: its verdict. */
function stepOn(repo, commit, work, notes, summary) {
  const list = JSON.parse(readFileSync(new URL('./memory.json', import.meta.url), 'utf8'));
  const git = (...args) => said('git', '-C', repo, ...args);
  const imageOf = (named) => {
    const of = git('rev-parse', `${named}^{commit}`);
    const version = git('show', `${of}:VERSION`);
    return { name: version, version, commit: of, tree: git('rev-parse', `${of}^{tree}`), tag: `cratarr:gate-${of}` };
  };
  const ours = { ...imageOf(commit), name: 'this image' };
  // Another commit in their place, for the step's own proof (scripts/gate/memory-proof.sh).
  const last = imageOf(process.env.GATE_MEMORY_LAST ?? list.last.commit);
  const anchor = imageOf(process.env.GATE_MEMORY_ANCHOR ?? list.anchor.commit);
  // One image where the first release of the series is the last; none is compared with itself.
  const references = [last, anchor].filter((r, i, all) => r.tree !== ours.tree && all.findIndex((o) => o.tree === r.tree) === i);

  /** An image this machine has not, built from its commit as the image step builds. */
  const built = (image) => {
    if (spawnSync('docker', ['image', 'inspect', image.tag], { stdio: 'ignore' }).status === 0) return;
    const from = join(work, `source-${image.commit.slice(0, 9)}`);
    git('worktree', 'add', '--quiet', '--detach', from, image.commit);
    try {
      execFileSync('docker', ['build', '--progress=plain', '-t', image.tag, '-f', join(from, 'Dockerfile'), from], { stdio: 'inherit' });
    } finally {
      git('worktree', 'remove', '--force', from);
    }
  };
  // A base kept from a run before it, for the step's own proof; its checksum is written once it is whole.
  const base = process.env.GATE_MEMORY_BASE ?? join(work, 'base');
  const whole = join(base, 'checksum');
  /** The image's own folder: the library as the first release of the series read it in, opened once by the image. */
  const folderOf = (image) => {
    const folder = join(work, image.tree);
    if (existsSync(folder)) return folder;
    built(image);
    console.log(`${image.version} ${image.tree.slice(0, 9)}: opens the library`);
    said('python3', '-I', TOOL, 'open', image.tag, base, folder);
    return folder;
  };

  const id = new Date().toISOString().replace(/[:.]/g, '-');
  const kept = join(process.env.GATE_MEMORY_KEPT ?? join(homedir(), '.cratarr', 'memory'), id);
  mkdirSync(kept, { recursive: true });
  built(ours);
  built(anchor);
  if (!existsSync(whole)) {
    console.log(`${anchor.version}: reads the library in, about twenty minutes`);
    rmSync(base, { recursive: true, force: true });
    writeFileSync(whole, said('python3', '-I', TOOL, 'base', anchor.tag, base, String(Math.floor(Date.now() / 1000))));
  }
  const data = readFileSync(whole, 'utf8');
  let n = 0;
  const measure = (image, load, { ceiling, cut }) => {
    // The upgrade is this image's first start on what the last release left.
    const folder = folderOf(load === 'upgrade' ? last : image);
    const out = join(kept, `${String(++n).padStart(2, '0')}-${image.tree.slice(0, 9)}-${load}`);
    const args = ['-I', TOOL, 'run', image.tag, folder, load, out, String(ceiling), ...(cut ? ['cut'] : [])];
    const run = spawnSync('python3', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
    const records = run.stdout.split('\n').filter(Boolean).map((line) => ({ version: image.version, ...JSON.parse(line) }));
    // The measuring itself broke off: a void run of the load, not a figure.
    return run.status === 0 ? records : [{ version: image.version, load, ended: false, refused: [], errors: [], warned: {} }];
  };
  const keep = (record) => {
    appendFileSync(summary, `${lineOf(record)}\n`);
    const { load, round, most, rest, burst, took, cut, waits } = record;
    const said = { most, rest, burst, took, cut, waited: waits?.length || undefined };
    console.log(`${record.version} ${record.tree.slice(0, 9)} ${load}, round ${round}: ${JSON.stringify(said)}`);
  };
  const { records: past, unread } = recordsOf(readFileSync(notes, 'utf8'));
  if (unread) console.log(`${unread} earlier records of another format, not read`);
  const here = { machine: hostname(), kernel: release(), docker: said('docker', 'version', '--format', '{{.Server.Version}}') };
  const series = { loads: 1, data, limit: 768 };
  return session({ ...list, series, here, ours, references, past, measure, keep, id, now: () => new Date().toISOString() });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [repo, commit, work, notes, summary] = process.argv.slice(2);
  if (!summary) {
    console.error('usage: memory-step.mjs <repo> <commit> <work folder> <notes file> <summary file>');
    process.exit(2);
  }
  if (!existsSync('/proc/self/status')) {
    console.error("not measured here: a container's memory is read from Linux's /proc");
    process.exit(1);
  }
  mkdirSync(work, { recursive: true });
  try {
    const verdict = stepOn(repo, commit, work, notes, summary);
    const lines = [...verdict.why, ...verdict.findings.map((f) => `FINDING ${f}`), ...verdict.notes];
    for (const line of [verdict.state, ...lines]) {
      console.log(line);
      appendFileSync(summary, `  memory: ${line}\n`);
    }
    process.exitCode = ['green', 'finding'].includes(verdict.state) ? 0 : 1;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
