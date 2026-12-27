// The red run's plan (0.20, docs/plans.md: the gate's red run over every commit of a landing's range that names a test, not
// its tip alone, each kind of test by its own runner). Each commit's Red-Test values become a kind and its runner's
// arguments: the gate's own tests and the page's and the desktop app's in Node, the page's browser tests in a real browser,
// Android's unit tests in Gradle by their class, the server's in the Dockerfile's red stage as nextest's arguments. A value of no kind fails the plan, so a test
// the gate cannot run is never taken as proven. The cargo values are built once a tree, judged each from the tree's report.
//
//   node scripts/gate/red.mjs list <repo> <base> <tip>
//       the range's commits the run takes, oldest first, merges aside and what a release tag (v*) holds: a released commit
//       was judged, or not, as it landed (the owner, 2026-12-13); `<commit> <test> <test>...` each (the work's <tests>);
//       exit 1 naming each line meant as a trailer that git does not read as one
//   node scripts/gate/red.mjs work <tests> <repo> <key>
//       <tests>: each line `<commit> <test> <test>...` (git log's trailers); prints the work, a line each, in order:
//         kept <commit> <test>                                       judged green before with this key: not again
//         known <commit> <test> <why>                                not proven red, listed in red-known.txt with its why
//         (before: the commit's parent, or the red it names by its commit, `Red: <id> ("<subject>")`)
//         file <commit> <before> <before tree> <after tree> <kind> <test> [args]   one by its kind's runner, <before> checked out
//         cargo <commit> <before tree> <after tree> <test> <package|->    judged from its trees' reports
//         build <rev> <tree> <nextest's arguments>                    one red-run build, a tree's
//       exit 1 naming each value of no kind
//   node scripts/gate/red.mjs count <work>   how many pairs the work holds and how each is judged, a line for the note
//   node scripts/gate/red.mjs judge <work> <reports> <repo> <key>   each cargo value's verdict, the green ones kept
//   node scripts/gate/red.mjs keep <repo> <before tree> <after tree> <test>   a file kind's green pair kept
//   node scripts/gate/red.mjs lend <tip folder> <older folder>   what the tip's Dockerfile copies and the older tree lacks, lent: a line

import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** One Red-Test value's kind and its runner's arguments, or null where no runner takes it. */
export function kindOf(test) {
  const inNode = [
    ['gate', /^scripts\/gate\/[^/]+\.test\.mjs$/],
    ['page', /^web\/tests\/.+\.test\.ts$/],
    ['browser', /^web\/e2e\/[^/]+\.e2e\.mjs$/],
    ['desktop', /^desktop\/[^/]+\.test\.js$/],
    // A tool's unittest vectors, run as the gate's plan step runs them.
    ['python', /^tools\/[^/]+\/test_[^/]+\.py$/],
  ].find(([, path]) => path.test(test));
  if (inNode) return { kind: inNode[0], args: '' };
  const android = test.match(/^android\/app\/src\/test\/java\/(.+)\.kt$/);
  if (android) return { kind: 'android', args: android[1].replaceAll('/', '.') };
  // The mover is gone (docs/versions/0.20.md); the commits that made it are judged until a release tag holds them.
  // Its tests, in its own workspace (its own Cargo.lock): by their test binary, run by cargo there.
  const mover = test.match(/^tools\/code-shape\/mover\/tests\/([A-Za-z0-9_]+)\.rs$/);
  if (mover) return { kind: 'mover', args: mover[1] };
  // Its unit tests, in a source file's own tests module (the crate root's, main.rs, none): that module's tests in its binary.
  const unit = test.match(/^tools\/code-shape\/mover\/src\/((?:[A-Za-z0-9_]+\/)*[A-Za-z0-9_]+)\.rs$/);
  // The mover's modules and their tests are its library's (src/lib.rs); a crate root (main.rs, lib.rs) is no module.
  if (unit && unit[1] !== 'main' && unit[1] !== 'lib') return { kind: 'mover-unit', args: `--lib ${unit[1].replaceAll('/', '::')}::` };
  const file = selectionOf(test);
  if (file.binary) return { kind: 'cargo', args: `-p ${file.pkg} --test ${file.binary.split('::')[1]}` };
  // A cargo filter: a test's name or path of modules, nothing a shell or a file's path could hold.
  if (/^[A-Za-z0-9_:]+$/.test(test)) return { kind: 'cargo', args: `--workspace ${test}` };
  return null;
}

