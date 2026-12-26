// The plan check (0.20's order; the spec's rule ids, docs/reference/spec/README.md): the plan and the spec kept in step.
// Three kinds of finding: a rule id cited where no `### <ID> ` rule defines it (in the spec, the version files or the
// runway, docs/plans.md), or defined twice; an item of a version file with an Order section that its Order does not name; a
// rule whose "Planned: X" names a version whose file does not hold it (whether another version's does or none does), or a
// version VERSION says has shipped. A point release's mark (0.18.9) belongs to its version (0.18) and ships by its own
// number; the runway's point-release list holds it too, by that release's entry (decision 0112, amended 2026-12-04: a
// point release's items live there; the owner, 2026-12-24, by question). A theme's mark ("later (Interface text)") is not
// judged, and a file or an entry holds a rule when it names its id or one of its "Also:" ids outside a note of what moved
// out. The findings known today are held in plan-known.txt, each with its reason: a
// new one fails, and one gone fails too until the list drops it, so the list only shrinks. And SRV-15: the window SRV-9
// states held to the start check's vectors (server/crates/domain/tests/vectors/opening.json).
//
//   node scripts/gate/plan.mjs check|shrink|start [root, .] [list, plan-known.txt]
//
// check: the answer above. shrink: drops the findings gone; it refuses while a new one stands. start: writes the list from
// the findings now, for a list's first commit.

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The rule codes the spec's index table lists. */
export function codesOf(readme) {
  return [...readme.matchAll(/^\| ([A-Z]+) \|/gm)].map((m) => m[1]);
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** The rules the spec's files define: id → { file, planned, also, count }. */
export function rulesOf(specs) {
  const rules = new Map();
  for (const { name, text } of specs) {
    // A rule's body runs to the next heading of its level or above, or to the file's end.
    for (const m of text.matchAll(/^### ([A-Z]+-\d+) [\s\S]*?(?=^### |^## |(?![\s\S]))/gm)) {
      const id = m[1];
      const known = rules.get(id);
      if (known) {
        known.count += 1;
        continue;
      }
      const planned = m[0].match(/^Planned: (\d+\.\d+(?:\.(?:\d+|x))?)/m)?.[1] ?? null;
      const alsoLine = m[0].match(/^Also: (.*)$/m)?.[1];
      const also = alsoLine
        ? alsoLine
            .replace(/\s*\(.*$/, '')
            .replace(/\.$/, '')
            .split(',')
            .map((a) => a.trim())
            .filter(Boolean)
        : [];
      rules.set(id, { file: name, planned, also, count: 1 });
    }
  }
  return rules;
}

/** Whether a text names a token on its own (not inside a longer id or number). */
function names(text, token) {
  return new RegExp(`(?<![\\w.-])${escape(token)}(?![\\w-])`).test(text);
}

/** A version file's text that can hold a rule: without its notes of what moved out (a bullet whose words before its first
 * colon say "moved out", with the lines below it indented deeper) or paragraphs of what is out ("Out of 0.20 …"). */
export function heldText(text) {
  const kept = [];
  let skip = null;
  let blank = true;
  for (const line of text.split('\n')) {
    const indent = line.match(/^\s*/)[0].length;
    if (!line.trim()) skip = null;
    else if (skip === 'paragraph' || (skip !== null && indent > skip)) continue;
    else {
      skip = null;
      const bullet = line.match(/^\s*- (.*)$/);
      if (bullet && /\bmoved out\b/i.test(bullet[1].split(':')[0])) skip = indent;
      else if (blank && /^Out of /.test(line)) skip = 'paragraph';
    }
    blank = !line.trim();
    if (skip === null) kept.push(line);
  }
  return kept.join('\n');
}

/** A version file's items: the italic titles of its bullets before its Order, a bullet's child bullets left to their parent. */
function itemsOf(head) {
  const titles = [];
  let inBullet = false;
  const lines = head.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    if (/^- /.test(line)) inBullet = true;
    else if (/^\S/.test(line)) inBullet = false;
    const bullet = /^- /.test(line) || (/^\s+- /.test(line) && !inBullet);
    if (!bullet) continue;
    const m = lines.slice(i).join('\n').match(/^\s*- \*([^*]+)\*/);
    if (m) titles.push(m[1].replace(/\s+/g, ' ').trim());
  }
  return titles;
}

/** Whether a plan mark names a release made by `version` (the repository's VERSION): a version's mark (0.19) by its .0, a
 * point release's (0.19.2) by its own number, one not yet numbered (0.19.x) by the next version. */
export function shipped(mark, version) {
  const [a, b, c = 0] = mark.split('.').map(Number);
  const [x, y, z = 0] = version.split('.').map(Number);
  return a !== x ? a < x : b !== y ? b < y : c <= z;
}

/** The runway's point-release list (decision 0112, amended 2026-12-04): each bullet of the plans that opens on a point
 * release's number in bold ("- **0.20.1, decided** …"), wherever it stands, with the lines indented under it, as
 * { version, text }; its notes of what moved out left out, as a version file's. */
export function pointReleases(plans) {
  const entries = [];
  const lines = plans.replaceAll('\r\n', '\n').split('\n');
  const under = (line) => /^\s+\S/.test(line ?? '');
  for (let i = 0; i < lines.length; i += 1) {
    const head = lines[i].match(/^- \*\*(\d+\.\d+\.\d+)\b/);
    if (!head) continue;
    let end = i + 1;
    while (end < lines.length && (under(lines[end]) || (!lines[end].trim() && under(lines[end + 1])))) end += 1;
    entries.push({ version: head[1], text: heldText(lines.slice(i, end).join('\n')) });
    i = end - 1;
  }
  return entries;
}

/** Every finding over the spec's files ({ name, text }), its index, the version files ({ name, version, text }) and the
 * plans (docs/plans.md's text, where given), sorted: a mark nothing holds, or naming a version the repository's `version`
 * (VERSION, where given) has shipped, among them (the audit of 2026-12-10). */
export function findings({ readme, specs, versions, plans, opening, version }) {
  const out = [];
  const rules = rulesOf(specs);
  for (const [id, r] of rules) if (r.count > 1) out.push(`rule ${id}: defined ${r.count} times`);

  const codes = codesOf(readme);
  if (codes.length) {
    const cited = new RegExp(`(?<![\\w-])(?:${codes.join('|')})-\\d+(?!\\w)`, 'g');
    const citing = [{ name: 'README.md', text: readme }, ...specs, ...versions, ...(plans === undefined ? [] : [{ name: 'plans.md', text: plans }])];
    for (const { name, text } of citing) {
      const missing = new Set();
      for (const m of text.matchAll(cited)) if (!rules.has(m[0])) missing.add(m[0]);
      for (const id of missing) out.push(`cite ${id} in ${name}: no rule`);
    }
  }

  for (const { name, text } of versions) {
    const at = text.indexOf('\n## Order\n');
    if (at < 0) continue;
    const order = text.slice(at).replace(/\s+/g, ' ');
    for (const title of itemsOf(text.slice(0, at))) {
      if (!order.includes(`*${title}*`)) out.push(`order ${name}: *${title}* not in its Order`);
    }
  }

  // A version file holds a rule for its version and its point releases; a point release's entry in the plans, for that release.
  const holding = [...versions.map((v) => ({ version: v.version, text: heldText(v.text) })), ...(plans === undefined ? [] : pointReleases(plans))];
  for (const [id, r] of rules) {
    if (!r.planned) continue;
    const held = [...new Set(holding.filter((v) => [id, ...r.also].some((t) => names(v.text, t))).map((v) => v.version))];
    const series = r.planned.split('.').slice(0, 2).join('.');
    if (version && shipped(r.planned, version)) out.push(`planned ${id}: says ${r.planned}, shipped in ${version}`);
    else if (!held.length) out.push(`planned ${id}: says ${r.planned}, held by none`);
    else if (!held.includes(series) && !held.includes(r.planned)) out.push(`planned ${id}: says ${r.planned}, held by ${held.sort().join(', ')}`);
  }
  // SRV-15, judged where the vectors are given (the CLI gives them, null where the file is missing).
  if (opening !== undefined) out.push(...windowFindings(specs, opening));
  return [...new Set(out)].sort();
}

/** SRV-15: the versions SRV-9's first paragraph names as "0.18.x" against the start check's vectors: those opening
 * ("upgrade") are the window, and one stops the version below it. `opening` null: the vectors file is missing. */
export function windowFindings(specs, opening) {
  const out = [];
  let stated = [];
  for (const { text } of specs) {
    const rule = text.match(/^### SRV-9 [\s\S]*?(?=^### |^## |(?![\s\S]))/m)?.[0];
    if (!rule) continue;
    const intro = rule.split(/^Planned: /m)[0];
    stated = [...new Set([...intro.matchAll(/(?<![\d.])(\d+\.\d+)\.x\b/g)].map((m) => m[1]))];
  }
  if (!stated.length) out.push('window: no SRV-9 rule naming versions as 0.18.x');
  if (opening == null) out.push('window: no start check vectors (tests/vectors/opening.json)');
  if (out.length) return out;

  const series = (v) => v.split('.').slice(0, 2).join('.');
  const of = (expect) => new Set(opening.vectors.filter((v) => v.version && v.expect === expect).map((v) => series(v.version)));
  const opens = of('upgrade');
  const stops = of('stop');
  for (const s of stated) if (!opens.has(s)) out.push(`window ${s}: SRV-9 names it, no vector opens it`);
  for (const s of opens) if (!stated.includes(s)) out.push(`window ${s}: a vector opens it, SRV-9 does not name it`);
  const [major, minor] = stated.map((s) => s.split('.').map(Number)).sort((a, b) => a[0] - b[0] || a[1] - b[1])[0];
  const below = `${major}.${minor - 1}`;
  if (minor > 0 && !stops.has(below)) out.push(`window ${below}: the version below the window, no vector stops it`);
  return out.sort();
}

/** What is wrong with the findings against the list held: a new finding, or one gone that the list still holds. */
export function judge(known, found) {
  const k = new Set(known);
  const f = new Set(found);
  return [
    ...found.filter((x) => !k.has(x)).map((x) => `new: ${x}`),
    ...known.filter((x) => !f.has(x)).map((x) => `gone: ${x} (drop it: plan.mjs shrink)`),
  ];
}

function main() {
  const [mode, root = '.', list = 'plan-known.txt'] = process.argv.slice(2);
  if (!['check', 'shrink', 'start'].includes(mode)) {
    console.error('check|shrink|start [root] [list]');
    process.exit(2);
  }
  const specDir = join(root, 'docs', 'reference', 'spec');
  const versionDir = join(root, 'docs', 'versions');
  const read = (dir, name) => ({ name, text: readFileSync(join(dir, name), 'utf8').replaceAll('\r\n', '\n') });
  const specs = readdirSync(specDir).filter((n) => n.endsWith('.md') && n !== 'README.md').map((n) => read(specDir, n));
  const versions = readdirSync(versionDir)
    .filter((n) => /^\d+\.\d+\.md$/.test(n))
    .map((n) => ({ ...read(versionDir, n), version: n.slice(0, -3) }));
  const vectors = join(root, 'server', 'crates', 'domain', 'tests', 'vectors', 'opening.json');
  const opening = existsSync(vectors) ? JSON.parse(readFileSync(vectors, 'utf8')) : null;
  const versionFile = join(root, 'VERSION');
  const version = existsSync(versionFile) ? readFileSync(versionFile, 'utf8').trim() : undefined;
  const plansFile = join(root, 'docs', 'plans.md');
  const plans = existsSync(plansFile) ? readFileSync(plansFile, 'utf8').replaceAll('\r\n', '\n') : undefined;
  const found = findings({ readme: read(specDir, 'README.md').text, specs, versions, plans, opening, version });
  const listPath = join(root, list);
  if (mode === 'start') {
    writeFileSync(listPath, found.map((f) => `${f}\n`).join(''));
    console.log(`plan: ${list} started with ${found.length} findings`);
    return;
  }
  const known = readFileSync(listPath, 'utf8').split('\n').map((l) => l.trimEnd()).filter((l) => l && !l.startsWith('#'));
  const wrong = judge(known, found);
  if (mode === 'check') {
    for (const w of wrong) console.log(w);
    console.log(wrong.length ? `plan: ${wrong.length} against ${list}` : `plan: in step, ${known.length} known in ${list}`);
    process.exit(wrong.length ? 1 : 0);
  }
  const fresh = wrong.filter((w) => w.startsWith('new: '));
  if (fresh.length) {
    for (const w of fresh) console.log(w);
    console.log('plan: not shrunk while a new finding stands');
    process.exit(1);
  }
  const still = new Set(found);
  const text = readFileSync(listPath, 'utf8').split('\n');
  const kept = text.filter((l) => !l.trim() || l.startsWith('#') || still.has(l.trimEnd()));
  writeFileSync(listPath, kept.join('\n'));
  console.log(`plan: ${list} shrunk to the findings now`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
