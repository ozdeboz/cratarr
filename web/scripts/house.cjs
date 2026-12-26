// One rule for a house's addresses and names in what is built (the owner, 2026-10-29: no hard-coded IP addresses or other
// house-specific endpoints in builds): desktop/check-no-house.js reads the desktop app's own files by it, and
// scripts/check-no-house.mjs the page as built. A house's own names come from CRATARR_HOUSE_PATTERNS, comma-separated regular
// expressions set where the build runs (an environment variable), so they never sit in this public repository.
'use strict';

/** RFC 1918's ranges and link-local; RFC 5737's documentation ones (192.0.2.0/24 and the like) are fine. */
const PRIVATE =
  /\b(?:10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|169\.254\.\d{1,3}\.\d{1,3})\b/g;
/** A host name only a home network resolves. Read in hand-written files alone: in a minified bundle `e.local` is code. */
const HOME_HOST = /\b[a-z0-9-]+\.(?:fritz\.box|local|lan|home\.arpa|internal)\b/i;

/** The house's own patterns, from CRATARR_HOUSE_PATTERNS in `env`. */
function housePatterns(env) {
  return (env.CRATARR_HOUSE_PATTERNS ?? '')
    .split(',')
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => new RegExp(p, 'i'));
}

/** The lines of `text` (from 1) naming a house: a private address not `allowed`, a home network's host name where `hosts`
 *  asks for them, or a name the house's own patterns give. */
function houseLines(text, { env = process.env, hosts = false, allowed = [] } = {}) {
  const own = housePatterns(env);
  return text.split('\n').flatMap((line, i) => {
    const address = [...line.matchAll(PRIVATE)].some((m) => !allowed.includes(m[0]));
    return address || (hosts && HOME_HOST.test(line)) || own.some((p) => p.test(line)) ? [i + 1] : [];
  });
}

module.exports = { houseLines };
