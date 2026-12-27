# Releasing

For maintainers. How a version is made; where and how a maintainer runs it is their own.

## Branches

- `trunk` holds the next version's work.
- When a version's scope is settled, `release/X.Y` is cut from `trunk`. From then on, that version's fixes land on
  the release branch and are merged forward into `trunk`; new work stays on `trunk`.

## A preview

1. The version everywhere: `scripts/version.sh X.Y.Z-preview.N` (`--check` says whether every copy agrees).
2. Everything in [CONTRIBUTING.md](CONTRIBUTING.md#before-a-change-goes-in) passes, the end-to-end suite included:
   `docker build --target e2e .` ([0093](docs/decisions/0093-test-and-development-data.md)). A preview is built only
   once it passes, and a change to how files are written reaches one only after it was proved there.
3. The image: `docker build -t cratarr:X.Y.Z-preview.N .` on the release branch.
4. Tried before it reaches anyone's library: on an instance that is nobody's production, with a copy of real data,
   its music read-only and its outside services (scrobbling, downloads, other servers) switched off.

## A release

1. What changed, for people: `docs/whats-new-X.Y.md`, from the decisions and plans it closes.
2. The version: `scripts/version.sh X.Y.Z` (plain X.Y.Z; a fix after it is the next patch).
3. The checks of a preview, again, and the gate's release tier: `scripts/gate.sh release`, the image saying the version and
   the upgrade rehearsed on a copy of real data, its personal data replaced (`GATE_REHEARSAL_COPY`, a folder
   `node scripts/gate/scrub.mjs <data folder> <new folder>` made outside any repository). That rehearsal has no music
   folders and says so in its last line; the whole proof is one on a full copy with the music mounted read only
   (`GATE_REHEARSAL_MUSIC`), opened once by the version production runs before the count (`GATE_REHEARSAL_OUTGOING`).
   A start clears rows past their time, and that start takes them first, printed by table. A row that passes its time only
   after it can still be called lost; judge it by these: diagnostics' events 14 days after they were last seen; the change
   log, plays and scrobbles seen, kept answers, deleted playlists and their operations 30 days; a session 90 days unused or
   400 days old, at a sign-in. The daily pass that lets go of records, artists and labels nothing keeps comes ten minutes
   after a start: the rehearsal never reaches it and says nothing about it.
   `GATE_BASE` names the last landing that was proven: each landing judged the commits of its own range, so the cut judges
   those after it (the owner, 2026-12-25). A cut whose base is the release before would judge all of them again.
   The tier's last step measures the image's memory and speed under fixed loads (`scripts/gate.sh steps memory` alone;
   Linux, two to four hours with nothing else on the machine) beside the last release's and the first of the series'. A
   finding is a rise to be explained or accepted, never a red step.
4. The release on GitHub's `main` as one commit, the tag `vX.Y.Z` on that commit, and the image built from it. Only
   that commit and that tag are pushed, the tag by its name, never with `git push --tags`, and never a tag on `trunk` or
   a release branch: everything a tag reaches is published, the whole development history with it, and a pushed
   history cannot be taken back. Before the push, GitHub's own steps (both `scripts/gate.sh` commands in `.github/workflows/ci.yml`) are run on a
   fresh clone of that one commit, with no history and none of the machine's settings: what GitHub will see.
5. The release the next one's memory is held to: `last` in `scripts/gate/memory.json`, its version, its commit and the
   day. The `anchor` beside it stays the series' first release and moves only when the owner accepts a rise.
