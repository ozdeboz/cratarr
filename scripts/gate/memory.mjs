// The memory step's verdict (0.20: the image's memory and speed on record): pure, from the runs' records alone. A record is one
// line of the gate's note, `  memory-run {...}`, its format numbered. Runs are compared only within a series (the load list's
// version, the data's checksum, the limit) on one machine with one kernel and one Docker.
//
// The states, the first that holds:
//   failed        a run of this image was killed, restarted, ended by itself, or logged an error
//   not measured  a load has fewer runs that count than it asks for; a void run (`voidBy`) does not
//   measure       a reference needs runs first: it has too few here (round 1), or this image's runs lie above its last ones
//                 (`lies`) and the two are to be measured in turn (round 2)
//   finding       still above in round 2, a kind of warning not on the list, a job that waited for memory where a reference had
//                 none waiting, or a run ended at its ceiling (`ceilingOf`); the go for the release names it
//   green         none of these
// The references are the last release and the anchor, the first release of the series: growth too small to be found from one
// release to the next is found against the anchor, which moves only when the owner accepts a rise.
//
// "Above" is said of all runs against all: of each pair, one run of this image's and one of the reference's, how often the
// first is higher (the rank sum of Mann and Whitney), and it must be so often that chance does it in at most one of twelve
// orders. Against the reference's highest run alone, more runs found no more: the highest rises with their number. A rise
// must also matter: from one median to the other the figure's own least (10 MB), or two in a hundred of the older where that
// is more. One under it stays in the records unnamed; against the anchor such rises add up.
//
// A wait is judged by itself, not by its figures: the server holds a job back while memory in use, the job's need and its reserve
// pass its fill, so an image that holds more has the job's answer a quarter of an hour late with no higher peak to show for it
// (100 MB more, 2026-12-25: nine of nine busy runs, 18.5 minutes instead of 3.5). A run ended early, at the wait or at its
// ceiling, counts for what it reached; a peak it did not come to can hide a rise, never make one, and its own finding stands.
//
// What it finds, resampled from the runs of 2026-12-24 and 25 (15 busy, 12 quiet; rough, as they are few): with five runs and
// nobody asking, a rise of 30 MB in 8 of 10 cases, 40 MB in 19 of 20; under the busy load, whose runs lie further apart, with
// nine runs 40 MB in 3 of 4 and 50 MB in 9 of 10 (with five, 50 MB in 2 of 3). What it misses: a single smaller rise, and
// what a load does not do. How often it is wrong by chance: about one comparison in 150 (`falseAlarm`), were the machine the
// same both times; where it has drifted since the earlier runs only round 2 holds, one in twelve.

/** The number of a record's format; a line of another is not read. */
export const FORMAT = 1;
/** The most often chance alone may call one image above itself, a round. */
const CHANCE = 1 / 12;
/** The part of the older median a rise must reach to matter, where that is more than its figure's own least. */
const PART = 0.02;
/** The seconds between two samples past which a peak may have been missed. */
export const MOST_GAP = 0.25;
/** The seconds a run may take where no earlier one says, and how many times the earlier ones' median where they do. */
const CEILING = 900;
const TIMES = 3;
/** What a record says of a run ended at its ceiling. */
export const AT_CEILING = 'at the ceiling';
/** The figures every run has, in MB. */
const ALWAYS = ['most', 'rest'];
const MARK = '  memory-run ';

/** A record as its line. */
export const lineOf = (record) => MARK + JSON.stringify(record);

/** The records in a text of notes, and how many of its record lines could not be read. */
export function recordsOf(text) {
  const records = [];
  let unread = 0;
  for (const line of text.split('\n').filter((l) => l.startsWith(MARK))) {
    const record = parsed(line.slice(MARK.length));
    if (record?.format === FORMAT) records.push(record);
    else unread += 1;
  }
  return { records, unread };
}

function parsed(json) {
  try {
    return JSON.parse(json);
  } catch {
    return null;
  }
}

/** Why a run fails its image. */
export function brokenBy(run) {
  if (run.killed) return ['killed at the limit'];
  return [
    ...(run.restarts ? [`restarted ${run.restarts} times`] : []),
    ...(run.exit ? [`ended by itself, exit ${run.exit}`] : []),
    ...run.errors.map((e) => `in the log: ${e}`),
  ];
}

/** Why a run does not count, `load` its load. */
export function voidBy(run, load) {
  if (!run.ended) return ['cut off'];
  return [
    ...(run.refused.length ? [`asks refused or failed: ${run.refused.join(', ')}`] : []),
    ...(run.rested || run.cut ? [] : ['never at rest']),
    ...(run.gap > MOST_GAP ? [`${run.gap} s without a sample`] : []),
    ...(load.trigger && !run.triggered ? ['what it waits for was not seen'] : []),
    ...ALWAYS.filter((f) => typeof run[f] !== 'number').map((f) => `no figure for ${f}`),
  ];
}

const rounded = (x) => Math.round(x * 10) / 10;
const sorted = (xs) => [...xs].sort((a, b) => a - b);
const median = (xs) => sorted(xs)[(xs.length - 1) / 2];