/** The plan from git log's lines: `{ plan: [{ commit, kind, test, args }], unknown: ['<commit> <test>'] }`. A commit naming
 * no test has no line in the plan. A test's name in double quotes after its file (`Red-Test: <file> "<name>"`) is that
 * file's: the file runs whole, as its runner takes a file; a name with no file before it is of no kind. */
export function planOf(text) {
  const plan = [];
  const unknown = [];
  for (const line of text.split('\n')) {
    const [commit, ...values] = line.trim().match(/"[^"]*"|\S+/g) ?? [];
    let file = false;
    for (const test of commit ? values : []) {
      if (test.startsWith('"') && file) continue;
      const kind = test.startsWith('"') ? null : kindOf(test);
      file = kind !== null;
      // A value named twice in one commit is planned once.
      if (!kind) unknown.push(`${commit} ${test}`);
      else if (!plan.some((p) => p.commit === commit && p.test === test)) plan.push({ commit, kind: kind.kind, test, args: kind.args });
    }
  }
  return { plan, unknown };
}

/** The package a source path is in: server/crates/<dir> is cratarr-<dir>, server/rules (and rules/assign) the rules
 * packages, the rest of server/ (src, tests, benches) the server's; rules-ffi is a workspace of its own: null. */
function packageOfPath(path) {
  const crate = path.match(/^server\/crates\/([^/]+)\//);
  if (crate) return `cratarr-${crate[1]}`;
  if (path.startsWith('server/rules/assign/')) return 'cratarr-assign';
  if (path.startsWith('server/rules/')) return 'cratarr-rules';
  if (/^server\/(src|tests|benches)\//.test(path)) return 'cratarr-server';
  return null;
}

/** The one package the sources holding a test's name are in (paths from a search for `fn <name>`), narrowed, when several
 * are, to the files of the name's modules (`track_intake::tests::x`: a track_intake.rs or a track_intake/ folder); null
 * when none holds it or more than one still does: that name is then looked for in the whole workspace. */
export function packageOf(paths, test = '') {
  const one = (ps) => {
    const packages = new Set(ps.map(packageOfPath));
    return packages.size === 1 && !packages.has(null) ? [...packages][0] : null;
  };
  const modules = test.split('::').slice(0, -1).filter((m) => m !== 'tests');
  if (one(paths) || !modules.length) return one(paths);
  return one(paths.filter((p) => modules.some((m) => p.includes(`/${m}.rs`) || p.includes(`/${m}/`))));
}

/** A cargo value's selection: a test file by its test binary (`<package>::<file>`), a name by the package found for it (null:
 * the whole workspace's), matched as nextest matches a name, by what it contains. */
export function selectionOf(test, pkg = null) {
  const m = test.match(/^server\/((?:crates\/[^/]+|rules\/assign|rules)\/)?tests\/([^/]+)\.rs$/);
  if (m) {
    const owner = packageOfPath(`server/${m[1] ?? ''}src/`);
    if (owner) return { pkg: owner, binary: `${owner}::${m[2]}`, name: null };
  }
  return { pkg, binary: null, name: test };
}

const filterOf = (sel) =>
  sel.binary ? `binary_id(=${sel.binary})` : sel.pkg ? `package(=${sel.pkg})&test(~${sel.name})` : `test(~${sel.name})`;

/** One build a tree (the dev cycle's audit, theme 2): every cargo value's trees before and after it, each built once, with
 * the packages to compile and nextest's filters (one `-E` each, which nextest joins) of every value that tree serves. A tree
 * is a commit's after and the next one's before, so a range of n commits builds n + 1 trees, not two per value. Values are
 * `{ commit, before: { rev, tree }, after: { rev, tree }, sel }`; a build `{ rev, tree, args }`, in order of first use. */
export function buildsOf(values) {
  const byTree = new Map();
  const use = (side, sel) => {
    if (!byTree.has(side.tree)) byTree.set(side.tree, { rev: side.rev, tree: side.tree, sels: [] });
    byTree.get(side.tree).sels.push(sel);
  };
  for (const v of values) {
    use(v.before, v.sel);
    use(v.after, v.sel);
  }
  return [...byTree.values()].map(({ rev, tree, sels }) => {
    const packages = sels.some((s) => !s.pkg) ? ['--workspace'] : [...new Set(sels.map((s) => s.pkg))].sort().flatMap((p) => ['-p', p]);
    const filters = [...new Set(sels.map(filterOf))].flatMap((f) => ['-E', f]);
    return { rev, tree, args: [...packages, ...filters].join(' ') };
  });
}

const unescape = (s) => s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, '&');

/** A nextest JUnit report's tests: `{ binary, name, failed, panicked }` each, its binary its suite's name. Failed: a failure,
 * or a flaky one (it failed a try; the ci profile never takes that as a pass); by a panic when its text says "panicked at". */
export function casesOf(xml) {
  const cases = [];
  for (const suite of xml.matchAll(/<testsuite\s[^>]*?name="([^"]*)"[^>]*>([\s\S]*?)<\/testsuite>/g)) {
    for (const c of suite[2].matchAll(/<testcase\s[^>]*?name="([^"]*)"[^>]*?(?:\/>|>([\s\S]*?)<\/testcase>)/g)) {
      const body = c[2] ?? '';
      if (/<skipped/.test(body)) continue;
      const failed = /<(failure|flakyFailure|error)\b/.test(body);
      cases.push({ binary: unescape(suite[1]), name: unescape(c[1]), failed, panicked: failed && /panicked at/.test(body) });
    }
  }
  return cases;
}

