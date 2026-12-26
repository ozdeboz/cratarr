// The two route checks (0.20's gate item, the owner 2026-12-12, after the artist rename was found with no caller and no test):
// every server route has a caller in the page or the apps, or is declared as reached from outside (routes-outside.txt); and
// route coverage, read from the requests the test runs sent (the server's CRATARR_ROUTES_HEARD lines: the server tests' and
// the browser suite's), never from the source text: a route is covered by a success its handler answered (the owner,
// 2026-12-13), a 2xx, or a 3xx where its success is a redirect (routes-redirect.txt). Each answer is a list that only shrinks (lists.mjs: routes-uncalled.txt,
// routes-untested.txt); a route with no caller is wired in or deleted by hand, never by this check.
//
//   node scripts/gate/routes.mjs report <repo> <heard file>...      the report's JSON, for lists.mjs's uncalled and untested
//   node scripts/gate/routes.mjs callers <repo>                      its uncalled routes alone (no test run needed)
//
// The route table is the lookup lists' (server/tests/get_lookups.txt, write_lookups.txt): the server's LK.0 scan holds them to
// every route the router registers, so they are the table, not a reading of the code of their own. A route is covered by a
// request its handler answered: the sign-in's 401 and the router's 405 are a sweep's, never a handler's. A route is called by a
// client whose code names its path (the page, the desktop app and the Android app, their tests not counted), its method not
// read: a client's call names its verb in too many ways to read them all. A route's area, for the page meaning check
// (meaning.mjs), is the one reading of the server's code here, its registrations (registered): the lists do not name it.

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const byCodePoint = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const lines = (text) => text.replaceAll('\r', '').split('\n');

/** The route table: the lookup lists' first column (`METHOD /path`), each route once, in code point order. */
export function table(...lists) {
  const routes = new Set();
  for (const text of lists) {
    for (const line of lines(text)) {
      if (!line.trim() || line.startsWith('#')) continue;
      routes.add(line.split('|')[0].trim());
    }
  }
  return [...routes].sort(byCodePoint);
}

/** The routes a success of their handler answered in the heard files' requests (`METHOD /route STATUS` a line): a 2xx, or a
 * 3xx where `redirect(route)` says its success is one. A refusal (4xx) or a failure (5xx) covers nothing (the owner,
 * 2026-12-13; REST coverage's success class: Martin-Lopez et al., A-TEST 2019). */
export function covered(heard, redirect = () => false) {
  const out = new Set();
  for (const text of heard) {
    for (const line of lines(text)) {
      const at = line.lastIndexOf(' ');
      if (at < 1) continue;
      const [route, status] = [line.slice(0, at), line.slice(at + 1)];
      if (/^2\d\d$/.test(status) || (/^3\d\d$/.test(status) && redirect(route))) out.add(route);
    }
  }
  return out;
}

const escaped = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** A route's path as a client's code may name it: each `{parameter}` anything up to the next slash (a template's `${…}`, a
 * literal id, nothing at all where the string ends and the code adds it); a rest parameter `{*…}` anything after. */
function pathPattern(path) {
  let out = '';
  for (const part of path.split(/(\{[^}]*\})/)) {
    if (part.startsWith('{*')) out += '[^\\s"\'`]*';
    else if (part.startsWith('{')) out += '(?:\\$\\{[^}]*\\}|[^/\\s"\'`?])*';
    else out += escaped(part);
  }
  // Where a parameter ends the path, the string may end before it: the code adds the value (`'/api/files/' + rel`).
  return new RegExp(`${out}(?![A-Za-z0-9_-])`);
}

/** The arguments of a call whose `(` is at `open`: each top-level one's text, and where its `)` is. */
function args(text, open) {
  const out = [];
  let depth = 0;
  let from = open + 1;
  let quote = '';
  for (let i = open; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === '\\') i++;
      else if (c === quote) quote = '';
      continue;
    }
    if (c === "'" || c === '"' || c === '`') quote = c;
    else if (c === '(' || c === '[' || c === '{') depth++;
    else if (c === ')' || c === ']' || c === '}') {
      depth--;
      if (depth === 0) {
        if (text.slice(from, i).trim()) out.push(text.slice(from, i).trim());
        return { list: out, close: i };
      }
    } else if (c === ',' && depth === 1) {
      out.push(text.slice(from, i).trim());
      from = i + 1;
    }
  }
  return { list: out, close: text.length - 1 };
}

/** A helper's parameter names, from the text between its parentheses (types and defaults left out). */
const paramsOf = (list) => list.split(',').map((p) => p.split(/[:=]/)[0].trim()).filter(Boolean);