/** The seconds a run of `load` may take, by the whole ones among `runs`; a job's wait for memory comes on top (figures.py). */
export function ceilingOf(runs, load) {
  const lasted = runs.filter((r) => r.load === load && !r.cut && r.lasted).map((r) => r.lasted);
  return lasted.length ? TIMES * sorted(lasted)[Math.floor(lasted.length / 2)] : CEILING;
}

/** The orders of `a` runs among `b` others, by the pairs in which one of the `a` is the higher. */
function orders(a, b) {
  if (!a || !b) return [1];
  // The highest of them all is one of the `a`, above every one of the `b`, or one of the `b`.
  const [first, second] = [orders(a - 1, b), orders(a, b - 1)];
  return Array.from({ length: a * b + 1 }, (_, pairs) => (first[pairs - b] ?? 0) + (second[pairs] ?? 0));
}

/** The pairs of `runs` runs a side that chance reaches in at most CHANCE of the orders, and how often it does. */
function cut(runs) {
  const ways = orders(runs, runs);
  const all = ways.reduce((a, b) => a + b, 0);
  let [pairs, over] = [ways.length, 0];
  while ((over + ways[pairs - 1]) / all <= CHANCE) over += ways[--pairs];
  return { pairs, chance: over / all };
}

/** The pairs in which a run must be the higher, of `runs` runs a side, for the one image to lie above the other. */
export const needed = (runs) => cut(runs).pairs;

/** Whether `ours` lie above `theirs`, as many runs; equal runs are half a pair. */
function lies(ours, theirs) {
  const pairs = ours.flatMap((x) => theirs.map((y) => (x > y ? 1 : x === y ? 0.5 : 0))).reduce((a, b) => a + b, 0);
  return pairs >= needed(ours.length);
}

/** How often `comparisons` of an image with itself, `runs` runs a side, end in a finding, both rounds independent. */
export const falseAlarm = (runs, comparisons) => 1 - (1 - cut(runs).chance ** 2) ** comparisons;

/** A load's runs that count, the last it asks for, and what is said where they are too few (null: enough). */
export function counted(runs, load) {
  const mine = runs.filter((r) => r.load === load.name);
  const reasons = mine.map((r) => [...brokenBy(r), ...voidBy(r, load)]);
  const good = mine.filter((_, i) => !reasons[i].length).slice(-load.runs);
  const bad = reasons.filter((r) => r.length);
  const voids = bad.length ? `, ${bad.length} void (${[...new Set(bad.flat())].join('; ')})` : '';
  return { good, short: good.length < load.runs ? `${load.name}: ${good.length} of ${load.runs} runs${voids}` : null };
}

/** Each figure's comparison of a load: both medians, the range of `theirs`, whether `ours` lie above by enough to matter. A
 *  figure not every run has is none of this load's. */
function compared(ours, theirs, figures) {
  return figures
    .filter(({ name }) => [...ours, ...theirs].every((r) => typeof r[name] === 'number'))
    .map(({ name, unit, least }) => {
      const [mine, its] = [ours, theirs].map((runs) => sorted(runs.map((r) => r[name])));
      const [middle, older] = [median(mine), median(its)];
      const matters = middle - older >= Math.max(least, PART * older);
      return { figure: name, unit, middle, older, above: matters && lies(mine, its), range: `${its[0]} to ${its.at(-1)}` };
    });
}

/** What this image's runs say against one reference's: `{ short, measure, findings, notes }`, each a list. */
function against(reference, ours, theirs, { loads, figures, session }) {
  const said = { short: [], measure: [], findings: [], notes: [] };
  const second = (r) => r.round === 2 && r.session === session;
  const few = loads.filter((load) => counted(theirs.filter((r) => !second(r)), load).short);
  if (few.length) {
    // Measured in this session already, and still too few: not asked for again.
    const tried = theirs.filter((r) => r.session === session && !second(r));
    if (tried.length) said.short = few.map((load) => `${reference.name}: ${counted(tried, load).short}`);
    else {
      const why = 'too few runs of it in this series, on this machine as it is';
      said.measure = [{ ...reference, round: 1, loads: few.map((l) => l.name), why }];
    }
    return said;
  }
  const again = { loads: [], why: [] };
  for (const load of loads) {
    const first = (runs) => counted(runs.filter((r) => !second(r)), load).good;
    const risen = compared(first(ours), first(theirs), figures).filter((c) => c.above);
    if (!risen.length) continue;
    const [mine, its] = [ours, theirs].map((runs) => counted(runs.filter(second), load));
    const describe = ({ figure, unit, middle, older, range }) =>
      `${load.name} ${figure} ${middle} ${unit}, ${rounded(middle - older)} ${unit} above the ${older} of ${reference.name} (${range})`;
    if (!theirs.some((r) => second(r) && r.load === load.name)) {
      again.loads.push(load.name);
      again.why.push(...risen.map(describe));
      continue;
    }
    if (mine.short) said.short.push(`this image again: ${mine.short}`);
    if (its.short) said.short.push(`${reference.name} again: ${its.short}`);
    if (mine.short || its.short) continue;
    const now = new Map(compared(mine.good, its.good, figures).map((c) => [c.figure, c]));
    for (const was of risen) {
      const c = now.get(was.figure);
      if (c.above) said.findings.push(`${describe(c)}, measured twice`);
      else said.notes.push(`${describe(was)}, but not when measured again in turn: ${c.middle} ${c.unit} against ${c.older} (${c.range})`);
    }
  }
  if (again.loads.length) said.measure = [{ ...reference, round: 2, loads: again.loads, why: again.why.join('; ') }];
  return said;
}

