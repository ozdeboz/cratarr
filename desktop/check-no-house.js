// Before a build (the owner, 2026-10-29: no hard-coded IP addresses or other house-specific endpoints in builds): the
// app's own files, as they go into the package, may hold no private IPv4 address and no host name only a home network
// resolves, nor a name a house's own patterns give (web/scripts/house.cjs, the rule the page's build checks it by too). The
// page the package carries (page/, copied from web/dist by `npm run page`, shipped as resources/page) is read too, as the
// page's build reads web/dist (web/scripts/check-no-house.mjs: pictures and binary files skipped, the settings' examples
// allowed, no host names in a minified bundle): the copy the app ships is checked itself, whatever build it came from. A hit
// is named by file and line only: a public build's log shows no more of it.
//
//   node check-no-house.js [the page folder, page]
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
/** The one rule, the page's build's too (web/scripts/check-no-house.mjs reads the page as built by it). */
const { houseLines } = require('../web/scripts/house.cjs');

/** What the package takes of this folder besides the icons: package.json's build.files, and package.json itself. */
const FILES = [...JSON.parse(fs.readFileSync(path.join(__dirname, 'package.json'), 'utf8')).build.files.filter((f) => !f.includes('*')), 'package.json'];

/** Each `file:line` holding a house's address or name: of the app's own files, then of the page folder `page` (named as the
 *  package carries it, `page/…`), where there is one. */
async function houseHits(page) {
  const own = FILES.flatMap((name) => houseLines(fs.readFileSync(path.join(__dirname, name), 'utf8'), { hosts: true }).map((line) => `${name}:${line}`));
  if (!fs.existsSync(page)) return own;
  const built = await import(pathToFileURL(path.join(__dirname, '..', 'web', 'scripts', 'check-no-house.mjs')).href);
  return [...own, ...built.houseHits(page, process.env).map((hit) => `page/${hit}`)];
}

houseHits(process.argv[2] ?? path.join(__dirname, 'page')).then((hits) => {
  for (const hit of hits) console.error(`${hit}: a house-specific address or name`);
  if (hits.length) {
    console.error(`${hits.length} in the app's own files and the page it carries: the build stops.`);
    process.exit(1);
  }
});
