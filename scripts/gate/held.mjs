// The complexity step's answer (decision 0117): each codebase's complexity is its tool's own rules, at error, its old findings
// held by the tool's own mechanism. The page's is `pnpm complexity`'s own exit; the two the image runs (the Dockerfile's
// complexity-report stage) are read here from its reports:
//   the server's, Clippy's own exit by the lint table of server/Cargo.toml, an `#[expect]` on each function held; the errors it
//   showed are said, each once. An expect no longer needed is the compiler's warning, so the warnings step's (warnings.txt);
//   Android's, detekt's findings past its baseline (android/detekt-baseline.xml), each failing, named, and each entry of it
//   that a fresh baseline lacks (the stage's --create-baseline beside it), so it only shrinks. Its exit 2 is "findings past
//   the baseline", an answer; any other but 0 is detekt's failure.
//
//   node scripts/gate/held.mjs <reports folder>   exit 1 where anything is past what its tool holds

import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

const [reports] = process.argv.slice(2);
if (!reports) {
  console.error('held.mjs <reports folder>');
  process.exit(2);
}
const failures = [];
const read = (name) => readFileSync(join(reports, name), 'utf8');
const status = (name) => (existsSync(join(reports, name)) ? read(name).trim() : 'missing');
const slash = (path) => path.replaceAll('\\', '/');

function server() {
  const said = new Set();
  for (const line of read('server.json').split('\n')) {
    if (!line.startsWith('{')) continue;
    const { reason, message } = JSON.parse(line);
    // A file checked for several targets says each of its errors for each.
    if (reason === 'compiler-message' && message.level === 'error') said.add(message.rendered.trimEnd());
  }
  failures.push(...said);
  if (status('server-status') !== '0') failures.push(`the server's complexity: cargo clippy's status ${status('server-status')}`);
}

function android() {
  const BASELINE = 'android/detekt-baseline.xml';
  for (const run of JSON.parse(read('android.sarif')).runs) {
    for (const r of run.results ?? []) {
      const at = r.locations[0].physicalLocation;
      const uri = slash(decodeURIComponent(at.artifactLocation.uri));
      const name = /function (\S+)/.exec(r.message.text)?.[1] ?? `line ${at.region.startLine}`;
      failures.push(`past detekt's baseline (${BASELINE}): ${uri.slice(uri.indexOf('android/'))} ${name}: ${r.message.text}`);
    }
  }
  const s = status('android-status');
  if (!['0', '2'].includes(s)) failures.push(`detekt's status ${s}`);
  const ids = (name) => new Set([...read(name).matchAll(/<ID>([^<]*)<\/ID>/g)].map((m) => m[1]));
  const fresh = ids('android-baseline-fresh.xml');
  for (const id of ids('android-baseline.xml')) {
    if (!fresh.has(id)) failures.push(`no longer found, so out of ${BASELINE}: ${id} (write it again with detekt's --create-baseline)`);
  }
}

server();
android();
if (failures.length) {
  console.error(failures.join('\n'));
  process.exit(1);
}
console.log('complexity: nothing past what Clippy and detekt hold');