/** The path a route() call makes, written as a template's text (`list`, its arguments: the table's path, then a value for each
 * parameter): a literal value in its place, a parameter of the helper `params` as the page encodes one, any other as itself. */
function routed(list, params) {
  const values = list.slice(1);
  let at = 0;
  return list[0].slice(1, -1).replace(/\{[^}]*\}/g, () => {
    const value = values[at++] ?? '';
    const literal = /^(['"])(.*)\1$/.exec(value);
    if (literal) return literal[2];
    return params.includes(value) ? `\${encodeURIComponent(${value})}` : `\${${value}}`;
  });
}

/** The clients' path helpers by name, each one's parameters and the path it makes: one returning a template
 * (`const trackPath = (source, id) => \`/api/track/${…}/${…}\``), or route()'s path, a query after it or not
 * (`const trackPath = (source, id) => route('/api/track/{source}/{id}', source, id)`, lib/core/route). */
export function pathHelpers(clients) {
  const helpers = new Map();
  const def = /(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*\(([^)]*)\)\s*(?::\s*string\s*)?=>\s*`([^`]*)`/g;
  const made = /(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*\(([^)]*)\)\s*(?::\s*[\w.]+\s*)?=>\s*(?:withQuery\(\s*)?route\(/g;
  for (const text of clients) {
    for (const m of text.matchAll(def)) {
      if (/^\/(api|rest)\//.test(m[3])) helpers.set(m[1], { params: paramsOf(m[2]), body: m[3] });
    }
    for (const m of text.matchAll(made)) {
      const { list } = args(text, m.index + m[0].length - 1);
      if (/^(['"])\/(api|rest)\//.test(list[0] ?? '')) helpers.set(m[1], { params: paramsOf(m[2]), body: routed(list, paramsOf(m[2])) });
    }
  }
  return helpers;
}

/** The clients' code with each call of a path helper (pathHelpers) replaced by the path it makes: a string literal argument
 * put in its place, any other left a parameter; a call inside a template's `${…}` joins the text around it. */
export function inlined(clients) {
  const helpers = pathHelpers(clients);
  if (!helpers.size) return clients;
  const call = new RegExp(`(?<![\\w$.])(${[...helpers.keys()].map(escaped).join('|')})\\(`, 'g');
  return clients.map((text) => {
    let out = '';
    let at = 0;
    for (const m of text.matchAll(call)) {
      if (m.index < at) continue;
      const open = m.index + m[1].length;
      // The definition itself is no call.
      if (/(?:const|let)\s+$/.test(text.slice(Math.max(0, m.index - 12), m.index))) continue;
      const { list, close } = args(text, open);
      const { params, body } = helpers.get(m[1]);
      let path = body;
      params.forEach((p, i) => {
        const literal = /^(['"])(.*)\1$/.exec(list[i] ?? '');
        if (literal) path = path.replace(new RegExp(`\\$\\{(?:encodeURIComponent\\()?${escaped(p)}\\)?\\}`, 'g'), literal[2]);
      });
      const inTemplate = text.slice(m.index - 2, m.index) === '${' && text[close + 1] === '}';
      out += text.slice(at, inTemplate ? m.index - 2 : m.index) + (inTemplate ? path : `\`${path}\``);
      at = inTemplate ? close + 2 : close + 1;
    }
    return out + text.slice(at);
  });
}

/** Whether a text names a route's path: its pattern, or, a rest parameter ending it, the path up to that. */
function namer(path) {
  const pattern = pathPattern(path);
  const bare = path.replace(/\{\*[^}]*\}$/, '');
  return (text) => pattern.test(text) || (bare !== path && text.includes(bare));
}

/** Whether a client's code names the route's path. */
export function called(route, clients) {
  const names = namer(route.slice(route.indexOf(' ') + 1));
  return clients.some((text) => names(text));
}

/** A reader of the route paths a text names (`paths`, the table's), each the most specific: a path dropped where a longer
 * one named begins with it (`/api/me` where `/api/me/devices/{id}` is named), as a path's pattern takes a longer one's text
 * too. The page meaning check's calls (meaning.mjs). */
export function namedIn(paths) {
  const tests = paths.map((path) => ({ path, names: namer(path) }));
  const parts = (p) => p.split('/').filter(Boolean);
  const begins = (short, long) => {
    const [a, b] = [parts(short), parts(long)];
    return a.length < b.length && a.every((s, i) => s === b[i] || s.startsWith('{') || b[i].startsWith('{'));
  };
  return (text) => {
    const hit = tests.filter((t) => t.names(text)).map((t) => t.path);
    return hit.filter((p) => !hit.some((q) => begins(p, q)));
  };
}

