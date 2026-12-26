// The owners' declared doors (APP-5, docs/reference/spec/apps.md; the owner, 2026-12-11): each owner's door.txt lists the
// files owners above it may import, and the import check (imports.mjs) fails any other. No barrel: an index.ts that
// re-exports runs every module it names, so a module taking one rule loaded its owner's API calls, WebAssembly, runes and
// DOM. This writes each door from the imports that reach the owner today (static, re-exports and lazy ones alike), a door
// already there keeping its lines; the importers stay as they are.
//
//   node scripts/gate/fronts.mjs dry|write [repository]   dry: the doors it would write; write: writes them

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { doorOf, filesUnder, placeOf, resolve, specifiers, tiersOf } from './imports.mjs';

const LIB = 'src/lib/';
const DOOR = 'door.txt';

/** An owner's door from its text: the import check's own reading (imports.mjs). */
export { doorOf };

/** The doors to write: `Map(door path → text)` for the lib's files (a Map of paths under web/ to their text, a door.txt
 * among them where one is) and APP-5's tiers. A door lists every file of its owner an owner on a higher tier imports, with
 * the lines it held for files still there (a file moved away leaves its old owner's door). */
export function doorsOf(files, tiers) {
  const owners = tiers.flat();
  const tier = new Map(tiers.flatMap((os, i) => os.map((o) => [o, i])));
  const place = (p) => placeOf(p, new Map(), owners);
  const has = (p) => files.has(p);
  const listed = new Map();
  for (const owner of owners) {
    const old = files.get(`${LIB}${owner}/${DOOR}`);
    if (old !== undefined) listed.set(owner, new Set([...doorOf(owner, old)].filter(has)));
  }
  const list = (owner, path) => {
    if (!listed.has(owner)) listed.set(owner, new Set());
    listed.get(owner).add(path);
  };
  for (const from of [...files.keys()].sort()) {
    const a = place(from);
    if (!owners.includes(a) || from.endsWith(DOOR)) continue;
    for (const spec of specifiers(files.get(from))) {
      const to = resolve(from, spec, has);
      const b = to && place(to);
      if (owners.includes(b) && b !== a && tier.get(b) < tier.get(a)) list(b, to);
    }
  }
  const doors = new Map();
  for (const owner of [...listed.keys()].sort()) {
    const whose = `${owner}${owner.endsWith('s') ? "'" : "'s"}`;
    const lines = [...listed.get(owner)].map((p) => p.slice(`${LIB}${owner}/`.length)).sort();
    doors.set(
      `${LIB}${owner}/${DOOR}`,
      [`# ${whose} door: the files owners above it may import (APP-5; scripts/gate/fronts.mjs wrote it from the imports of the day).`, ...lines, ''].join('\n'),
    );
  }
  return doors;
}

function main() {
  const [mode, repo = '.'] = process.argv.slice(2);
  if (!['dry', 'write'].includes(mode)) {
    console.error('dry|write [repository]');
    return 2;
  }
  const web = join(repo, 'web');
  const paths = filesUnder(web, 'src').filter((f) => /\.(ts|js|svelte)$/.test(f) || f.endsWith(`/${DOOR}`));
  const files = new Map(paths.map((f) => [f, readFileSync(join(web, f), 'utf8')]));
  const doors = doorsOf(files, tiersOf(readFileSync(join(repo, 'docs/reference/spec/apps.md'), 'utf8')));
  for (const [path, text] of doors) console.log(`${path}: ${text.split('\n').length - 2} files`);
  if (mode === 'write') for (const [path, text] of doors) writeFileSync(join(web, path), text);
  return 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
