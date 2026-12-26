// The page's route paths (0.20, A: "the page's route paths generated from the server's route table"): the table's paths
// (routes.mjs's table, from the lookup lists the router is held to) written as one type, RoutePath, the paths the page's
// route() takes (web/src/lib/core/route.ts). scripts/generated.sh writes it with the server's generated types, into
// web/src/lib/generated/routes.ts; route-paths.test.mjs holds the committed file to the lists.
//
//   node scripts/gate/route-paths.mjs <file>     the type from server/tests' lookup lists, written to <file>

import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { table } from './routes.mjs';

const HEAD = [
  "// The server's route paths, from its route table (server/tests/get_lookups.txt and write_lookups.txt): the paths",
  "// lib/core/route's route() takes. Written by scripts/generated.sh (scripts/gate/route-paths.mjs), never by hand.",
];

/** The file's text for the table's `routes` (`METHOD /path` each): each path once, in code point order. A path the type
 * cannot hold as it is written (a quote, a backslash, a space) is refused, and so is a table with none. Pure. */
export function routePaths(routes) {
  const paths = [...new Set(routes.map((r) => r.slice(r.indexOf(' ') + 1)))].sort();
  if (!paths.length) throw new Error('no route in the table');
  const odd = paths.find((p) => !/^\/[\w/{}.-]*$/.test(p));
  if (odd !== undefined) throw new Error(`not a path the type holds as it is: ${odd}`);
  const last = paths.length - 1;
  return [...HEAD, 'export type RoutePath =', ...paths.map((p, i) => `  | '${p}'${i === last ? ';' : ''}`), ''].join('\n');
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [file] = process.argv.slice(2);
  if (!file) {
    console.error('usage: node scripts/gate/route-paths.mjs <file>');
    process.exit(2);
  }
  const list = (name) => readFileSync(new URL(`../../server/tests/${name}`, import.meta.url), 'utf8');
  writeFileSync(file, routePaths(table(list('get_lookups.txt'), list('write_lookups.txt'))));
}