/** Where the server registers each of its routes (`known`, the table's paths): `.route("<path>", …)` in its crates' sources
 * (`sources`, path → text), a test file and what follows a `#[cfg(test)]` module not read, nor a path the table does not
 * hold (a stand-in for another service's API); path → its file. Today that file names the route's area
 * (server/crates/api/src/api/<area>.rs); after the server's B1, the handler's owner crate will. Throws where two files
 * register one of the table's paths. */
export function registered(sources, known) {
  const out = new Map();
  for (const [file, text] of sources) {
    if (/(^|\/)tests?\/|(^|[/_])tests?(_|\.rs$)|_whole\.rs$/.test(file)) continue;
    const cut = text.search(/#\[cfg\(test\)\]\s*mod\s+\w+/);
    for (const m of (cut < 0 ? text : text.slice(0, cut)).matchAll(/\.route\(\s*"([^"]+)"/g)) {
      if (!known.has(m[1])) continue;
      const was = out.get(m[1]);
      if (was && was !== file) throw new Error(`${m[1]} is registered by ${was} and by ${file}`);
      out.set(m[1], file);
    }
  }
  return out;
}

/** A list of routes, each a decision (`METHOD /path` or `METHOD /prefix*`, a tab, why): whether it names a route. A line
 * without its reason throws. */
function declared(text, file) {
  const exact = new Set();
  const prefixes = [];
  for (const line of lines(text)) {
    if (!line.trim() || line.startsWith('#')) continue;
    const [route, why] = line.split('\t');
    if (!why?.trim()) throw new Error(`${file}: "${line}" gives no reason`);
    if (route.endsWith('*')) prefixes.push(route.slice(0, -1));
    else exact.add(route);
  }
  return (route) => exact.has(route) || prefixes.some((p) => route.startsWith(p));
}

/** The routes reached from outside (routes-outside.txt). */
export const outside = (text) => declared(text, 'routes-outside.txt');

/** The routes whose success is a redirect (routes-redirect.txt), a 3xx covering them. */
export const redirects = (text) => declared(text, 'routes-redirect.txt');

/** The report: the routes no test covers, and those no client calls and nothing outside reaches, each in code point order. */
export function report({ routes, heard, clients, outsideText, redirectText }) {
  const done = covered(heard, redirects(redirectText));
  const reached = outside(outsideText);
  const code = inlined(clients);
  return {
    untested: routes.filter((r) => !done.has(r)).sort(byCodePoint),
    uncalled: routes.filter((r) => !reached(r) && !called(r, code)).sort(byCodePoint),
  };
}

/** A client's code: the page's sources, the desktop app's and the Android app's main sources; tests, builds and
 * dependencies not counted. */
function clientFiles(repo) {
  const out = [];
  const walk = (dir, keep) => {
    let names;
    try {
      names = readdirSync(dir);
    } catch {
      return;
    }
    for (const name of names) {
      if (['node_modules', 'build', 'dist', 'target', '.gradle', 'generated', 'test', 'tests', 'androidTest'].includes(name)) continue;
      // The desktop app's page is the page's build, copied (desktop/scripts/copy-page.js): the page's sources are read.
      if (name === 'page' && dir === join(repo, 'desktop')) continue;
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path, keep);
      else if (keep.test(name) && !/\.(test|spec)\./.test(name)) out.push(readFileSync(path, 'utf8'));
    }
  };
  walk(join(repo, 'web/src'), /\.(ts|js|svelte)$/);
  walk(join(repo, 'desktop'), /\.(ts|js|mjs|cjs)$/);
  walk(join(repo, 'android'), /\.kt$/);
  return out;
}

function main() {
  const [mode, repo, ...heardFiles] = process.argv.slice(2);
  if (!['report', 'callers'].includes(mode) || !repo) {
    console.error('node scripts/gate/routes.mjs report <repo> <heard file>... | callers <repo>');
    process.exit(2);
  }
  const read = (p) => readFileSync(join(repo, p), 'utf8');
  const routes = table(read('server/tests/get_lookups.txt'), read('server/tests/write_lookups.txt'));
  if (mode === 'callers') {
    const { uncalled } = report({ routes, heard: [], clients: clientFiles(repo), outsideText: read('routes-outside.txt'), redirectText: read('routes-redirect.txt') });
    console.log(JSON.stringify({ uncalled }, null, 1));
    return;
  }
  const heard = heardFiles.map((f) => readFileSync(f, 'utf8'));
  if (!heard.some((t) => t.trim())) {
    console.error('routes: no request heard: the test runs named no CRATARR_ROUTES_HEARD file, or it is empty');
    process.exit(1);
  }
  console.log(JSON.stringify(report({ routes, heard, clients: clientFiles(repo), outsideText: read('routes-outside.txt'), redirectText: read('routes-redirect.txt') }), null, 1));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