/** What the waits for memory in `ours` say against each reference's runs in `same`: `{ findings, notes }`, a line a load and job. A
 *  record with no `waits` is of a tool that noted none: whether that run waited is not known, and the line says so. */
function waitsIn(ours, same, references) {
  const said = { findings: [], notes: [] };
  const waited = ours.flatMap((r) => (r.waits ?? []).map((w) => ({ ...w, load: r.load, run: r })));
  for (const key of new Set(waited.map((w) => `${w.load}: ${w.job ?? 'a job'}`))) {
    const its = waited.filter((w) => `${w.load}: ${w.job ?? 'a job'}` === key);
    const of = (runs) => runs.filter((r) => r.load === its[0].load);
    // A load alone in its kind is run by this image only: there is no reference to it.
    const ran = references.map((ref) => ({ ...ref, runs: of(same.filter((r) => r.tree === ref.tree)) })).filter((ref) => ref.runs.length);
    const known = ran.map((ref) => ({ ...ref, runs: ref.runs.filter((r) => r.waits) })).filter((ref) => ref.runs.length);
    const none = known.filter((ref) => ref.runs.every((r) => !r.waits.length));
    const had = known.filter((ref) => !none.includes(ref));
    const most = (field) => Math.max(...its.map((w) => w[field] ?? 0));
    const how = most('seconds') ? `up to ${most('seconds')} s` : 'its end not seen';
    const what = `${key} waited for room in ${new Set(its.map((w) => w.run)).size} of ${of(ours).length} runs, ${how}, for ${most('need')} MB with up to ${most('used')} MB in use`;
    const names = (refs) => refs.map((r) => r.name).join(', ');
    const silent = ran.filter((ref) => !known.some((k) => k.tree === ref.tree));
    const unknown = silent.length ? `; not known of ${names(silent)}` : '';
    if (none.length) said.findings.push(`${what}; in none of ${names(none)}${unknown}`);
    else if (had.length) said.notes.push(`${what}; as with ${names(had)}${unknown}`);
    else if (silent.length) said.findings.push(`${what}${unknown}`);
    else said.findings.push(`${what}; no other release's runs to hold it to`);
  }
  return said;
}

/** The verdict on the image of `tree`: `{ state, why, measure, findings, notes }`. `records` holds this session's runs of it and
 *  every run kept of the `references` (`{ name, tree }`); `series` and `here` are what is measured and where, `figures` those
 *  judged (`{ name, unit, least }`), `warnings` the kinds of warning known; a load is `{ name, runs, trigger, alone }`, `runs`
 *  odd; one `alone` must count and not break, and is compared with nothing. */
export function verdictOf({ records, tree, session, series, here, references, loads, figures, warnings }) {
  const alike = Object.entries({ ...series, ...here });
  const same = records.filter((r) => alike.every(([k, v]) => r[k] === v)).sort((a, b) => a.at.localeCompare(b.at));
  const ours = same.filter((r) => r.tree === tree && r.session === session);
  const verdict = (state, more = {}) => ({ state, why: [], measure: [], findings: [], notes: [], ...more });

  const broken = [...new Set(ours.flatMap((r) => brokenBy(r).map((b) => `${r.load}: ${b}`)))];
  if (broken.length) return verdict('failed', { why: broken });
  const waits = waitsIn(ours, same, references);
  const over = ours.filter((r) => r.cut === AT_CEILING).map((r) => `${r.load}: a run was still at it after ${r.lasted} s and was ended`);
  const alone = [...new Set(over), ...waits.findings];
  const short = loads.map((load) => counted(ours.filter((r) => r.round === 1), load).short).filter(Boolean);
  if (short.length) return verdict('not measured', { why: short, findings: alone, notes: waits.notes });

  const compared = { loads: loads.filter((l) => !l.alone), figures, session };
  const said = references.map((ref) => against(ref, ours, same.filter((r) => r.tree === ref.tree), compared));
  const all = (key) => said.flatMap((s) => s[key]);
  const kinds = [...new Set(ours.flatMap((r) => Object.keys(r.warned)))].filter((k) => !warnings.includes(k));
  const findings = [...all('findings'), ...alone, ...kinds.map((k) => `a kind of warning not on the list: ${k}`)];
  const notes = [...waits.notes, ...(references.length ? all('notes') : ['nothing to compare with: the first of its series'])];
  const more = { findings, notes, measure: all('measure') };
  if (all('short').length) return verdict('not measured', { ...more, why: all('short') });
  if (more.measure.length) return verdict('measure', more);
  return verdict(findings.length ? 'finding' : 'green', more);
}
