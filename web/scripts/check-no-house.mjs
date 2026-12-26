// The page as built holds no house's address or name (scripts/house.cjs, the one rule; the audit of 2026-12-10, M8): the
// server's image, the desktop app and the Android app each carry this same web/dist, so the page's build checks it where it
// is made and stops on a hit. A hit is named by file and line only: a public build's log shows no more of it. The page's
// host names are not read (a minified bundle's `e.local` is code); its addresses and the house's own patterns are.
//
//   node scripts/check-no-house.mjs [built page folder, dist]

import { readFileSync, readdirSync } from 'node:fs';
import { extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { houseLines } from './house.cjs';

/** The settings' own examples of an address, shown as placeholders (NetworkPart, PlayersSettings, AuthPart, ServersGroup). */
const EXAMPLES = ['192.168.1.5', '192.168.1.10', '172.19.0.0'];
/** Pictures, sounds and fonts, not read. */
const MEDIA = new Set(['.png', '.jpg', '.jpeg', '.webp', '.avif', '.gif', '.ico', '.woff', '.woff2', '.ttf', '.otf', '.mp3', '.ogg', '.opus', '.flac', '.wav']);

/** The files in `dir`, by their path inside it (forward slashes). */
function filesIn(dir, inside = '') {
  return readdirSync(join(dir, inside), { withFileTypes: true }).flatMap((e) => {
    const at = inside ? `${inside}/${e.name}` : e.name;
    if (e.isDirectory()) return filesIn(dir, at);
    return e.isFile() ? [at] : [];
  });
}

/** Each `file:line` of the built page in `dir` holding a house's address or name; a binary file (a NUL in its start) is not
 *  read. */
export function houseHits(dir, env = {}) {
  return filesIn(dir)
    .sort()
    .flatMap((name) => {
      if (MEDIA.has(extname(name).toLowerCase())) return [];
      const bytes = readFileSync(join(dir, name));
      if (bytes.subarray(0, 8000).includes(0)) return [];
      return houseLines(bytes.toString('utf8'), { env, allowed: EXAMPLES }).map((line) => `${name}:${line}`);
    });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const hits = houseHits(process.argv[2] ?? 'dist', process.env);
  for (const hit of hits) console.error(`${hit}: a house-specific address or name`);
  if (hits.length) {
    console.error(`${hits.length} in the page as built: the build stops.`);
    process.exit(1);
  }
}