const matches = (sel, c) =>
  sel.binary ? c.binary === sel.binary : (!sel.pkg || c.binary === sel.pkg || c.binary.startsWith(`${sel.pkg}::`)) && c.name.includes(sel.name);

/** A cargo value's verdict from its trees' reports (null: that tree did not build): before, at least one of its tests fails
 * by a panic; after, at least one runs and none fails. */
export function verdictOf(sel, before, after) {
  if (!before) return { ok: false, why: 'not a red: it does not build without the change' };
  const b = before.filter((c) => matches(sel, c));
  if (!b.length) return { ok: false, why: 'not a red: no test by that name without the change' };
  if (!b.some((c) => c.panicked)) {
    return { ok: false, why: b.some((c) => c.failed) ? 'not a red: it failed, but by no panic' : 'not a red: it passes without the change' };
  }
  if (!after) return { ok: false, why: 'not green: it does not build with the change' };
  const a = after.filter((c) => matches(sel, c));
  if (!a.length) return { ok: false, why: 'not green: no test by that name with the change' };
  if (a.some((c) => c.failed)) return { ok: false, why: 'not green: it fails with the change' };
  return { ok: true, why: 'red before, green after' };
}

// Judged pairs are kept (the dev cycle's audit, theme 2): a green verdict is a line `red <before tree> <key> <test>` in the
// note of the after tree (refs/notes/gate-red), the key the Dockerfile's blob for a cargo value (its red stage built both)
// and `-` for the others; a pair with that line is not judged again. Trees, not commits: a message rewritten keeps them.
const git = (repo, ...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
const tryGit = (repo, ...args) => {
  try {
    return git(repo, ...args);
  } catch {
    return '';
  }
};
const keptLine = (beforeTree, key, test) => `red ${beforeTree} ${key} ${test}`;

/** The revision a commit's tests are red at: the red it names by its commit (a `Red:` value's first word, at least 12 hex
 * characters of its id, the kernel's `Fixes:` form), else its parent's. `reds`: its `Red:` trailers' values. */
export function beforeOf(commit, reds = []) {
  const named = reds.map((r) => r.trim().split(/\s+/)[0]).find((sha) => /^[0-9a-f]{12,40}$/i.test(sha));
  return named ?? `${commit}^`;
}

/** The range's commits the red run takes (`list`), oldest first, merges aside and what a release tag holds: a line each,
 * `<commit> <test> <test>...`, its Red-Test values. */
export const listed = (repo, base, tip) =>
  git(repo, 'log', '--no-merges', '--reverse', '--format=%H %(trailers:key=Red-Test,valueonly,separator=%x20)', `${base}..${tip}`, '--not', '--tags=v*');

/** A line meant as a trailer, by its form: `Red:` alone also begins a sentence, so it counts only before a commit's id. */
const MEANT = /^(?:(?:Red-Test|No-Red|No-Note):.*|Red: [0-9a-f]{8,40}\b.*)$/;

/** The range's lines meant as trailers that git does not read as one (`list`), each `<commit> <line>`: git reads them in a
 * message's last paragraph alone, so a blank line after them hides them, and the red step had nothing to check. */
export function unread(repo, base, tip) {
  const log = git(repo, 'log', '--no-merges', '--reverse', '--format=%H%x00%b%x00%(trailers:only,unfold)%x1e', `${base}..${tip}`, '--not', '--tags=v*');
  return log.split('\x1e').filter((c) => c.trim()).flatMap((c) => {
    const [commit, body, trailers] = c.trim().split('\0');
    const read = trailers.split('\n').map((l) => l.trim());
    return body.split('\n').map((l) => l.trim()).filter((l) => MEANT.test(l) && !read.includes(l)).map((l) => `${commit.slice(0, 12)} ${l}`);
  });
}

/** What the red step says of its work: how many pairs, and how each was judged. */
export function countOf(work) {
  const of = (...whats) => work.split('\n').filter((l) => whats.includes(l.split(' ')[0])).length;
  const parts = [[of('file', 'cargo'), 'checked now'], [of('kept'), 'judged green before'], [of('known'), 'known not proven red']];
  const all = parts.reduce((sum, [n]) => sum + n, 0);
  if (!all) return 'NO pair checked: no commit of the range names a test';
  return `${all} pair${all === 1 ? '' : 's'}: ${parts.filter(([n]) => n).map(([n, how]) => `${n} ${how}`).join(', ')}`;
}

/** The pairs known not to be proven red (red-known.txt): `<commit> <test> <why>` a line, `#` lines and blank ones aside.
 * A map from `<commit> <test>` to its why. */
export function knownOf(text) {
  const known = new Map();
  for (const line of text.split('\n')) {
    const m = line.match(/^([0-9a-f]{40}) (\S+) (.+)$/);
    if (m) known.set(`${m[1]} ${m[2]}`, m[3]);
  }
  return known;
}

/** The work lines for a plan (see the head of this file), with git's answers from the repository. */
function work(plan, repo, key) {
  const lines = [];
  const cargo = [];
  const known = knownOf(existsSync('scripts/gate/red-known.txt') ? readFileSync('scripts/gate/red-known.txt', 'utf8') : '');
  for (const p of plan) {
    const why = known.get(`${git(repo, 'rev-parse', p.commit).trim()} ${p.test}`);
    if (why) {
      lines.push(`known ${p.commit} ${p.test} ${why}`);
      continue;
    }
    const tree = (rev) => git(repo, 'rev-parse', `${rev}^{tree}`).trim();
    const reds = tryGit(repo, 'log', '-1', '--format=%(trailers:key=Red,valueonly,separator=%x0a)', p.commit).split('\n').filter(Boolean);
    const from = beforeOf(p.commit, reds);
    const before = { rev: git(repo, 'rev-parse', from).trim(), tree: tree(from) };
    const after = { rev: p.commit, tree: tree(p.commit) };
    const k = p.kind === 'cargo' ? key : '-';
    if (tryGit(repo, 'notes', '--ref=gate-red', 'show', after.tree).split('\n').includes(keptLine(before.tree, k, p.test))) {
      lines.push(`kept ${p.commit} ${p.test}`);
    } else if (p.kind !== 'cargo') {
      lines.push(['file', p.commit, before.rev, before.tree, after.tree, p.kind, p.test, p.args].filter(Boolean).join(' '));
    } else {
      let sel = selectionOf(p.test);
      if (!sel.binary) {
        // The test's name scoped to its package: the sources at the commit defining a function of its last part.
        const fn = p.test.split('::').pop();
        const hits = tryGit(repo, 'grep', '-l', '-E', `fn[[:space:]]+${fn}[[:space:]]*[(<]`, p.commit, '--', 'server')
          .split('\n')
          .filter(Boolean)
          .map((h) => h.slice(h.indexOf(':') + 1));
        sel = selectionOf(p.test, packageOf(hits, p.test));
      }
      cargo.push({ commit: p.commit, before, after, sel });
      lines.push(`cargo ${p.commit} ${before.tree} ${after.tree} ${p.test} ${sel.pkg ?? '-'}`);
    }
  }
  for (const b of buildsOf(cargo)) lines.push(`build ${b.rev} ${b.tree} ${b.args}`);
  return lines;
}

/** The cargo values' verdicts from the builds' reports (`<dir>/<tree>/junit.xml`; none: that tree did not build), each
 * green one kept. True when every one is green. */
function judge(workText, dir, repo, key) {
  const reports = new Map();
  const report = (tree) => {
    if (!reports.has(tree)) {
      const path = `${dir}/${tree}/junit.xml`;
      reports.set(tree, existsSync(path) ? casesOf(readFileSync(path, 'utf8')) : null);
    }
    return reports.get(tree);
  };
  let green = true;
  for (const line of workText.split('\n')) {
    const [what, commit, beforeTree, afterTree, test, pkg] = line.split(' ');
    if (what !== 'cargo') continue;
    const v = verdictOf(selectionOf(test, pkg === '-' ? null : pkg), report(beforeTree), report(afterTree));
    console.log(`red: ${commit} ${test}: ${v.why}`);
    if (v.ok) git(repo, 'notes', '--ref=gate-red', 'append', '-m', keptLine(beforeTree, key, test), afterTree);
    else green = false;
  }
  return green;
}

/** The files and folders a Dockerfile copies out of its context, by their paths; wildcards aside, which may match nothing. */
const copiedOf = (dockerfile) =>
  dockerfile
    .replace(/\\\r?\n/g, ' ')
    .split('\n')
    .filter((l) => /^COPY\s/.test(l) && !l.includes(' --from='))
    .flatMap((l) => l.trim().split(/\s+/).slice(1, -1))
    .filter((p) => !p.startsWith('--') && !p.includes('*'));

/** What the Dockerfile of the checkout `tip` copies and the `older` one lacks, put there from `tip`: a red run builds every tree
 * with the tip's Dockerfile, which copies what a later commit brought. No test of the older tree knows of it. Its paths. */
export function lend(tip, older) {
  const lacking = copiedOf(readFileSync(join(tip, 'Dockerfile'), 'utf8')).filter((p) => existsSync(join(tip, p)) && !existsSync(join(older, p)));
  const lent = [...new Set(lacking)];
  for (const p of lent) cpSync(join(tip, p), join(older, p), { recursive: true });
  return lent;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [mode, ...args] = process.argv.slice(2);
  if (mode === 'list') {
    const [repo, base, tip] = args;
    const hidden = unread(repo, base, tip);
    for (const h of hidden) console.error(`git reads no trailer in ${h.replace(' ', ': ')} (its last paragraph must hold it, no blank line after)`);
    if (hidden.length) process.exit(1);
    process.stdout.write(listed(repo, base, tip));
  } else if (mode === 'work') {
    const [file, repo, key] = args;
    const { plan, unknown } = planOf(readFileSync(file, 'utf8'));
    for (const u of unknown) console.error(`not a test kind the red run knows: ${u}`);
    if (unknown.length) process.exit(1);
    for (const l of work(plan, repo, key)) console.log(l);
  } else if (mode === 'judge') {
    const [file, dir, repo, key] = args;
    process.exitCode = judge(readFileSync(file, 'utf8'), dir, repo, key) ? 0 : 1;
  } else if (mode === 'count') {
    console.log(countOf(readFileSync(args[0], 'utf8')));
  } else if (mode === 'keep') {
    // A file kind's green pair, kept by the gate after its runner judged it.
    const [repo, beforeTree, afterTree, test] = args;
    git(repo, 'notes', '--ref=gate-red', 'append', '-m', keptLine(beforeTree, '-', test), afterTree);
  } else if (mode === 'lend') {
    console.log(lend(args[0], args[1]).join(' '));
  } else {
    console.error('usage: red.mjs list <repo> <base> <tip> | work <tests> <repo> <key> | count <work> | judge <work> <reports> <repo> <key> | keep <repo> <before tree> <after tree> <test> | lend <tip folder> <older folder>');
    process.exitCode = 2;
  }
}
