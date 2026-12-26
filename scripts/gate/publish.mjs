// A release published to GitHub (the owner, 2026-12-14, by question). GitHub's main is the public line: one snapshot
// commit a release, its tree the version tag's (what production runs), a fast-forward of GitHub's main, and the tag by its
// name on it, never `--tags`; the development history stays here. A release goes out only with its tree proven for the
// release tier, read from the gate's notes (`gate.sh proven release`, GATE_BASE as its proof ran), nothing run again; the
// pre-push hook checks what it publishes by names. Each push still needs the owner's word.
//
//   node scripts/gate/publish.mjs <vX.Y.Z> [--trailers <file>] [--dry-run]
//
// --trailers: lines added to the snapshot's message after a blank line (the attribution); --dry-run: the plan, no push.
import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** A version tag's three numbers, or null for any other name. */
function versionOf(tag) {
  const m = /^v(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return m ? m.slice(1).map(Number) : null;
}

/** Whether version `a` is above `b`, number by number. */
function above(a, b) {
  const i = a.findIndex((n, k) => n !== b[k]);
  return i !== -1 && a[i] > b[i];
}

/** What publishing `tag` does: `{ make, at, refs }` (a snapshot to make on `make.parent`, or the commit `at` that already
 * carries its tree; the remote refs pushed to it), `{ done }` where GitHub has it already, or `{ refuse }` saying why.
 * `main`: GitHub's main `{ sha, tree }` or null; `remoteTags`: GitHub's tags, name to commit. */
export function planOf({ tag, tagTree, main, remoteTags, proven }) {
  const version = versionOf(tag);
  if (!version) return { refuse: `${tag} is not a version's tag (vX.Y.Z)` };
  if (!main) return { refuse: 'GitHub has no main: a release is a fast-forward of it' };
  if (remoteTags.has(tag)) {
    return remoteTags.get(tag) === main.sha && main.tree === tagTree
      ? { done: `${tag} is already published, on main` }
      : { refuse: `${tag} is on GitHub at another commit` };
  }
  const latest = [...remoteTags.keys()]
    .map((name) => ({ name, version: versionOf(name) }))
    .filter((t) => t.version)
    .reduce((best, t) => (!best || above(t.version, best.version) ? t : best), null);
  if (latest && !above(version, latest.version)) return { refuse: `${tag} is not above ${latest.name}, published` };
  if (!proven) return { refuse: `${tag}'s tree is not proven for the release tier (gate.sh proven release ${tag})` };
  if (main.tree === tagTree) return { make: null, at: main.sha, refs: [`refs/tags/${tag}`] };
  return { make: { parent: main.sha, tree: tagTree, message: `Cratarr ${version.join('.')}` }, at: null, refs: ['refs/heads/main', `refs/tags/${tag}`] };
}

/** git's output, trimmed. */
function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8' }).trim();
}

/** GitHub's tags as ls-remote lists them, name to commit (an annotated tag's peeled line wins). */
function remoteTagsOf(text) {
  const tags = new Map();
  for (const line of text.split('\n').filter(Boolean)) {
    const [sha, ref] = line.split('\t');
    const name = ref.replace(/^refs\/tags\//, '');
    if (name.endsWith('^{}')) tags.set(name.slice(0, -3), sha);
    else if (!tags.has(name)) tags.set(name, sha);
  }
  return tags;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const args = process.argv.slice(2);
  const tag = args[0];
  const dry = args.includes('--dry-run');
  const at = args.indexOf('--trailers');
  const trailers = at === -1 ? '' : readFileSync(args[at + 1], 'utf8').trim();
  if (!tag || tag.startsWith('-')) {
    console.error('publish.mjs <vX.Y.Z> [--trailers <file>] [--dry-run]');
    process.exit(2);
  }
  git('fetch', '-q', 'origin', '+refs/heads/main:refs/remotes/origin/main');
  const main = { sha: git('rev-parse', 'origin/main'), tree: git('rev-parse', 'origin/main^{tree}') };
  const remoteTags = remoteTagsOf(git('ls-remote', '--tags', 'origin'));
  const tagTree = git('rev-parse', '--verify', `${tag}^{tree}`);
  const proof = spawnSync('sh', ['scripts/gate.sh', 'proven', 'release', tag], { encoding: 'utf8' });
  process.stderr.write(proof.stdout + proof.stderr);
  const plan = planOf({ tag, tagTree, main, remoteTags, proven: proof.status === 0 });
  if (plan.refuse) {
    console.error(`publish: refused: ${plan.refuse}`);
    process.exit(1);
  }
  if (plan.done) {
    console.log(`publish: ${plan.done}`);
    process.exit(0);
  }
  const snapshot = plan.make
    ? execFileSync('git', ['commit-tree', plan.make.tree, '-p', plan.make.parent], {
        encoding: 'utf8',
        input: trailers ? `${plan.make.message}\n\n${trailers}\n` : `${plan.make.message}\n`,
      }).trim()
    : plan.at;
  const specs = plan.refs.map((ref) => `${snapshot}:${ref}`);
  console.log(`publish: ${tag} as ${snapshot}${plan.make ? ` (new, on ${plan.make.parent})` : ' (on main already)'}: ${specs.join(' ')}`);
  if (dry) process.exit(0);
  // The pre-push hook checks what this publishes; its refusal is this command's.
  const push = spawnSync('git', ['push', 'origin', ...specs], { stdio: 'inherit' });
  process.exit(push.status ?? 1);
}
