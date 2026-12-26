// Release notes as code (0.20; Keep a Changelog's shape, as Towncrier and changesets build it): one fragment per change a
// person notices, written with the change, and one changelog the release cut assembles them into. The commit check
// (server/crates/privacy, `No-Note:`) holds a commit that changes what a person sees to a fragment.
//
// A fragment is `docs/changes/<id>.md`: its front matter, then its one line as a person reads it.
//
//   ---
//   kind: fixed            new, changed or fixed
//   highlight: true        optional: shown even where its kind is folded away (a point release's fixes)
//   ---
//   **A record whose last track is gone retires with it,** wherever that track went.
//
// docs/CHANGELOG.md holds every release, newest first, never trimmed: `## <X.Y.Z> - <YYYY-MM-DD>`, then its Highlights, New,
// Changed and Fixed, each a list.
//
//   node scripts/gate/notes.mjs check <changes folder> <changelog>     every fragment and the changelog's shape; exit 1
//   node scripts/gate/notes.mjs cut <X.Y.Z> <YYYY-MM-DD> <changes folder> <changelog>
//                                                                      the release's section from the fragments, newest
//                                                                      first; the fragments it took removed

import { existsSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The kinds, in a section's order, and their headings. */
export const KINDS = { new: 'New', changed: 'Changed', fixed: 'Fixed' };
/** A release's groups, in their order: its highlights, then each kind. */
const GROUPS = ['Highlights', ...Object.values(KINDS)];
const RELEASE = /^## (\d+\.\d+\.\d+) - (\d{4}-\d{2}-\d{2})$/;

/** A fragment's text read: `{ kind, highlight, line }`; throws naming what is wrong. */
export function fragment(text) {
  const all = text.replaceAll('\r', '');
  const m = all.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/);
  if (!m) throw new Error('no front matter: the fragment starts with ---, its fields, ---');
  const fields = {};
  for (const raw of m[1].split('\n')) {
    const f = raw.match(/^(\w+):\s*(.*?)\s*$/);
    if (!f) throw new Error(`front matter: "${raw}" is no field`);
    if (!['kind', 'highlight'].includes(f[1])) throw new Error(`front matter: no field ${f[1]}; kind and highlight are`);
    fields[f[1]] = f[2];
  }
  if (!(fields.kind in KINDS)) throw new Error(`kind: "${fields.kind ?? ''}", not one of ${Object.keys(KINDS).join(', ')}`);
  if (fields.highlight !== undefined && !['true', 'false'].includes(fields.highlight)) {
    throw new Error(`highlight: "${fields.highlight}", not true or false`);
  }
  const body = m[2].trim();
  if (!body) throw new Error('no line after the front matter');
  if (/\n\s*\n/.test(body)) throw new Error('more than one paragraph: a fragment is one line');
  if (/^([-*+] |#|\d+\. )/.test(body)) throw new Error('a list item or a heading: a fragment is one line, the list is the cut\'s');
  return { kind: fields.kind, highlight: fields.highlight === 'true', line: body.split('\n').map((l) => l.trim()).join(' ') };
}

/** A release's section from its fragments (each `{ id, kind, highlight, line }`), in their ids' order within a group. */
export function section(version, date, fragments) {
  const sorted = [...fragments].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  const groups = [['Highlights', sorted.filter((f) => f.highlight)], ...Object.entries(KINDS).map(([kind, heading]) => [heading, sorted.filter((f) => !f.highlight && f.kind === kind)])];
  const out = [`## ${version} - ${date}`, ''];
  for (const [heading, items] of groups) {
    if (items.length) out.push(`### ${heading}`, '', ...items.map((f) => `- ${f.line}`), '');
  }
  return out.join('\n');
}

/** Two releases (X.Y.Z) in order: negative when `a` is the older. */
function compare(a, b) {
  const x = a.split('.').map(Number);
  const y = b.split('.').map(Number);
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

/** The changelog's releases, newest first: `{ version, date, groups }`, `groups` the headings under it in order; throws
 * naming what is out of shape. */
export function releases(changelog) {
  const found = [];
  for (const line of changelog.replaceAll('\r', '').split('\n')) {
    if (line.startsWith('## ')) {
      const m = line.match(RELEASE);
      if (!m) throw new Error(`a release heading out of shape: "${line}", not "## X.Y.Z - YYYY-MM-DD"`);
      const last = found[found.length - 1];
      if (last && !(compare(m[1], last.version) < 0 && m[2] <= last.date)) {
        throw new Error(`${m[1]} (${m[2]}) out of order: newest first, below ${last.version} (${last.date})`);
      }
      found.push({ version: m[1], date: m[2], groups: [] });
    } else if (line.startsWith('### ')) {
      const heading = line.slice(4);
      const release = found[found.length - 1];
      if (!release) throw new Error(`"${line}" before any release`);
      const at = GROUPS.indexOf(heading);
      const before = GROUPS.indexOf(release.groups[release.groups.length - 1] ?? '');
      if (at < 0) throw new Error(`${release.version}: no group ${heading}; ${GROUPS.join(', ')} are`);
      if (at <= before) throw new Error(`${release.version}: ${heading} out of order or twice: ${GROUPS.join(', ')}`);
      release.groups.push(heading);
    } else if (line.startsWith('#') && found.length) {
      throw new Error(`"${line}" inside ${found[found.length - 1].version}: a release holds its groups alone`);
    }
  }
  return found;
}

/** The changelog with `section` as its newest release; throws when that release is there already or is not the newest. */
export function cut(changelog, section) {
  const [release] = releases(section);
  if (!release) throw new Error('the section holds no release');
  if (releases(changelog).some((r) => r.version === release.version)) throw new Error(`${release.version} is in the changelog already`);
  const text = changelog.replaceAll('\r', '');
  const at = text.search(/^## /m);
  const out = at < 0 ? `${text.trimEnd()}\n\n${section}` : `${text.slice(0, at)}${section}\n${text.slice(at)}`;
  releases(out);
  return out;
}

/** The fragments of a folder, each `{ id, file, ... }`, by their ids; those out of shape as failures. */
function fragments(folder) {
  const found = [];
  const failures = [];
  const files = existsSync(folder) ? readdirSync(folder).filter((f) => f.endsWith('.md')).sort() : [];
  for (const f of files) {
    const file = join(folder, f);
    try {
      found.push({ id: f.slice(0, -3), file, ...fragment(readFileSync(file, 'utf8')) });
    } catch (e) {
      failures.push(`${file}: ${e.message}`);
    }
  }
  return { found, failures };
}

function main() {
  const [mode, ...args] = process.argv.slice(2);
  if (mode === 'check' && args.length === 2) {
    const [folder, changelog] = args;
    const { found, failures } = fragments(folder);
    try {
      if (!existsSync(changelog)) throw new Error('no changelog');
      releases(readFileSync(changelog, 'utf8'));
    } catch (e) {
      failures.push(`${changelog}: ${e.message}`);
    }
    for (const f of failures) console.error(f);
    console.log(failures.length ? `notes: ${failures.length} out of shape` : `notes: ${found.length} fragments waiting for the cut; ${changelog} in shape`);
    return failures.length ? 1 : 0;
  }
  if (mode === 'cut' && args.length === 4) {
    const [version, date, folder, changelog] = args;
    if (!/^\d+\.\d+\.\d+$/.test(version) || !/^\d{4}-\d{2}-\d{2}$/.test(date)) {
      console.error('cut <X.Y.Z> <YYYY-MM-DD> <changes folder> <changelog>');
      return 2;
    }
    const { found, failures } = fragments(folder);
    if (failures.length || !found.length) {
      for (const f of failures) console.error(f);
      console.error(failures.length ? 'notes: no cut while a fragment is out of shape' : 'notes: no fragments to cut');
      return 1;
    }
    writeFileSync(changelog, cut(readFileSync(changelog, 'utf8'), section(version, date, found)));
    for (const f of found) unlinkSync(f.file);
    console.log(`notes: ${version} cut from ${found.length} fragments into ${changelog}`);
    return 0;
  }
  console.error('check <changes folder> <changelog> | cut <X.Y.Z> <YYYY-MM-DD> <changes folder> <changelog>');
  return 2;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
