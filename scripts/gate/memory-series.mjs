// Every machine's memory records read together (the memory step, scripts/gate/memory-step.mjs): a row a machine, a load list, a
// version and a load, with how many runs counted, the median and the range of each figure. It reads this repository's gate
// notes: refs/notes/gate, this machine's own, and refs/notes/gate-<name>, those fetched from another. It compares nothing: the
// step does, on one machine, one load list and one library.
//
//   node scripts/gate/memory-series.mjs [repo]

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { recordsOf, voidBy } from './memory.mjs';

const FIGURES = ['most', 'burst', 'rest', 'took'];

/** The median, the least and the top of some numbers; nothing of none. */
function spreadOf(values) {
  if (!values.length) return undefined;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  const median = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return { median, least: sorted[0], top: sorted.at(-1) };
}

/** The rows of the notes' text, by machine, then as the versions were first measured, then in the loads' order. */
export function seriesOf(text, loads) {
  const lines = [...new Set(text.split('\n'))].join('\n');
  const groups = new Map();
  for (const r of recordsOf(lines).records) {
    const series = `${r.loads} ${r.data === 'before the step' ? r.data : String(r.data).slice(0, 8)}`;
    const key = [r.machine, series, r.tree, r.load].join('\t');
    const group = groups.get(key) ?? { machine: r.machine, series, version: r.version, tree: r.tree, load: r.load, first: r.at, all: [] };
    group.all.push(r);
    if (r.at < group.first) group.first = r.at;
    groups.set(key, group);
  }
  const place = new Map(loads.map((l, i) => [l.name, i]));
  const began = (row) => [...groups.values()].filter((g) => g.machine === row.machine && g.tree === row.tree).map((g) => g.first).sort()[0];
  const rows = [...groups.values()].map(({ all, first, ...row }) => {
    const count = all.filter((r) => !voidBy(r, loads.find((l) => l.name === r.load) ?? {}).length);
    const figures = FIGURES.map((f) => [f, spreadOf(count.map((r) => r[f]).filter((v) => typeof v === 'number'))]).filter(([, v]) => v);
    return { ...row, runs: count.length, void: all.length - count.length, ...Object.fromEntries(figures) };
  });
  const order = (a, b) =>
    a.machine.localeCompare(b.machine) || began(a).localeCompare(began(b)) || a.series.localeCompare(b.series) || (place.get(a.load) ?? 99) - (place.get(b.load) ?? 99);
  return rows.sort(order);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const repo = process.argv[2] ?? '.';
  const git = (...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', maxBuffer: 1 << 28 });
  const refs = git('for-each-ref', '--format=%(refname)', 'refs/notes/gate', 'refs/notes/gate-*').split('\n').filter(Boolean);
  const blobs = refs.flatMap((ref) => git('notes', `--ref=${ref}`, 'list').split('\n').filter(Boolean).map((line) => line.split(' ')[0]));
  const text = [...new Set(blobs)].map((blob) => git('cat-file', '-p', blob)).join('\n');
  const { loads } = JSON.parse(readFileSync(new URL('./memory.json', import.meta.url), 'utf8'));
  const said = (v) => (v ? `${v.median} (${v.least} to ${v.top})` : '');
  const rows = seriesOf(text, loads).map((r) => [r.machine, r.series, r.version, r.tree.slice(0, 9), r.load, r.void ? `${r.runs}, ${r.void} void` : `${r.runs}`, ...FIGURES.map((f) => said(r[f]))]);
  const table = [['machine', 'loads', 'version', 'tree', 'load', 'runs', 'most MB', 'burst MB', 'rest MB', 'longest ask s'], ...rows];
  const widths = table[0].map((_, i) => Math.max(...table.map((row) => row[i].length)));
  for (const row of table) console.log(row.map((cell, i) => cell.padEnd(widths[i])).join('  ').trimEnd());
}
