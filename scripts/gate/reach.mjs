// Steps by reach (0.20, docs/plans.md "The gate by steps"): one pure map from a diff's changed paths to the test steps they
// can reach, which the gate proposes and the one running it may widen, never narrow (a tier is proven by the steps it
// requires, scripts/gate/tiers.mjs, whatever was run). The quick checks of the whole
// repository (ALWAYS) run in every tier whatever changed (the owner, by question); the map picks among the test steps
// (REACHED) alone. A path the map does not know reaches every test step: a new folder is never proven by less.

/** The quick checks of the whole repository, run whatever changed. */
export const ALWAYS = ['versions', 'privacy', 'plan', 'complexity', 'ratchet', 'warnings', 'knip', 'clones', 'callers', 'asserts'];

/** The test steps a diff can reach, in the gate's order. */
export const REACHED = ['deny', 'generated', 'page', 'desktop', 'android', 'pure', 'server-tests', 'image', 'browser', 'edits', 'mutants'];

/** The steps a landing runs only where its diff reaches them (0.20's tiers and gaps; the owner, by question): the
 * dependencies' check where the lock or its rules change, the one-line edits timed where a crate's manifest changes or a
 * file moves between crates. Both also run weekly (tiers.mjs's SCHEDULED). And the mutants in the diff of the pure core's
 * sources (the owner, 2026-12-12: a landing's own, no weekly pass), where the rules' or the domain's code changes. */
export const TRIGGERED = ['deny', 'edits', 'mutants'];

/** The server's: its types generate the page's, its tests are the pure core's and the rest; the browser suite runs on the
 * image built from it, and the desktop's health pin reads its answers (shared/answers; the audit of 2026-12-10, I5). */
const SERVER = ['generated', 'desktop', 'pure', 'server-tests', 'browser'];
/** The rules crate's steps: the page and Android run its rules (WASM, UniFFI), the bridge is generated from it, the server
 * is built on it. */
const RULES = ['page', 'android', ...SERVER];

/** Each place, first match wins: a test of the path, and the steps it reaches. Docs, the always-run checks' own files and
 * lists (the page's owner map and import list among them), the code-shape and image-memory tools (their tests run in the plan
 * step) and the ignore list reach none; the image and the toolchain reach every test step. */
const PLACES = [
  [(p) => /^docs\/whats-new-[^/]*\.md$/.test(p), SERVER],
  [(p) => p.endsWith('.md') || p.startsWith('docs/'), []],
  [(p) => p.startsWith('scripts/gate/') || p.startsWith('scripts/hooks/') || ['complexity.txt', 'plan-known.txt', 'page-owners.txt', 'page-imports.txt', 'warnings.txt', 'knip.txt', 'clones.txt', 'test-asserts.txt'].includes(p), []],
  [(p) => p.startsWith('tools/code-shape/') || p.startsWith('tools/image-memory/') || p === '.gitignore', []],
  [(p) => p.startsWith('server/rules/') || p.startsWith('shared/'), RULES],
  [(p) => p.startsWith('server/'), SERVER],
  [(p) => p === 'web/scripts/house.cjs' || p === 'web/scripts/check-no-house.mjs', ['page', 'desktop', 'browser']],
  [(p) => p.startsWith('web/'), ['page', 'browser']],
  [(p) => p.startsWith('desktop/'), ['desktop']],
  [(p) => p.startsWith('android/'), ['android']],
  [(p) => p === 'Dockerfile' || p === 'rust-toolchain.toml', REACHED],
];

/** What the server tests read beside the server (the Dockerfile's proof stage copies each; reach.test.mjs holds the two
 * in step), reaching them whatever its place: the audit of 2026-12-10 (I6). What the generated step makes reaches it too. */
const GENERATED = ['web/src/lib/generated/', 'android/app/src/main/java/app/cratarr/rules/cratarr_rules_ffi.kt'];
const READ = [
  'web/tests/fixtures/', 'web/src/', 'web/eslint.config.js', 'web/eslint-suppressions.json', 'web/e2e/contract.check.mjs',
  'android/detekt.yml', 'android/detekt-baseline.xml', 'android/app/src/main/', 'scripts/server-tests.sh', 'scripts/gate.sh',
  'scripts/gate/', 'scripts/release-sums.sh',
  'scripts/browser-e2e.sh', 'scripts/generated.sh', '.github/workflows/release.yml', '.github/workflows/ci.yml',
  'complexity.txt', 'CONTRIBUTING.md', 'crate-edges.txt', 'docs/reference/spec/server.md',
];
const under = (path, list) => list.some((p) => (p.endsWith('/') ? path.startsWith(p) : path === p));

/** The test steps one path can reach: its place's (an unknown one, every test step), its triggers' and the server tests'
 * where they read it. */
function atPath(path) {
  const place = PLACES.find(([is]) => is(path));
  const read = under(path, READ) ? ['server-tests'] : [];
  const made = under(path, GENERATED) ? ['generated', 'server-tests'] : [];
  return [...(place ? place[1] : REACHED), ...triggered(path), ...read, ...made];
}

/** The test steps one change can reach: a move both its paths', and the edits timed when it crosses from one crate to
 * another. */
function one(change) {
  if (typeof change === 'string') return atPath(change);
  const from = crateOf(change.from);
  const to = crateOf(change.to);
  const crosses = from !== null && to !== null && from !== to;
  return [...atPath(change.from), ...atPath(change.to), ...(crosses ? ['edits'] : [])];
}

/** A diff's changes from `git diff --name-status -M`'s lines: a path, or `{ from, to }` for a file moved. A line with no tab
 * (the gate's "(no base)") is a path as it stands. */
export function changesOf(lines) {
  return lines.flatMap((line) => {
    if (!line) return [];
    const parts = line.split('\t');
    if (parts.length === 1) return [line];
    if (parts[0].startsWith('R') && parts.length === 3) return [{ from: parts[1], to: parts[2] }];
    return [parts[parts.length - 1]];
  });
}

/** The server's package a path is in (`crates/<name>`, `rules`, `rules-ffi`, the server's own for its src and tests), or
 * null outside the server. */
function crateOf(path) {
  const m = path.match(/^server\/(crates\/[^/]+|[^/]+)\//);
  if (!m) return null;
  return ['src', 'tests', 'benches'].includes(m[1]) ? 'server' : m[1];
}

/** The triggered steps a path reaches beside its place's: the dependencies' check from the lock or its rules, the edits
 * timed from a manifest. */
function triggered(path) {
  if (!path.startsWith('server/')) return [];
  if (path.endsWith('/Cargo.lock') || path === 'server/deny.toml') return ['deny'];
  if (path.endsWith('/Cargo.toml')) return ['edits'];
  if (path.startsWith('server/rules/src/') || path.startsWith('server/crates/domain/src/')) return ['mutants'];
  return [];
}

/** The test steps `paths` (repository-relative, forward slashes; a move as `{ from, to }`) can reach, in REACHED's order. */
export function reach(paths) {
  const hit = new Set(paths.flatMap(one));
  return REACHED.filter((step) => hit.has(step));
}
