# Plans

Big ideas that are not decided and not being built. Each entry gives what it is, why it waits, and the catches known so
far. A plan that is taken up becomes a decision in [decisions](decisions) first, and its entry here points to it.

Most of these wait for the same reason. Cratarr is a **thin client**: the server holds the library, the queues (0033)
and the pages, and the app shows the server's pages, with a native player under them (0031). The app keeps tracks for
offline play (0038), but it only knows what the server tells it. Each plan below asks the phone, or a car, to know
something the server doesn't.

## The runway

What comes next: the one place it is written ([0112](decisions/0112-how-the-runway-is-planned.md) sets how). Only the current
version and the next two carry numbers; each has a file of its own in [versions](versions) holding its detail, and is listed
here one item to a line, with a rough size (S, M, L). After them, themes in rough order, numbered when they move up. A version
has one theme; an item enters it only when it serves that theme. Self-contained page or app items (no server change, nothing
needed from an unreleased version, no other half waiting) ride point releases between versions instead, from the live
release branch (now 0.19's), each landed on trunk too; a new item is checked against this as it is placed. The why lives in
[decisions](decisions) and the scenarios; what each release changed is in its What's new; history is in git.

**Shipped:** 0.18.0 to 0.18.12 ([versions/0.18](versions/0.18.md)); 0.19.0 to 0.19.10 ([versions/0.19](versions/0.19.md)); production runs 0.19.10.

**Due, in no version:** AudioMuse installed again ("after 0.19 ships"), its import keeping each track's analysis (no feature of 0.19's).
Before the Android app is given to anyone outside the house, its licence ([0029](decisions/0029-agpl-licence.md), amended
2026-12-25): what is left of Jellyfin's code written anew, the build files, manifest and resources read for more of it, then the
app AGPL-3.0-or-later. M.

### Now: 0.20, the move ([versions/0.20](versions/0.20.md))

Theme: each piece of code with its owner, the server's and the page's, and the tools that prove it; no behaviour change
beyond what the moves need. Each item's detail, its rulings and who took it are in [versions/0.20](versions/0.20.md), under
the same name. 0.20.0 is what landed on 2026-12-25; the clean-up after it is 0.20.1's (the owner, the same day).

- The moves by machine, in a single step ([0114](decisions/0114-proof-as-code.md) point 3). M. Landed: B0 2026-12-19, B1a 2026-12-24, B1b 2026-12-25.
- The code moved to its owners by meaning, a flat crate graph, the page's lib by owner ([0115](decisions/0115-owners-by-meaning-calls-point-down.md)). L.
- Privacy checked as code. S.
- The gate by steps. M.
- The gate after the week of 2026-12-15: nothing lands untested, every proof whole, a move keeps every list. S each.
- The gate's tiers and gaps, and the guards that never ran. M.
- Proof as code, its second part: mutation testing, the untested routes ([0114](decisions/0114-proof-as-code.md)). S.
- Tests that test. S each.
- Three more gate lines: knip, duplicated code, the server's warnings. S each.
- Every machine's environment checked as code. S.
- The repository audit's findings. M.
- The dev cycle's audit. S each, the red step M.
- Bugs registered, as issues on this repository. S.
- Flakes tracked, speed held, and slow found by measuring. S.
- Complexity by the tools' own rules ([0117](decisions/0117-complexity-by-the-tools-own-rules.md)). M.
- Coverage as a map, not a gate. S. Built; what starts it, and who reads it, is open.
- The near-copies the move makes alike. S.
- The pure rules whose wiring is 0.21's. S each. Landed.

0.20.x, on the moved code (the owner, 2026-12-11, by question), each red first; the fixes placed in 0.20.1 and 0.20.2 are
under *For a point release*, below:

- The clean-up on the moved code, in 0.20.1. L, most of it built.
- The gate's rest, beside 0.20.1 and 0.20.2. S each, cargo-hack M.
- Heavy work behind a wall, right after 0.20.2. L.
- Credits, one list, and Discover's cards read one way (CRD-5, CARD-1 to CARD-6). M.
- Back, one place at a time (APP-6), in 0.20.1. S. Written.
- A page catches up when its live channel opens. S.
- Outside players' screens: which player, the account's hearts, `--open`. S each.
- Adding never interrupts, Keep and Replace on a playing record without a gap with it (CPY-8). M, in parts.
- A crate's panel as the Library (CRT-5). M.

### Next: 0.21, data and state: one owner, one home on disk ([versions/0.21](versions/0.21.md))

Theme: what is kept, kept once, by its one owner, on one migration framework; no behaviour change beyond the listed.

The data's North Star (the owner, 2026-12-07; it pairs with the Filter's, under the point releases): **one resolver per fact.**
Evidence is what was read or answered (the files' tags as scanned, each service's answers as they came); only that fact's
resolver reads it, and it writes one owned value with how it came about. Every copy (the served index, the filter's facts,
the device index, search, the crates' selections, radio) is built from owned values only: a copy never parses tags or reads
saved answers. Every display (the Library, record, artist and label pages, cards, search, now playing, Home Assistant,
exports) shows the owned fact; only an evidence view (a sources view, a Bandcamp page as that page, later the tag editor)
shows evidence, and says so. Reads never touch files; what is not yet resolved shows as being read. Pinned by tests: the
same record through every copy equals the owned value; no copy reads an evidence table (a source test, as
`no_switch_table_outside_lists_rs`). The audit of 2026-12-07 (b84a454ba): year, types, credits and words one route each;
label names, BPM, Added and the facts' artist list two; album title and artist, plays, rating, hearts, covers, MusicBrainz
ids and composers not yet checked. Placed: BPM, label names and covers in 0.21's steps below; 0.22's cross-references.

- The names on the wire, first (0.20's B2 until the owner moved it, 2026-12-19, by question): the routes, the JSON fields
  and the MCP server's tool names that say album renamed record by the table, with the page and the apps, its oracle the
  API contract differing by the table exactly. M.
- Home Assistant's contract, before those renames (the owner, 2026-12-22, by question): every route and JSON field Home
  Assistant relies on (cratarr-ha, its rest commands and scripts) written into
  [the Home Assistant spec](reference/spec/home-assistant.md), the HA session's earlier list folded in, and pinned by a
  server test, so a change fails a test instead of HA. The renames change cratarr-ha and HA's config in the same release.
  HA reads through the native API alone, with its key: Subsonic stays the adapter for outside apps. A record's library is
  its copies' (`copies[].library`, the libraries' kinds from `/api/libraries`), never a path's prefix or a library's
  number assumed. S.
- What plays, one value whatever its source (the owner, 2026-12-22: "this should be totally abstract at this level"; a
  Bandcamp track autoplay played reached the player's view with its library ids empty, its album's cover route 404, and
  every client branching by source to find a cover): the player's view names what plays by its record, its track and one
  cover, each an id the record and track routes take and a cover from the one picker, never a source to branch on; a track
  played from a page not yet a record opens its record (a job, as Discover's Open), its length among the facts (a phone's
  paused player was seen with none, 2026-12-22), so the record's own facts, its credit
  by the one rule and the Bandcamp artist's lookup among them, are what every screen shows. The library-only top-level ids
  and the page's source-branching cover rule retire with it. Red first: a library track and a Bandcamp track give the same
  shape, every field set, and each id and cover answers through its route. Meanwhile cratarr-ha reads the queue entry's
  source and id and the any-source cover route (the owner, the same day, by question). Seen there a day later: a Bandcamp
  track that isn't in the library plays with its cover and its place, and no title, artist or album, for the player's view
  is filled from the catalogue alone; its red with the others. M.
- Also 0.21's, detailed in [versions/0.21](versions/0.21.md)'s first block and named here so the runway lists them (2026-12-07):
  production observability's objectives (its error-path log line already in 0.19), widened with each route's total time and a
  profile per release on staging (the owner, 2026-12-23); T1/G0 with K4/K5; G4's rest (Clock,
  Hooks, TEST_STATE gone, with no process-wide globals).
- The data's North Star in 0.21 (with J and SE2's second part, [versions/0.21](versions/0.21.md)): the served index and the
  filter's facts stop resolving (titles, credits, years, BPM, Added, key, label names); their resolution moves to the owners
  in the same step that makes them job-built copies, so each table is touched once ([0113](decisions/0113-code-then-data-then-identity.md)).
  Added one conclusion (a media server's date an answer); the copy-agrees and no-evidence-read tests; LBL-2 and APP-2's
  server chips read `record_labels`. Two refinements, as master data management does it (the owner, 2026-12-07): resolution
  per entity with a rule per field (one resolver per entity kind, record, artist, label: one pass, not one a fact); and the
  evidence kept unchanged, each owned value stamped with its rule's version, so a changed rule re-resolves from the kept
  evidence (no file re-read, no service asked again) and a value an older rule made can be named.

- Derived library data built by jobs, kept in tables with what it was built from; the served index (library.sqlite) the first,
  its copied columns joined or stamped; the device and own index, insights, Home, the crates' selections, then radio and
  similarity onto it (0.19's second half until 2026-12-04; the owner 2026-12-05). Among the first, the reads a request
  makes over the whole catalogue (file facts, holdings, known issues: each over a second with the catalogue held, on
  production 2026-12-06, every other request waiting behind it; the owner, 2026-12-06). A small change rebuilds only what
  it touches: on 0.19.0's first start in production (2026-12-08) the work titles (a few movement names) set off a second
  whole library build two minutes after the first, and the whole-library reads waited behind it for about 4 minutes (the
  filter, the crates' list, a genre's crate: 240 s on the turn; the owner, 2026-12-08). L.
- Answers apart from conclusions: what each outside service said in `outside`'s tables under its own ids, Cratarr's
  conclusions in their domain crates, mixed tables split, each owner's code moved into its crate below the store with the
  tables it touches, and every file opened through one checked path, so a raw connection's reads and open-time writes are
  checked too (0.19 declares them; SE2's second part, migration parts M2 and M5; the moves from 0.19, the owner 2026-12-05,
  the raw connections 2026-12-06). L.
- On the moved code ([0115](decisions/0115-owners-by-meaning-calls-point-down.md)): `import_choices` and `refusals` split by
  owner; typed tables, the page's typed keys; one decode per file for all background hearing, then the library hearing what it holds,
  flaws in Health (Find a better copy for a record to 0.18's polish and outside services, the owner 2026-12-10). L.

- How it ships: one release, 0.21.0, one rehearsal on a production copy; first the code-only follow-ons of the move (the
  other type classes, the tests' fakes, the route document, decisions into the pure core, no process-wide globals), then
  the migration framework and the data (Various Artists first; the owner, 2026-12-11, by question).
- What 0.20 left of its gate and its tests ([0.21](versions/0.21.md); the owner, 2026-12-25, by question): the browser step
  hermetic, round trips counted, a runner and switches per test, a suite's strength, the route handlers' mutants, Spotify's
  fakes. M.
- Proof as code's clock: a deterministic clock and scheduler for jobs, builds and the engine ([0114](decisions/0114-proof-as-code.md)). M.
- Various Artists, one artist, and one artist with many outside ids, by id (ART-4, REC-13). M.
- No process-wide globals; one migration framework per store; running state into SQLite; a consistency check in Health. L.
- Accounts apart from the Subsonic adapter: one-way hashes, OpenSubsonic API keys. M.
- Decisions into the pure core; old request columns dropped. M.
- An administrator's key, the one way to change files, with the accounts above (the MCP server's write tools to Cratarr
  across devices and machines, the owner 2026-12-10). M.
- Release notes as code: one fragment per change, one changelog, the What's New sheet across minors; with it bugs
  registered's chain: `Fixes: #<n>` on a fix's red and fix, a fragment for each, `No-Note:` refused for it, a milestone
  per version, the cut writing each line with its issue and closing it (moved from 0.20, the owner, 2026-12-14, by
  question). Its checks landed in 0.20 switched off until `scripts/notes-baseline` names a start, with the privacy
  checker's `--file` for a report before it is posted; the start and the notes' one home stay here (the owner,
  2026-12-15, by question). M.
- One rule for which page runs, from the server's build, shared by both apps. M.
- BPM's one parse and label names by their ids (S each), then a BPM set by hand as a stored fact (M); one words pass for every record, had or not (L); with the data's North Star.
- A record's cover, one owned fact (the owner, 2026-12-20, by question): the picture shown (its own, its release group's, its
  Bandcamp page's) and the Library's "Missing cover" (`albums.cover`, no file beside the files, changed only when the library
  build passes its folder again) are two rules that update apart, so a new arrival's cover showed long before its lack line
  went. One resolver says whether it has a cover and which; the picture and the lack both read it, and the line changes with it.
  With the data's North Star. M.
- A Want's hand-over, a stored state (the owner, 2026-12-20, by question): 0.19.9 reads the stored line through one rule
  (`handover_of`), its words unchanged; here the state becomes the request's own column, old rows turned once, and that rule's
  one legacy pattern goes. With it, a Want Lidarr didn't know is asked again once a week, one per round (the owner: this waits
  for the column, never a row of its own before it). S.
- The library build catches up at a folder pass's end. S.
- Whole-stack health: `/api/health` failing when a part Cratarr needs is broken. S.
- Identifiers and stored names in American spelling, renamed by an upgrade step on this version's framework, in the same parts as SE2's;
  the served index's `artists` renamed (`artist_index`), so no table name means two things (the owner 2026-12-05); the saved
  column orders' keys with them, the one table's `saved_as` renamed in the same step (0.19's one table). M.
- A request's change in the change log (the owner, 2026-12-11, by question): a request made, its state changed or its
  record given is a change kind of its own, so a device that was away replays it as it replays a playlist's, where 0.19.4
  tells only the pages open at the time (`changed {area:'requests'}`) and the rest read it fresh at their next open. With it
  a Bandcamp album page's kept outcome (found, candidates, none, a pick), keyed by the page, for the same reason (BCA.6;
  the owner, 2026-12-11, by question: 0.19.4 sends `changed {area:'bandcamp', page}` only). S.

### Then: 0.22, identity ([versions/0.22](versions/0.22.md))

Theme: who and what each thing is, by id.

- The data's North Star's last steps (cross-references, 2026-12-07): the one credit rule retires the facts' tag artist list;
  "who a record is, by id; one album once" settles album title and artist; tracklists' one numbering rule; pictures by one
  picker ([0107](decisions/0107-pictures-are-facts-with-one-picker.md)).

- A tracklist paired with a record's files by one rule, matching a daily job; tracks numbered by it (RM, TRL-4, TRL-5). L.
- A record with no tracklist naming every source and its next ask (TRL-6). S.
- One record row: every list of records one row, the lists missing the preview first (REC-15). M.
- Records, artists and labels by id: credits by id, one album with its versions, one thing is one thing, the identity rules
  checked daily in Health (CRD-1, RM.5, RM.7, RM.2, REC-9, REC-10, MTC-7, ART-1, ART-2, LBL-1). L.
- "Sign-in off means the owner" decided once, in the access check (ACT-1; the audit, 2026-12-10). S.
- A record's credit by its rules and read from the files as one credit (CRED/F54; Trance Frendz, Ireti; one item, the
  owner 2026-12-10). M.
- A label's page as the Library answers (LBL-2): a label filter list with its Type axis, the Library's fields on the rows
  had, the rows not had sorting last. M.
- The card editor's server chips (APP-2's second half): a record's label on the Library's rows; Debug's sources and links,
  catalogue state, how its credit was set, pending jobs. S.
- A label's About, as an artist's: its profile, dates, area, code and kind, Parent and Sublabels as chips. M.
- Global search finds a person's whole work: their other names here and those names' records, each saying why. M.
- Not decided (to weigh with the owner): the bare records' fingerprinting job; a player by id; an artist's picture picked
  ([0107](decisions/0107-pictures-are-facts-with-one-picker.md)); matching's leftovers.

### For a point release (from 0.19's release branch)

Page or app items, and fixes, between versions ([0112](decisions/0112-how-the-runway-is-planned.md)'s rule, above), each
landed on trunk too. Cut only on the owner's word, every ready item at once. A lane with nothing from the current version
takes the next item here as spare work, red first; the version's work comes first whenever it arrives (the owner,
2026-12-04). 0.18.10 to 0.18.12 shipped every item this list held for 0.18; what is open is below.

- **0.19.2, decided** (the owner, 2026-12-10, by question; seen on production 2026-12-09): a Kodi player
  left on Cratarr's own expired file link retries it every few seconds (1,755 refusals in a night), as the
  link renewal skips the item playing and, after a server restart, holds no queue to renew. Wanted: Cratarr's own expired
  link recognised from its address even after a restart, the stuck player stopped with its queue kept, and Health naming the
  device. Red first in kodi.rs's pure vectors. Server. M.

- **0.19.2, decided** (the owner, 2026-12-10, by question, "Find it, into 0.19.2"): an album's panel opened on no
  album. Seen on production 2026-12-10 00:32, Chrome on Linux, under the NAS's slow minute: `GET /api/records/undefined`
  (404), `GET /api/albums/cratarr/undefined` (409) and `POST /api/filter` (409) within 250 ms, the album panel's three reads
  of `album:cratarr/undefined` (the records cache, its rows, its profile); a real album's panel followed 2 s later. No page
  log line, so what the panel showed is unknown (the errors-in-the-log rule). Its opener is not found by reading: every
  `albumSubject` caller is typed with an id. Wanted, red first: no view of an album without its id (`albumSubject` and
  `albumOf` refuse an absent, "undefined" or "null" id, a page test of the rule); a refused open logs its opener's stack as
  a page line, so the next one names it; what the panel shows on a 409 is logged. Page only. S.

- **0.19.2, decided** (the owner, 2026-12-10, by question, at its proof's go): the desktop app's setup page connects to
  Cratarr as it knows it everywhere (it refused every current server: the repository audit's one critical finding,
  2026-12-10); the desktop app on Electron 45.7.0. Desktop. S.

- **0.19.2, decided** (the owner, 2026-12-09, by question, "Deploy now, fix in 0.19.2", at 0.19.1's cut): a crate deleted
  from its builder closes the panel. Seen: the browser suite's crate test, its typed word fixed in 0.19.1 (it typed "rock",
  which no fixture holds, so from 0.18.11 it stopped at its edit mode and never reached its Delete), now reaches the Delete
  and is red there: the panel shows `crate-new`. `crateDeleted` (lib/panel) drops the crate's `crate:` and `crate-edit:` views
  but not the builder it was saved from, which stays under it in the panel's history. Wanted: a new crate's save makes its
  builder that crate (or its Delete drops the builder that made it), so a Delete closes every view of it and Back never
  reopens the builder of a saved crate. Red first: that test as it stands, and a page test of the history's rule. Page only. S.

- **0.19.2, decided** (the owner, 2026-12-10, by question; seen 2026-12-07 on the desktop app, 0.16.2): hidden to the tray, the app's page still reads
  `visibilityState` "visible" (every window unmapped), so what the page stops when hidden keeps running (animations, the cover
  wait's spinner, polling, drawing): ~16 % CPU with music playing, heat on a laptop. Hiding or minimizing the window makes the
  page hidden, showing it visible again; red first (hidden: `visibilityState` "hidden", a `requestAnimationFrame` loop stops).
  First checked: minimizing alike, the Linux webview, the current trunk app. S. Cause: the app's `backgroundThrottling: false`
  (0078); the fix hands throttling back to Chromium (hidden-1). It ships only together with the player's own fix, as a hidden
  page gets one timer wake-up a second: a start from rest (the declick, Start's ramp, the vinyl spin-up) and a handover's
  25 ms stream poll ran on timers, so hidden and silent they come up to a second late and plop (a browser tab in the
  background has this today). Ramps on the audio clock (the GainNode's own automation), the handover on its stream's events;
  red first with timers made late. M.

- **0.19.2, decided** (the owner, 2026-12-10, by question): a Filter works on the list in front of it (the owner, 2026-12-07: on a label's panel, Type ·
  Album still lists its EPs and singles and the sheet counts "0 of 0": the Filter shown is the page's behind it). "A panel's
  filter always works on the panel, a page's on the page": one rule says which list a Filter sheet belongs to, the panel in
  front or else the page, and its conditions, count and badge are that list's, for every panel with a list (label, artist,
  crate, playlist, album, label). The owner's answers (12-07): on a wide screen the bar's Filter stays the page's and the panel
  shows its own; every panel list gets its local Filter, by the existing panel-filter pattern (its icon checked: the one funnel).
  A panel's filter is temporary: every open starts with none, and it is kept only in history (Back to that panel brings it
  back); no remembered filter per panel kind. A record's panel has none (the owner, 2026-12-10, by question: 2026-10-24's
  rule stands, an album's filter makes no sense); every other panel list keeps its own.
  The Filter's North Star (the owner, 2026-12-07): (1) a funnel filters the list it belongs to, one funnel per list: a page's, remembered;
  a panel's, temporary, kept only in history; nothing crosses between them. (2) The sheet offers only what that list's items
  can answer, from the server's answer for it; never a funnel or condition that does nothing. (3) One rule judges everything,
  on the server: a record's facts are built one way (its own, plus its files' when it has files) and one judge reads them, so
  a condition means the same on every surface. A funnel is a list's: a panel with several lists (a label's had and not had)
  has a funnel per list, each its own conditions and count. Every condition is offered, and a record without files answers
  a file condition truly (no FLAC of it is had, it was never played): no hiding, no special case. A fix, red first; LBL-2's label panel as the Library answers (below, 0.22) stays the
  redesign. M.

- **For a 0.19 point release, decided** (the owner, 2026-12-08, from 0.19.0's staging hour: HH with Genre Hip Hop showed the
  Style chips' whole-library counts, Downtempo 9,767 first, no hip-hop style near the top): the crate editor's condition
  counts are **disjunctive facets**. Each axis's values are counted over the tracks the other enabled conditions match, its own
  left out, as Meilisearch's disjunctive facets and Solr's JSON faceting with excludeTags do; sorted by that count, a value
  at 0 last and still found by the axis's search; recounted when a condition, its switch or its Not changes. On the server,
  one pass over the tracks with an "all but this axis" mask per axis. It amends [0061](decisions/0061-filters-are-unsaved-crates.md)'s
  counts "over all its items" for the crate editor; the Filter sheet follows, its axes counted the same way (the owner,
  2026-12-11, by question; both in 0.19.4).

- **For the point release after Electron 46 is stable** (the owner, 2026-12-08: out of 0.19.1, decided after the first
  choice to ship on the beta; checked on the desktop app on Linux Mint): the system's media controls (Cinnamon's sound
  applet, GNOME's, KDE's) tie the desktop app's player to Cratarr's icon and launcher. `desktopName` (cratarr.desktop) is
  set since the first desktop release and matches the installed file; the player's DesktopEntry still fails, because
  Chromium publishes it only from 160 (Electron 46; 46.0.0-beta.1 on 2026-12-07, stable expected around 2026-12-16).
  The fix: Electron 46, and a red check that the running player's DesktopEntry is "cratarr". No code change. S. Taken by a
  peer (the owner, 2026-12-13, by question).

- **0.19.3, decided** (the owner, 2026-12-10, by question, from the repository audit of that day): security, privacy and data loss, each red first.
  The Android app publishing a Jellyfin or Subsonic sign-in in its media session's artwork address, readable by any app;
  tracking switched off elsewhere not stopping the device's scrobbles; a deactivated or deleted account's API keys still
  admitted; the MCP `health` tool giving any key the administrator's report; one account's crate changes lost between two
  locks; 0092's one lock taken by every writer of library files (Delete, an album's Undo, Copy to, the conversion swap),
  single-track intake journalled before its files change, the intake's plan writing no cover into files, Undo's "changed
  since" for cover and track runs, the conversion queue's way back kept on an unreadable file, `retag::rewrite` synced and
  owned; no cross-site POST to `/api` (an Origin check); a library scan only by an administrator; one listen ListenBrainz
  refuses never dropping its batch. Judged plausible, each a red first and dropped where none goes red: the session handed to
  a host spoofing the home address (Android); a failed read at the catalogue's open rewriting its generation; the marked
  library build's fallback; the desktop's navigation guard. The spoofed home address goes red (the owner, 2026-12-10
  evening, by question: fixed in 0.19.3): the app learns a key from the server over https, and trusts a home address only
  when it signs a fresh challenge with it. M.
  0.19.3 shipped the security and privacy half on 2026-12-11. The data-loss half and the three judged plausible after
  the spoofed address never shipped: into 0.19.6, then 0.20, each red first (the owner, 2026-12-16, by question).

- **0.19.4, decided** (the owner, 2026-12-10, by question, from the repository audit of that day): the page's, the apps' and the desktop's correctness, each red first.
  The page: "Play is play now" against its "New queue" toast and Undo; inline error lines and raw messages through the page
  log (LOG.2); a library switched off reaching an open crate preview and global search; the change log read on reconnect, not
  after every answer; a deleted playlist out of the panel's deeper levels; Sleep's "end of track" on that track's end only;
  the guest page's search dropping late answers. The Android app: the scrobbler's lock never held across a network call;
  "Stay ready" back after a reboot (Android 15 and later); its shown errors in the log. `--healthcheck` dialling the address
  the server is bound to. Judged plausible, red first: the player hanging once a track's last form fails; the background sync
  of kept items; a play from the page after the app drops tracks; the queue under Repeat all and Autoplay; the desktop with no
  tray host; a Soulseek record whose title is all dots; Radio's answer dropped. An artist chip on a record from outside
  (a Bandcamp result) opens the artist when they are not in the library (the owner, 2026-12-11, by question, from the
  tablet): today the same-name rule (CI.3) shows it unable, as it opens an artist by Cratarr's id alone; it opens by the
  artist's MusicBrainz id instead, found by a lookup job where the record carries none, the page saying which artist it
  found or offering the candidates where several share the name, so MusicBrainz's and Discogs' facts show with no records
  here; with no MusicBrainz id it stays unable, as today (an artist known by Discogs alone is 0.20's, the owner,
  2026-12-11, by question). M.
  0.19.4 shipped on 2026-12-11 with the artist chip and the items after this one, not the audit's list above: into
  0.19.6, then 0.20, each red first (the owner, 2026-12-16, by question).
  And the Android app in the system's floating windows (the owner, 2026-12-11, by question: movable and resizable, as a
  tablet's window menu opens them; not picture-in-picture): the manifest blocks none of it, so the work is the page at a
  small window's widths, measured on the tablet first for the list of what breaks. Page and app only. Checked by the
  owner on the tablet the same night, in another session: "the floating window works. Nothing is broken." Done, no
  work.
  And a Bandcamp album's Want and Requested as one state (the owner, 2026-12-11, from the tablet: the record's sheet said
  Requested while its panel's action row still offered Want): today the sheet and the row each read it once through their
  own lib/bandcampWant and are never told of the other's request; one state per album page, which both read, asked again
  when the server says the account's requests changed (so a request from another device shows too). Red first. S.
  And the globe as a step of the history (the owner, 2026-12-11, from the phone): tapping it while the search has words
  pushes a step, so back from a result it opened comes to everywhere's results again, and back once more to the page's
  own; back right after tapping it closes everywhere's results onto the page's (the owner, the same night: today back
  leaves the page instead). Today it only sets the scope (lib/ContentControls), and rememberSearch keeps the search on the page's step, whose
  back restores it only on coming from another page (lib/globalSearch: a panel over the same page closes onto it with
  the words gone). Red first. S.
  And Beyond's artists beside its records (the owner, 2026-12-11, by question): its short part ranks its artists and
  records together by the search's own best match (lib/search relevance, as every other group's; not the sources'
  scores, Discogs' rows have none) and shows the top as many as each group does; today it shows records only, its
  artists only once opened whole. Page only: the server sends them already. Red first. S.
  And a Bandcamp album's view reads only what is stored (the owner, 2026-12-11, by question; found by another session's
  survey for the artist chip): bandcamp_album_view fetches Bandcamp inside its GET, against Lookups are jobs (SRC-1); its
  read becomes a job its open starts, the GET answering what is kept. Its own item, apart from the chip. Red first. M.
  And tag lists read apart (the owner, 2026-12-11, by question, from the tablet: a crate's Style offered one chip,
  "Psychill | Psybient"): a tag that lists several names or words is read as that many, each red first. Artists: a bare
  "/" splits where the file's ids number its parts, or where one value's ARTIST or ALBUMARTIST line differs from it and
  begins with its first part (`listed_apart`, CRED.24 (p19) to (p22); about 76 files). Words: "|" joins the default genre
  separators. Role tags (composer, lyricist, writer, remixer): read with the library's artist separators and never-split
  list, as Jellyfin and Navidrome read every name tag; a bare "/" splits there, as they carry no ids or line to check
  against (about 500 files). "|" may be an artist separator (GEN.63 widened) and joins the default. A saved library keeps
  its own separators (GEN.63), so its admin adds "|" in Settings. Junk values (a lyricist that is a web address) are
  reported, not ruled. M.
  And New artists holds only artists the account has not (the owner, 2026-12-11, by question): a suggestion with any
  reason or credit proving the artist had ("Missing from X's albums", a credited artist known by id) never lands there, its
  "Like Y" counting for Alike; and a merge keeps what either candidate proved. Lee 'Scratch' Perry, had 15 times, was
  listed there with "Missing from" on his own card. S.
  And a Discover card opens its record (the owner, 2026-12-11, by question): a tap opens the record panel as search's does
  (`openNotHad`: a record made from its release group first, W9), the Bandcamp view only where it has no release group;
  cards without a Bandcamp page opened only their menu. And while the player covers the panel, the view beneath is not
  drawn: its Back and Close showed through the player's top and took no tap. S.
  And one card per album on Discover (the owner, 2026-12-11, by question): a suggestion without a release group joins the one
  with it where they share a Bandcamp page, or where exactly one with a release group has its artist and title; two
  releases of one name stay two. Tricky's "Different When It's Silent" showed twice, keyed once by its release group and
  once by its name, one Bandcamp page. S.
  And a record's listeners named by their source (the owner, 2026-12-11, by question): About's count says "on ListenBrainz",
  where it said "on Last.fm" for ListenBrainz's number (LF.7: Last.fm is asked for listeners no more). S.
  And the browser step ready on the tests' own path (the owner, 2026-12-11, by question; a gate fix every 0.19 proof
  needs, so it rides here and trunk): scripts/browser-e2e.sh waits until /api/me through the page's dev-server proxy
  answers Cratarr's sign-in 401, not only the server directly. On a failure it keeps the proxy's log and the server's
  (`docker logs`, before the container goes) and stops with one line naming the failure, not 95 sign-in timeouts
  (Playwright's webServer waits on a URL the tests use). The tracking and the hermetic step are 0.20's (Flakes
  tracked). S.
- **0.19.5, decided** (the owner, 2026-12-11, by question): a stop lets its music go. After a stop (the Away rule
  stopping a player, say) the page's player kept the stopped track loaded: it removed the source without the load the
  element needs to let it go, so a later resume, toggle or media-session play replayed it from where it stopped, stalling
  after 30-60 s while the page said nothing played and Home Assistant re-sent resume. A stop now lets the track and its
  media-session metadata go; a resume or toggle with nothing queued plays nothing. And closing the full player leaves a
  record opened from a search (the owner, 2026-12-12): a panel's new step no longer carries the search, which
  came back over the record (the 0.16.0 report; its browser test had passed only on an earlier test's open panel). The
  page alone. S.

- **0.19.6, decided** (the owner, 2026-12-13, by question; found by a peer's route tests,
  [#1](https://github.com/ozdeboz/cratarr/issues/1)): a listening service switched off and on, and disconnected, again.
  Settings sends PUT and DELETE to the service's own address (`/api/scrobble/listenbrainz`, `/api/scrobble/lastfm`), whose
  routes took the sign-in's POST alone, and a static path beats `{target}`: the router answers the methods they lack 405,
  and `/api/scrobble/{target}` never took them; every 0.19 release had it.
  Both paths take PUT and DELETE as `{target}` does. Red first on release/0.19.6 from v0.19.5; 0.20 has its
  own red and fix. And [#2](https://github.com/ozdeboz/cratarr/issues/2) (found by a peer grounding MusicBrainz; into
  0.19.6, the owner, 2026-12-13, by question): a track fetch's release read never asked for the release group, which
  MusicBrainz gives only with `inc=release-groups`, so the twin rule's second route (another recording of the same
  release group) never opened for Replace and the bulk queue; the read asks for it. Server only. S.
  And, by question on 2026-12-14: [#3](https://github.com/ozdeboz/cratarr/issues/3) (a heart from a player reaches the
  crates at once, as the page's does) and [#4](https://github.com/ozdeboz/cratarr/issues/4) (hearting a playlist no
  playlist has is refused), both a peer's route tests' finds; and a Play button replaces the queue while a row's tap plays
  the track now and keeps it ([0033](decisions/0033-cratarr-holds-the-queues.md)'s amendment of 2026-12-14: Play and
  Shuffle, with a short Undo; a sheet asks Keep or Clear for tracks added by hand, the choice remembered per account; a
  peer's scenarios, PB.1 to PB.10). The rules crate, the page, the app (an APK) and Play On's queue on the server. #3 and
  #4 S each; the Play rule M.
  And, by question on 2026-12-14 (the owner's report from a tablet): [#5](https://github.com/ozdeboz/cratarr/issues/5), a
  crate's similar crates cost about 8 s of work each (`crates_like` reads every crate's tracks on every ask, keeping
  nothing) and queue for one turn each, so browsing crates timed the page out and made Cratarr busy; they are kept until
  the crates or the library change, and an ask the page gave up on is not worked out at everyone's expense. Server only. S
  to M. And [#6](https://github.com/ozdeboz/cratarr/issues/6), the page's "took too long" never reached the log
  (SCENARIOS-LOG): the page tells the server, as its other shown errors. The page alone. S.
  And, by question on 2026-12-14 (the owner, seeing a red dot on a tablet's launcher): the Android app's "Stay ready"
  notification quieted, its channel at the lowest importance with no badge, so no dot on the launcher and the notification
  folded to the foot of the shade. It runs as now while switched on, so Play On still reaches an idle device. The app
  alone. S.
  And, by question on 2026-12-14 (the owner's report): [#7](https://github.com/ozdeboz/cratarr/issues/7), Start radio
  with "Only this artist" played one track and kept the queue: `playQueue` took the radio's tracks for a new play and
  cleared the seed and the `within` `startRadio` had just set, and over a playing queue it was play now. Every radio
  started (from a track, a record, an artist, a label, a playlist or a crate) always replaces the queue (the owner, by
  question, then: "All radios should always replace the queue"): a new queue of the radio's tracks, no sheet, nothing of
  the old queue carried in, which is kept in the queue list as every Play leaves it, with the short Undo; it keeps to
  its artist, label or crate as long as it runs. No test started a radio; red first, on this page's player and on one
  driven through Play On. The page, and Play On's queue on the server where it differs. S to M.
  And, by question on 2026-12-14 (the owner's report from a phone): [#8](https://github.com/ozdeboz/cratarr/issues/8), a
  panel drawn full (a record, an artist, a label, a playlist or a crate on a phone) showed Back and Home only, so a level
  deeper nothing closed it and Home replaced the page under it. Its bar holds Back, Home and Close: Close closes the
  panel, every level of it, and leaves the page under it as it was. Red first, a page test with the panel full and a
  level deeper. The page alone. S.
  And the card work, built as 0.19.7 and folded into 0.19.6 once built (the owner, 2026-12-15, by question: one proof,
  one deploy, one rollback point; 2026-12-14, by question, split from the feature below): the card editor's two faults,
  [#9](https://github.com/ozdeboz/cratarr/issues/9). Library dots placed after the artist show there (the artist line is a
  block of text, where a dot's width and height took no effect). The cover's chips were an ordered row the cover never
  followed; the cover gets its zones instead, from the feature below (the owner, by question, the same evening: "Why do we
  need an order? The 5 zones are self explanatory"): its four corners and its middle, one chip each, holding only what acts
  on the record (the Play button, the Heart). The middle draws a larger button; while it is filled, the corners keep what
  they hold, shown inactive in the editor and not drawn, back when the middle is emptied. A card not edited keeps today's
  places, Play in the upper right corner and the heart in the lower left. A chip dropped on a filled zone swaps with the
  one there when it came from another zone, else the one there goes to the tray; the middle is 48 px (32 on the rows'
  small covers) against the corners' 30 (22) (the owner, by question, as a peer built them). And the chips after the
  artist each with " · " before it, the library dots too, as "playing" has (the owner, by question, the same evening; a
  peer's find: "Glass Harbour2019" read as one word). And the card's heart (the owner, by question, the same evening): a text character so far, thin beside the icons;
  it becomes the icon set's heart. On the cover it is drawn as the Play button is, a green circle with a dark heart, and
  stays a mark, on favourites only, not a button; in the rows it is the same icon filled in the accent colour at the
  text's size, no circle. And Previous and Next on the mini player (the owner, the same evening: "extremely relevant for
  tablets and more so even for desktops"): two rows in Settings › Layout, kept on the device, one for each, each its
  button switched on or off (off as today until turned on); they sit all the way at the mini player's right end, Previous
  before Next, and its swipe stays. Red first. The page alone. M (S before the cover's zones).
  And [#10](https://github.com/ozdeboz/cratarr/issues/10) (a peer's find on a Linux desktop; into 0.19.6, the owner,
  2026-12-15): the page's player told the desktop the playing position on every 250 ms tick, paused or playing, which
  Chromium sends as an MPRIS Seeked each time, so the desktop's controls got about 8 a second (120 in 15 s, measured). The
  position is told only when the controls could not work it out: another track, play or pause, another duration, or a
  place more than a second from where they reckon it. One pure rule beside the metadata's, red first. The page alone. S.
  And [#11](https://github.com/ozdeboz/cratarr/issues/11) (the owner's, on a tablet driving a desktop player; into
  0.19.6, the owner, 2026-12-15, by question): the app's volume keys on another player stepped from its last reported
  volume, which comes about a second after a change, so every press in that second asked for the same level (held, one
  step of 5), and the system's slider moved 1 a press, then jumped back. Each press steps from the last level asked for
  until the report catches up, and the slider moves as the volume does (20 steps of 5). Red first. The app alone. S.
  And the 12-10 audit's items that 0.19.3 and 0.19.4 shipped without (above, under each): into 0.19.6, so it ships every
  ready item at once, then each its own red and fix on 0.20 (the owner, 2026-12-16, by question).
  Of those, by question on 2026-12-16: "Stay ready" after a restart on Android 15 and later runs as a connected-device
  service of its own, which the boot may still start ("Own connected-device service"); a start Android still refuses
  leaves "Tap to stay ready". The desktop's two, both in 0.19.6: every page the app shows keeps to its navigation
  guards, a popup's too, the setup page known by its own file; closing the window hides it to the tray only where a tray
  shows. Rows following a song to a new id that has rows of its own fold into them by
  [0101](decisions/0101-own-music-one-track-id-library-on-the-device.md)'s rules ("Combine them", then "Yes, 0101's
  rule"); each account's time of day goes by its own page's clock. A track's Add is kept as a run before its file
  changes, and after a stop the fetch's next Add takes up the run the first left, writing nothing again ("Adopt the
  run"; the bulk intake's DS5 amended so). The marked library build's fallback, then a failed read at the catalogue's
  open rewriting its generation, are held by a peer ("Both, library first"). The complexity ratchet: the page's four
  functions that grew in 0.19.6 brought back under their lines in the page's own lane now, and the generated Android
  bindings left out of its count as vendored code is ("Leave generated out"). And 0.19.6's assembly makes the page's
  rules builds again: the committed ones predate Play's rules (a peer's find).
  Later the same evening, by question: every page finding of that audit goes into 0.19.6 ("All"), each red first or
  dropped with its reason, built by a peer: the error lines and raw messages through the page log first; then the
  switched-off library, the change log read on reconnect, the deleted playlist, Sleep's end of track and the guest
  search's late answers; then the Undo on a driven player, Radio's dropped answer and the player's silent hang. Sleep's
  "End of track" pauses when the track then playing ends: a move the person makes (Next, Previous, another row, a Play)
  keeps the timer, and only a track ending by itself fires it ("Pause at new track's end"). The intake sheet's cover is
  kept in Cratarr's store as the record's chosen cover, nothing written into or beside the files ("Keep it in the
  store"), as an entry of the sheet's own run: Write shows the run's page as today, and the run's Undo puts back the
  cover shown before ("One run, one Undo", by question the same evening, as the sheet's Write shows its run). Undo's
  "changed since" for cover and added-track runs is held by a peer (the owner, by question, the same night), red first
  and dropped where none goes red. The audit's three Android items judged plausible in 0.19.4's list (the background
  sync of kept items, a play from the page after the app drops tracks, the queue under Repeat all and Autoplay) are
  held by another peer (the owner, by question, the same night), each red first or dropped with its reason.

- **0.19.10, decided** (the owner, 2026-12-24, by question, from the audit of 0.20's moved tree, each finding read twice):
  the five of its fifteen that cost a person something, each on production now, each red first. (1) A tag rewrite reaches the
  disk before it takes the track's place, keeps the file's owner and leaves no copy behind (written 2026-12-16, on the
  release branch): a power cut could lose the track. (2) A label put Out is kept while it is Out: with no record for a day
  it was forgotten, its id never given again, and its music showed when it came back. (3) One rule for a tag's year, 1000 to
  2100, a placeholder ("0001", "0000") none: a Keep would make a folder "(0001)" (68 files in 8 folders of the library carry
  it; an opera dated 1870 keeps its year); and a playlist row's year is its record's, as its own page shows. (4) A heart
  changes its own account's crates alone. (5) The memory a library's build takes after new music, four kills in the
  fortnight before, at 768 MB: measured first, its fix to the owner before it goes in. Server. S each, (5) M. They merge
  into the 0.20 line once, by hand where the move split a file.
  With them (the owner, 2026-12-24, in talk with a peer, who relayed it): an outside pull request, #16, two fixes in the
  discographies; the release workflow's actions pinned by commit, as this line has them; and CONTRIBUTING.md says again
  that a red comes in the commit before its fix.

- **0.20.1, decided** (the owner, 2026-12-24, by question, from the same audit; 0.20.0 changes nothing a person notices),
  each in 0.19 too, each red first. One list ordered one way on the page, on the device and as a crate, by the one rule
  there is (LK5: unknowns last both ways, a leading "The" aside), which the page never took up. M. Undoing several things at
  once answers what was undone when one of them fails. S. A track's length and a file's size said one way (one track reads
  2:59, 2:60 or 2:00 by where it is shown). S. A proxy's bare 403 said alike by the app and the page. S. Replace track signs
  in again when the session ends under it. S. Discogs no longer asked for the genres of linked releases, which nothing has
  read since 2026-12-08: some two questions a day, all 1,634 again from the end of April. S. With the Android app's next
  build: a play counted by the one rule (it counts at 90%, a seek included), Mobile data doing what it says, and a shuffle
  that leaves what was added by hand in front, as the page's does. S each.
  Found the same day in B1b's work, so here by the same rule: playlists that come in when a Music folder is named after a
  device has connected are told to that device, which hears nothing of them today (the change log is emptied and its floor
  set at the very number the device asks from): each logged by its id. S.

- **0.20.1, decided** (the owner, 2026-12-25, on the sources: a bug fix
  [corrects incorrect behavior](https://semver.org/#spec-item-6), so it is a patch's), each found by peers reading B1b's code,
  none seen on real data yet, each red first. (1) *Who may edit a record that is only in two people's own music*: a copy whose
  date added is unknown counts as the first for the right to edit and as the last for what plays, so the right can go to the
  wrong one of the two; unknown is last for both. S. (2) *The tracklist's mark names every agreeing source* (TRL-3): today one
  of them, and none on a record had whose list was picked. Server. S. (3) *The day's forgetting waits for Soulseek's list*:
  where `soulseek.json` could not be read and was set aside, an empty list stands in its place and protects nothing, so a
  record not had that only that list holds can be forgotten; the pass waits while a copy set aside lies there, a restart
  later too, or the list is frozen (an empty answer is never read as
  [the whole of it](https://sre.google/sre-book/automation-at-google/)). S.
- **0.20.2, decided** (the owner, 2026-12-25, by question; found by reading, not run): a request that never ends. Its asker's own
  music is switched off and the record is whole only in someone else's own music: today it reads wanted, its line says it is
  already in the library, and no later round looks at it again, also once own music is on. Wanted: it waits for an administrator
  as any request does, and nothing is copied before they have ruled; approved, the copy that is here is copied into the main
  Music, no fetcher asked ([0101](decisions/0101-own-music-one-track-id-library-on-the-device.md)); if the one who owns the only
  copy deletes it before that, the request is cancelled by itself. A request already stuck so is looked at again. It replaces the
  copy into Incoming of the same day. Two more kinds found by reading (2026-12-25): own music switched off for the one who holds
  the only copy, where nobody may copy from it and the request goes to the fetchers; and, own music on, a record that waited in
  Incoming when it was asked for and then went into someone else's own music, a plain bug in the same line of code. S-M.
  How an administrator rules (the owner, 2026-12-26, by question): on the request itself, by an Approve beside the taking back that
  is there, and on the record by Save to Music, as today; the two are one act by one call. The request says "Waits for an
  administrator" and opens the record. Page and app with it.
- **0.20.2, decided** (the owner, 2026-12-25, by question): the request and Soulseek machines nobody runs go, and what they say
  better goes into production's own words first, each red first: Soulseek switched off or not answering, Lidarr stuck or not
  answering, files being checked. Where production is right by ruling (someone else's own copy, a copy still owed, a record just
  placed) it stays as it is. M.
- **0.20.1, decided** (the owner, 2026-12-25, by question), each red first. (1) *An arrival is its asker's by when it came*, not by
  when its record was first known: of a record partly held, what came for a request was nobody's, and a refused copy left the
  request open. S. (2) *An artist's credit while Soulseek's list is set aside*: a read of their Discogs list can let go of it on a
  record only the old list holds. S. (3) *Request records*: the right "Request albums" and its refusal say records. S.
- **0.20.1 and 0.20.2** (the owner, 2026-12-25, by question): 0.20.1 is split. It takes what is finished and small, soon after
  0.20.0: the pictures' limit and their one turn, the playlists told, who may edit, the tracklist's mark,
  the forgetting that waits, and the three above. The larger go to 0.20.2: repeat, a pasted link's list, Fresh, the memory left,
  and whatever of the audit's list is not written when 0.20.1 is cut. *Heavy work behind a wall* comes right after 0.20.2. Of
  0.20.2's work, green early, two went into 0.20.1 (the owner, 2026-12-26, by question): the artist page's held records and Back,
  one place at a time (APP-6). Adding and moving without a stop stays 0.20.2's.

- **0.20.2, decided** (the owner, 2026-12-25, by question with a peer, who relayed it; the cause likely, not proven, and said
  so; first step, 0.20.0's memory step's figures, as the busy load of 2026-12-24 had 4 of its 12 whole reads refused): the
  memory left after 0.19.10's
  fixes. A busy run at 768 MB tops out 7 to 8 s after a new album, when the whole reads that waited for the library's
  build are let in together: `/api/filter`, `/api/albums` and `/api/index/changes` count as 50 MB each against a budget
  of 200, so four go at once (547, 577 and 605 MB). That the budget sets it is read from the timing, not yet run with
  another. With it, memory counted by request and by job. M.
  Measured on 2026-12-26 (0.20.1's image, 768 MB, four runs a form, medians): the busy load tops out at 568 MB (499 to 587), 1.8 s
  after the build, while the twelve whole reads are made together. One after another they top out at 486, and the last person
  waits 22 s instead of 11, so they stay together. Ten records' own problems asked at once each read the whole library: that one
  is mended, and measured beside its base (seven runs and six, the whole load): the top is no lower (586 MB against 572, within
  the runs' spread), what is held until the build ends is (410 against 477), the build takes 6.8 s instead of 9.2, and the
  problems are answered at once instead of after 3 to 4 s.
- **0.20.3**: the radio's index let go of once the library is built again. It is kept until the facts are swapped, some five
  seconds in which it can answer nothing any more: about 30 MB by reading, not measured on a pair of its own, which comes first
  (the mend above was expected to lower the top too, and did not). A red counts it: an index kept, a build with another print, nothing kept before the facts are swapped. S.

- **0.20.2, decided** (the owner, 2026-12-21, in talk; placed the same day on a proposal: a fix of the queue growing a
  round each time and the chip saying Off, server and page and app together, so not a 0.19 point release's, written
  once on the moved code rather than carried across B1a; no version's theme takes it): repeat as
  [0033](decisions/0033-cratarr-holds-the-queues.md)'s amendment of that day says (MORE-8, MORE-9).
  Repeat one goes; repeat all becomes
  one of Autoplay's choices in the radio sheet, shown on the radio chip, its round a marked lane one round ahead (the
  queue no longer grows), and a sheet asks "Stop after this track" or "Keep going" before the queue fills itself again
  (Clear too, always; a command says which itself). The round ahead copies the queue's order as it stands. Page, app
  and server; on Kodi the round is Cratarr's too, Kodi's own repeat off, the wake-up music asking Cratarr. First
  checked: Play next on the playing track queues it again. Red first: the rules crate's queue vectors for the lane and
  the refill moment. The Kodi half (the driver's first lane of its own) may follow in a later 0.20 if 0.20.2 is full; the
  wake-up music's automation asks Cratarr for repeat from that deploy's day, not Kodi. M.

- **0.20.1, decided** (the owner, 2026-12-21, by question; found by a peer reading production's catalogue the same day):
  an artist page lists records the owner has under "Not in your library" (about 47 on a re-implementation of the had
  rule; the real rule run first on a copy of production's catalogue to count them). Two causes, read in the code: the
  names clause finds a record by its artist text alone (`held_by_names_in`'s key), so a record crediting the page's
  artist beside another ("A & B") is not found from B's page, though its credits name B; and the title fold keeps
  accents and "and" but drops "&", and does not normalise Unicode. Wanted, red first in the rules' vectors: a record
  crediting the page's artist with the title is held, the contradiction and several-albums guards kept; one title fold
  ("&" as "and", accents and Unicode forms one, a leading "The" left out), its effect on every other caller of `fold`
  checked first. Written on the moved code (no port across B1a). Server. S-M. Not loosened: the 14 whose ids say they
  are other releases (same title, a year apart at most) are judged one by one and linked where they are one album, the
  guard keeping real namesakes apart (the owner, the same day, by question). Judged the same day: 12 one album, 11 of
  them linked by hand on production with the owner's yes (Full Moon Ensemble's left as the shared-master join's case,
  0.19.10), 2 rightly apart (a single, an EP); about 34 left for this fix (28 credits, 5 spellings, recounted first).
  Editions, in the same pass (the owner, 2026-12-21, by question): a record's deluxe or expanded edition is held where
  its regular edition is, and the regular where the deluxe or expanded is, so neither shows under "Not in your library";
  remixes, live versions, reissues and other recordings of a held record stay listed. Red first in the same vectors.
  A title names such an edition where its words say that and nothing else (`identity::without_edition`): "(Live Deluxe Edition)" stays listed.
  Both this and the spelling are tried among the page's artist's own records alone; `fold` and its other callers are as they were.
  Pressings (the owner, 2026-12-25, by question, on the sources, "if authoritative sources agree, then I do too": MusicBrainz's
  [release group](https://musicbrainz.org/doc/Release_Group) and Discogs' master release are the album, a
  [release](https://musicbrainz.org/doc/Release) one issue of it): in this list, and in Discover's missing one, which is the same
  question, a release against another release says nothing; two release groups or two masters say two albums. A request keeps the
  strict rule: a deluxe asked for is not held by the standard one, and it stays on the artist's page while the request stands
  (`discover::with_asked`). Two pressings the house has are one album of the name there, so a third is had too. Beyond asks the same rule (the owner, the same day, by question:
  "Yes, the same rule"); its rows name only release groups and masters, so nothing changed there.
  A label's page asks it too (the owner, the same day, by question: "You have it"): its rows at Discogs are releases, so there it does change.
  Two Bandcamp pages of one artist and title are one album "unless tracks differ" (the owner, the same day, by question), where the
  lists of both are kept; never read for this alone, and the page never linked by it. MusicBrainz has no written rule for it, only
  its editors' [practice](https://community.metabrainz.org/t/454077): the same music on both pages is one release, 8 tracks
  against 8 + 1 are two. A row of a list keeps no tracks, so there the title decides. A record not had is judged by the same rule as a
  row, where the page lists it (`had_as_listed`).

- **0.20.2, decided** (the owner, 2026-12-21, by question; found by a peer pasting Discogs links on production the same
  day): a link pasted on a record becomes the reference that counts, but no read of its track list is queued (no job, the
  list's table empty for it), so the sheet shows another release's list under it ("4 tracks; the record has 12"); and a
  pasted master is put beside the record's old one, a dead (404) or wrong master staying stored. Wanted, red first: a paste
  queues its list's read as a job (lookups are jobs); a list is shown only under the reference it was read from, "not
  read yet" until then; a master pasted by hand replaces the record's other master of that source not set by hand. A dead
  link found on a read goes to 0.21's production checks in Health. Server, page's words. S-M.
- **0.20.2, decided** (the owner, 2026-12-21, by question; found by a peer on production the same day): a Soulseek search
  nobody answered reads as "No folder holds every track", the same as answers without a whole folder (209 of 705 items
  wait with it; one term got no answer each time while the album was found with it left out), and no search's response
  count is kept: slskd's history is forgotten after each. Wanted, red first: each search's response count in the log and
  kept with its item, and "Nobody answered" apart from "No folder holds every track". Server, a word. S. Later, sized by
  those counts: a search no one answered retried with a word of the artist's name left out, the track match refusing
  what is not the release.
- **0.20.2, decided** (the owner, 2026-12-21, in talk with a peer, who relayed it the same day; seen on production two
  days running): the Fresh page loses its ListenBrainz picks when ListenBrainz fails (a 502, or a hold), and says so with
  the request's address and the account's name in it. Read in the code, not reproduced: Discover's look keeps the whole
  list as one write, so a failed source's earlier picks go; one 5xx on the recommendations skips the Weekly Exploration and
  drops what was fetched; a failed Weekly Exploration has no note; a hold set because the source was unreachable reads "asked
  Cratarr to wait". Wanted, red first: a failing source keeps its last good picks with their date, what was since added,
  dismissed or excluded still leaving them, an empty answer replacing them; a 5xx or a timeout asked again up to twice, a
  few seconds apart, never after a limit answer or under the turn's hold (the retries counted towards it, checked);
  recommendations, Weekly Exploration and new releases each failing on their own with a note of their own; plain notes, no
  address or account name ("ListenBrainz didn't answer. Showing its picks from 20 December."), an unreachable hold saying
  so. Written on the moved code (discover.rs and turn.rs are split by B1a). Server, page's words. M.

- **0.20.2, decided** (the owner, 2026-12-26, by question; seen on production that day, read only): every page of Discover gains
  additions. Measured: one list of 500 holds all four pages, the gaps take 387 of it (one composer 96), and 51 records of the
  account's own artists out in the last 90 days, known from their discographies, are cut before a page sees them; a look comes
  only when Discover is opened, 25 artists of 1,395 each time, so 987 lists are over a month old; since 23 December Alike gained
  none. Wanted, each red first: (1) *each page its own room*: Fresh holds every record of the last 90 days by the account's
  artists; the gaps a few records an artist, so many artists have their turn; one page never takes another's places. (2) *A look
  every night by itself*, for many more artists, as a background job that gives way to anyone waiting and keeps to each source's
  pace; the background switch holds it. (3) *Nothing learnt is lost*: a record's pages, tracks and length stay as last known; one
  a busy source did not answer is owed and asked again by its own job, and the log says how many. With it the ListenBrainz item
  below. (4) *Bandcamp through the artist's own page*: where an artist's Bandcamp page is linked (MusicBrainz's or Discogs' link,
  or by hand), a suggestion of that artist takes its page from that list by title; never Bandcamp's search, never an artist by
  name (BC-2 kept). Server; the pages as they are. M-L.
- **0.20.2, decided** (the owner, 2026-12-26: "Discogs is my prime focus"; seen on production that day, first of the Discogs items):
  a record Discogs and MusicBrainz both have is found by its artist and title. Seen: an album whose master Discogs lists as
  "artist - title", searched by those two words, not among the first of 36 rows, the ones shown matching inside catalogue
  numbers; MusicBrainz busy that minute, its answer (that album first) missing and nothing said. Read in the code: Beyond's rows
  stand in the source's own order, 20 a page, never ranked by the words as every other group is; a failed source is in the
  answer (`no_list`) and the page shows it nowhere; a half answer is kept its ten minutes. Not known yet: whether that master was
  further down or not sent at all. Wanted, each red first: (1) Discogs asked for its longest page at once (100), and the rows of
  both sources ranked by the one matcher: those whose artist and title hold all the words first, those that hold none last.
  (2) Where no row holds all of them, Discogs asked again by its own fields, the words split between `artist` and
  `release_title`, a few questions at most. (3) MusicBrainz busy: its question waits and goes again within the search's job, the
  page saying so and adding its rows as they come; a source that failed in the end is named, with Try again; an answer that lacks
  a source is never kept. (4) *The dark number*: a search says in the log, without its words, how many rows each source gave,
  how many hold all the words and the place of the first, so what is missed can be counted. The records with a known master
  give the measure: their artist and title asked, how many are found and where. Server and page. M.
  Found by reading on (the owner, the same evening: "Also dive deeper"), each red first with the above: (5) *rows skipped*: the next
  page is asked from the number of rows shown, both sources' together, and each source takes it for its own place; with
  MusicBrainz' 20 and Discogs' 20 shown, Discogs goes on at its page 3, and its rows 21 to 40, and MusicBrainz' too, are never
  shown (since the fold of 2026-12-04). Each source has its own place in the pages. (6) *A page keeps a half answer for as long as
  it is open* (`beyondKept`, no end), whatever the server does after its ten minutes. (7) *Words by points*: "m.o.r." is read as
  three words of one letter, so MusicBrainz puts the album fourth, not first; asked run together as well. Discogs' kept answers go
  by the letters alone ("m.o.r. nlp" gets "mor nlp"'s, and "morn lp" too): by the words as asked.
  **The cause, found the same evening** in the jobs' kept results (production, read only): the search as reported never went to
  Discogs. "mor n.l.p." was asked at 17:34:56; "mor nlp", "m.o.r. nlp" and three more within ten minutes were given its 36 rows; at
  18:10 "mornlp" was asked and found nothing, and four other spellings were given that nothing. Discogs has the master in its first
  20 rows for "mor n" alone. So (7)'s second half comes first; 14 of the 89 searches of that hour got another search's answer.
- **0.20.2, decided** (the owner, 2026-12-26: "Can you not dive deeper??"; the cause under Discover's missing links, an artist's
  missing members and a search without MusicBrainz): MusicBrainz' busy answers are waited out as it asks. Measured that evening, 30
  questions at one a second: 6 answered, 24 a 503 with `Retry-After: 1`, for everyone (`X-RateLimit-Who: global` or `search-shed`),
  not for us. Cratarr reads each as its own limit: it holds every question 5 s, doubling to a minute, whatever the answer says, and
  tells a person's question at once, after one try; a search asks two. So: silent in all 163 searches kept of that day; answers kept
  of a release 24 on 6 December, 1 a day since the 22nd. Wanted, red first: a 503 or 429 that says it is not ours (its zone's `Who`)
  is asked again after what it says, at MusicBrainz' own pace of one a second, never doubled: a page's or a search's question for
  some 20 s, the page saying so meanwhile, the background's until it is answered or many in a row fail; one that is ours (our
  address over its limit) holds as now. Then what was missed is asked again: the records and artists whose last read failed. Health
  says how many of its questions a source answers. Server. M.
- **0.20.2, decided** (the owner, 2026-12-26, asked in talk: "Yes"): the MCP server's `search` reads Beyond too, so what the search
  shows from Discogs and MusicBrainz can be checked from there: the rows in the order shown, each with its source, how many of the
  words it holds, and the sources that failed. It reads, as every tool there ([0090](decisions/0090-mcp-server.md)): the answer kept
  for those words, else the same search job as the page's, by the account whose key it is; never a source's key, never in the
  answer or an error. A reading key's `POST /api/search/beyond` stays refused elsewhere. After the item above. Server. S.
- **0.20.2, decided** (the owner, 2026-12-26, who asked whether the search can find deep at Discogs, then "Yes"): a record is found at
  Discogs by a track on it. Its search answers no tracklists (title, artist, year, picture), and a list is a question each, 60 a
  minute. So one more question a search, once the words settle: the masters with a track of these words (its `track` field, from
  its documentation by memory: tried first, on the server's own key, before anything is built on it); of the best five the
  tracklist is read, so the row names the track that matched, as the library's own deep find does, and is kept as that record's
  list, so opening it asks nothing. Below the rows whose title or artist hold the words; a master there already is one row, its
  track named. Six questions a search at most, a person's before the background's; its part said as asked still while it is. None
  for words the title or artist rows answer whole. After the item above on the search. Server and page. M.
- **0.20.2, decided** (the owner, 2026-12-26, by question): a record's page finds its Bandcamp page in its artist's own list. BC-8's
  aim without a web search: opened, a record not here with no Bandcamp page, whose artist has a Bandcamp account linked (101 of the
  471 such records on that day), is looked for in that account's album list, as a Discover card is (LOOK-4): by title, then its
  page read once and kept only where its tracklist is the record's by BC-8's own check. A job of the open, once a day an account
  (BC-3), nothing with Bandcamp switched off; a page set by hand is never replaced. Server; the page shows it as any link. S-M.
- **0.20.3, asked** (the owner, 2026-12-26: "Spike staan"): BC-8's web search through a service with an index of its own, chosen in
  Settings, since the one on the server's host is refused as a robot by the engine BC-8 names. Tried first, on 30 records whose
  page is known and 30 without: Staan (European; it falls back on a provider in the US at times); Mojeek beside it as the
  strictest. Built only on what the trial shows.
- **0.20.2, decided** (the owner, 2026-12-26, the proposal quoted back): a record not here with no link to Discogs has its tracklist
  asked there by its names. Seen: an album opened from Discover, known by its MusicBrainz release group alone, said "No tracklist:
  MusicBrainz didn't answer"; its Discogs link comes from MusicBrainz too, so Discogs was never asked; 49 records stood so. Wanted,
  red first: where no reference gives a list, Discogs' masters are asked by artist and title, and the one whose artist, title and
  year are all the record's is shown, "found by name" beside its source; two that match, or a year that differs, show none. It
  amends VR8 for what a page shows and for a request (the owner, asked whether that is too risky for a download, then "Yes" to
  this): Soulseek's search may use such a list where the record has no other, but what it finds is never certain: it says
  "Tracklist found by name" beside its tick and waits for it, then every check after the fetch stands as ever. It is no reference
  of the record, counts in no completeness, names no artist's id, and gives way once a link gives a list. Server, a word on the
  page. M.
- **0.20.2, decided** (the owner, 2026-12-26: "pasting discogs url should open like bandcamp"): a Discogs link pasted in the search
  field opens its record, as a Bandcamp album's does since 0.19.7: a master's or a release's, in every form Discogs writes them (a
  language before it, the title behind its number, no scheme), the words gone with it. Its record is made at open from that
  reference (`POST /api/records/open`), its names Discogs' own; one already here opens as it is. One Discogs doesn't have, or can't
  give now, says so and opens nothing. This is the way to an unofficial record too: the search itself keeps to Discogs' masters (the
  owner, the same day, asked whether to add the rest: "No"). Page, and the server where it needs the names. S-M.
- **0.20.2, decided** (the owner, 2026-12-26, from a screenshot, the fix and the whole list below asked in talk: "All now"): an artist
  whose own record names them at a source is linked to it. Seen: an artist's page without members, though two records of theirs,
  opened minutes before, carry Discogs' credit with their id; the artist was here since November by name alone, and MusicBrainz,
  the only one asked who a name is, was busy. Counted on production: 5,731 artists, 4,072 with neither id; 301 of them are named
  with a Discogs id by a credit of a record of their own, 120 with a MusicBrainz id. Wanted, red first: a record's credit read
  with its artist's id at the source gives that id to the artist it is credited to here, where the name is theirs, the artist has
  none at that source and no other artist holds it; where records of theirs name two ids, none is given and both stand as they are
  (two artists of one name). Those here already are looked at once, from what is kept, nothing asked. Then the artist's own reads
  go by the id (members, aliases, links). Server. S-M.
- **0.20.2 holds the whole of this list** (the owner, 2026-12-26, asked whether to ship Discogs and Discover first and the rest as
  0.20.3: "All now").
- **0.20.2, decided** (the owner, 2026-12-26, by question; a Keep stopped at a damaged file): a damaged track when a record is
  added. The record waits in Incoming whole while a good copy of that track is looked for (the single-track fetch, for a record in
  Incoming too), its card saying which track and that a copy is looked for; found and heard good, it takes the damaged one's place
  and everything is added in one go. Never a record in Music with that track missing. The wish can be taken back. M.
- **0.20.2, decided** (the owner, 2026-12-26, by question: "If the 10s is silence we know what to do best"): a copy whose length
  differs from the edition it is held to is judged by its sound, not by the seconds. Up to 10 seconds
  ([as far as MusicBrainz trusts a track time](https://wiki.musicbrainz.org/whatDefinesAUniqueRelease)): a shorter copy passes where
  its sound fades or falls into silence by itself, a longer one where what it has more is silence; one that breaks off at full
  level is refused, as now, and so is any difference beyond. Every other check stays (AcoustID, damage, the encoder's wall). Seen:
  two tracks of a double LP's printed times, 7 to 10 s longer than the copies of three people, both of which end in digital
  silence. The pure rule in the rules crate, its vectors from such ends. After it, a pair of its own (the owner, the same day, by
  question): the search leaves such copies out before they are heard (the pairing's 2 s). A folder with a track 2 to 10 s off is
  offered too, after every folder that fits, says so beside its tick ("Track 4 is 7 s shorter") and is never certain, so it is
  fetched only when ticked, then judged by its sound as above. The pairing's 2 s stay for all else that reads them. S-M.
  And the copies that wait for a word already, refused by their length alone, are judged again by it once, at 0.20.2's first start
  (the owner, the same day: "Sound analysis for .2. Longer and shorter can be checked both"): tried on the ten held copies of one
  such record, eight of them 4 to 6 s off, seven pass; the one refused holds 2.4 s more sound than its list. A file of nothing but
  zeros (eight were delivered so for that record) is said as empty, not by the decoder's own words.
- **0.20.1, decided** (the owner, 2026-12-25; found by reading that day, while checking the decisions against the code; neither was
  tried on a device), each red first:
  - *Previous or Next held does nothing on a Kodi.* The page sends a hold as `wind`, and Kodi's driver drops it (kodi.rs's
    last arm), so nothing moves and nothing says so. [0074](decisions/0074-winding.md)'s fallback, where nothing can be
    wound, is a plain jump. Wanted: a hold on a Kodi does what a tap does, the previous or next track. Server. S. Written.
  - *The visuals' dice, held, does two things.* It rolls everything (after 500 ms) and opens its own help over the
    picture (after 450 ms), as the button carries both `held` and `longpress` (Visuals.svelte). Wanted: a long press only
    rolls, as [0057](decisions/0057-one-engine.md)'s note has it, and its help stays on `?`. Page only. S. Written.

### Later, in rough order (numbered when they move up)

- **Milestone 1.0.0: the stable data folder** ([0116](decisions/0116-the-upgrade-path-from-1-0.md)): any 1.x opens
  on any later 1.x. Gated, not dated: every store on one runner with its baseline and two tests, the JSON state in SQLite, a
  copy before migrating, the upgrade shown as it runs, 2.0's stop named, the public contract written down. Its parts land from
  0.20 on, each as it is ready (the runner and the frozen-migration rule with 0.20's migration framework).

- **Interface text** (first after 0.22: the owner, 2026-12-24, by question): message catalogs for the page, the app and the
  desktop app (a missing message failing the build), the server sending message keys and values, never worded text; the
  documentation's reference for the settings, the visuals and Health generated from the catalog, an (i) leading to the page
  that says more, and the documentation served by the server (TX-5 to TX-7); no second language yet (detail in
  [versions/0.21](versions/0.21.md) until numbered).
- **Kodi on Cratarr's stream** (the owner, 2026-12-04): a lone Kodi announces Home Assistant's speech with the music ducked
  by it. A stock Kodi 21 applies one master volume to every stream and lets nothing outside reach the music's own
  (xbmc Omega: ActiveAE.cpp's Deamplify, PAPlayer::SetVolume empty), so Cratarr's server mixes music and speech (Android's
  Mixer, on the server) and the Kodi plays one continuous stream from it. First a test on the box: which Kodi player takes
  a live stream, its delay, what it shows. Server-side. L.
- **A connected Jellyfin's Play On** (the owner, 2026-12-14, by question, after the route checks found
  `POST /api/albums/{source}/{album}/play` with no caller): the Jellyfin's players, its sessions that take remote control
  (its Sessions API: listed, sent music, played and paused), listed in Play On's list beside Cratarr's own; every play goes
  through `/api/play`'s `on`, a record, a playlist, a crate or tracks alike, and the controls are every player's; music that
  server lacks is refused, saying so. Done as every outside API is: in the Jellyfin adapter, tested against a stand-in made
  from Jellyfin's API reference. The album-only route, its source method and the page's unused `playAlbum` go with it; until
  then the route stays on the untested list. Server and page. M.
- **Our own push, no Google** (the owner, 2026-12-14, by question: "I do like using our own push service, really. I don't
  like Google."): the Android app wakes through UnifiedPush, its distributor ntfy on the server's own machine, never
  Firebase. The server sends a device its wake-up (a Play On, a sync) through that device's endpoint; a device with a
  distributor needs no "Stay ready", one without keeps it, so a Cratarr without ntfy still reaches its devices. Waits for
  ntfy running beside Cratarr (set up outside the repository). Server and app. M.
- **The card editor's rows by dragging** (the owner, 2026-12-14, by question, after using APP-2's editor; its cover zones
  went to 0.19.6, built as 0.19.7, the owner, by question, the same evening). No empty rows are shown: holding a
  chip between two rows (or above the first, below the last) opens a gap that becomes a new row when it is dropped, and a
  row left empty goes. The title and the artist are no longer fixed anchors (the owner, by question, the same evening):
  each is an item placed as a chip is, in any row and in any order (the heart left of the title, the artist on a row of
  its own above or below, or beside the title), and the rows reorder; neither goes to the tray, so a card always names its
  record. The page alone. M.
- **Navigation and motion:** how areas open, move and step back, designed once. Each area owns its search
  ([0111](decisions/0111-each-area-owns-its-search.md)); one change, one movement: whatever a tap changes moves together on
  one clock and curve, every change of place at once (the page's edge glides with the panel, replacing lib/ui/panelMotion's
  "narrows or widens at once"), likely on the browser's View Transitions, reduced motion instant; the Android app's
  navigation with it, predictive back included. Page and app only.
- **The desktop app's own media player on Linux (MPRIS)** (the owner, 2026-12-08): the desktop app publishes its own
  MPRIS player from its main process (the way Linux music players do), replacing Chromium's, which carries only what the
  page's Media Session says. What it adds: Raise (the system's media controls bring the window back, from the tray too),
  Quit, Shuffle and Loop (the Media Session API has neither), the cover by a URL the desktop loads, and, when the app
  controls another device through Play On, that device: its track, position and controls under the media keys. One player
  model for both, read from the player's state, never a second copy of it. Checked first on Linux Mint (2026-12-08): Chromium's
  player already gives title, artist, album, length, cover, position, seek, next and previous; CanRaise false, no
  DesktopEntry, no Shuffle or Loop, local playback only. Desktop app only. M.
- **Discover and Want:** Fresh and Discover's reasons; Want whatever the version; Bandcamp and YouTube links; Uploads; other
  versions not in the library, shown with Discover (their detail in [versions/0.22](versions/0.22.md) until numbered).
  And Collabs, a Discover page of its own (the owner, 2026-12-21, by question; detail when numbered): records two artists
  made together that are not had while records of one of them are, and tracks crediting a favourite artist that are not
  favourites yet. From the credits store, best after 0.22 reads artists by id.
- **Classical by its works:** an artist page's sections by role, a composer's page, a work its own panel, a track's composer
  its linked work's (WRK-1 to WRK-6, WD-1, MB-3, APG-1 to APG-6, CRD-2, CRD-3); versions matched by title and composer where
  MusicBrainz has no work.
- **The tape engine on every device** ([0075](decisions/0075-one-tape-engine.md),
  [0102](decisions/0102-the-tape-engine-on-the-device.md)): its start on its own branch, a native switch per device.
  The tape the default wherever it runs (the owner, 2026-11-07: "one engine which should handle everything. But obviously,
  if the architecture doesn't support that engine, we fall back to something that works"): a device that cannot run it (no
  WebAssembly, too little memory, an output it cannot drive) falls back to the normal player by itself and says so on the
  device's settings, the reason logged; the per-device switch stays for anyone who wants the normal player. Red first: a
  device without the engine's needs plays on the normal player and names why.
- **Your own files.** Files only (Cratarr reading nothing but the files), the library's sound check, the app's rules moves
  with one device session, and the artist page's relation sections (a person's groups, a group's members, credits).
  *Proposed, not decided:* one player machine for the page and the app, a refactor with today's behaviour pinned.
- **Home Assistant for any account, and the player's objects.** Any account connects its own Home Assistant, several
  people per Home Assistant; the Play On target, the queue and Ask as objects, one player model; "Playing from" following the
  playing track's lane (Play inserting and keeping the queue, and Add to queue at the end, came in 0.19).
  With it, a voice command (the owner, 2026-12-07): "play {genre or style} radio" shuffles everything of that genre or
  style, as a crate with that one condition holds it (the one filter rule), not one of Cratarr's radios: the play command
  takes a word as an ad-hoc crate's condition, shuffled, about two hours of its tracks queued; then Autoplay takes over, as
  after any queue, and that is the "radio" (it keeps playing); cratarr-ha's play_media `genre:`/`style:`; the sentence before the
  playlist wildcard, the spoken word through the one matcher, the closest named where none fits. S.
  Beside it, a record picked by the server (the owner, 2026-12-22, by question): "play a random album", "a random incoming
  album", "the newest album", "a jazz album", "an album from the seventies" as play targets: an order (random, newest,
  most played, recently played, highest rated) over the Library filter's own conditions (a library, Incoming's
  unreviewed, a genre or style, years), the pick one pure rule, the play command's answer naming the record so HA can say
  it; HA never downloads the list to pick. S.
- **0.18's polish and outside services.** What 0.18 left: Soulseek's Cancel and "Take it anyway", the gate's runs as
  jobs, the rest of the credits and covers; Soulseek's search ladder, the update notice, AcoustID voting, Discogs' videos.
  And the labels' outside half (D2: a label's Bandcamp account and albums, search's Labels from the sources, Discover's
  "an artist you have"), rebuilt from SCENARIOS-DC3's LBA, SLB and LIB and their reds on D2's own branch, its unfinished green
  kept there as a reference only (the owner 2026-12-01). Find a better copy for a record (CPY-7; from 0.20, the owner
  2026-12-10). And the last six page reads that still ask an outside source (SRC-1; `waiting DC3` in
  server/tests/get_lookups.txt; the seventh, a Bandcamp album's view, is in the point-release list): a record's cover and its
  list of covers, a release group's cover, a Bandcamp album's cover, a Bandcamp track's details and an artist's Bandcamp
  preview. Each shows what is kept, its lookup a job. M.
- **Cratarr across devices and machines.** Cratarr peers ([0103](decisions/0103-cratarr-peers.md)), pairing by QR code,
  the MCP server ([0090](decisions/0090-mcp-server.md)) and its write tools (from 0.20, the owner 2026-12-10), worker processes on other machines; downloads wholly the device's own, so
  another server's behave as Cratarr's. A path mapping for another server whose paths don't lead to Cratarr's folders by
  themselves ([0044](decisions/0044-folders.md) point 5; kept, the owner, 2026-12-25). S. The app no longer sends Cratarr a play
  of Local, which the server drops today ([0052](decisions/0052-local-library.md)). S.
- **Writing to files.** Writeback of what Cratarr knows into the files, and new outside sources behind 0.19's interface.
  Health names the albums above their library's quality limit, each with its fix ([0096](decisions/0096-libraries-equal.md);
  the owner's for 0.16, lost from this list on 2026-11-27). M.
  Its comparison of a file's words with Cratarr's splits by the library's encoding, not `flat`'s ";" alone (the owner 2026-12-02:
  "Dub, Reggae" would read as differing from Dub and Reggae). Until it lands Settings offers types and years alone: the
  switches for genre, style, mood and tags are hidden, their choices kept (the owner, 2026-12-24, by question). Renumber waits
  with it.
- **Audiobooks.**
- **The job runner simulated** (the owner, 2026-12-14, by question): the runner, its clock (taken already) and its
  scheduler under a seed, a failure replayed exactly (deterministic simulation, as FoundationDB's and TigerBeetle's), where
  the hangs and the memory ceiling were found by hand; proven so far for databases, not yet for applications like this.
- **Component refactoring** (the owner, 2026-12-16, by question, into this list): the page's components refactored
  so the styles they share live once, in shared parts and classes, not copied from component to component. Its measure
  is the clones check's own: the components' styles were 9.09% duplicated on 2026-12-16, against 1.57% for all code, and
  the clones list shrinks as it lands. Page only.
- **The browser suite on the coverage map:** the page's components are listed apart there, as no node test loads them and
  what the browser suite runs of them is not measured. S.

## Soulseek in Cratarr, not through Lidarr (explored 2026-10-31)

The owner: "I want to explore whether it's time we left SoulSeek in the hands of Cratarr altogether instead of using
Lidarr. But I'm not sure about this." Decided 2026-11-02: the first way below, *Cratarr does Soulseek, Lidarr stays*,
in 0.15. Only the bulk intake of missing
tracks below is being built (the owner, 2026-10-31: "Bulk search, you approve").

**What happens now.** Lidarr keeps the wanted list (its monitored artists and albums, Cratarr's Requests among them)
and grabs through qBittorrent and, via soularr, through slskd. soularr picks a whole folder from one Soulseek user by
its name and hands it to Lidarr, which imports what lands, unchecked. Its 72 hours to 2026-10-31: about 40 albums
imported; 34 albums failed outright after retries (half of them Brahms: "Ein deutsches Requiem op. 45" and "A German
Requiem" are one work under many names), 6,869 enqueues and 945 folder looks refused by users gone or unwilling, 109
downloads broken off. Cratarr's own Requests did fine: all 82 approved arrived, within six days.

**What Cratarr would do instead.** Search by MusicBrainz release, recording by recording, as single-track intake
(0080) does now: a folder chosen because its files are the release's tracks (title and length), not because its name
looks right; every file gated (decoded whole, the recording's length, AcoustID at 0.9); into Incoming (0034), where
the owner keeps it, never straight into Music. The administrator approves what is fetched, many at once (the bulk
intake below), so March 2026's unattended batches cannot happen again.

**Two ways.**

- *Cratarr does Soulseek, Lidarr stays.* soularr goes. Cratarr takes Lidarr's wanted albums (Lidarr's API) and its own
  Requests, and fetches them from Soulseek its way. Lidarr keeps watching artists for new releases and grabbing
  torrents. The smaller step, and the same engine as the bulk intake of missing tracks.
- *Cratarr replaces Lidarr.* Cratarr also watches artists (MusicBrainz's new releases) and grabs torrents. Lidarr and
  soularr go. Several versions of work; Lidarr does those two things well.

**Catches.**

- Soulseek manners: one search at a time, paced; never a chat room (the owner's rule); slskd's own limits (its 409s
  when searches pile up).
- AcoustID's rate (three lookups a second) paces the gate on a big batch.
- Lidarr's own folder (`lidarr-music`, 813 albums) is not in Health's checks or the missing-tracks pass, which look
  at Music only; if Cratarr fetches, where its albums land decides what Health sees.
- Found while looking: Cratarr's analysis says "no sound" for Roll the Dice (2010), whose MP3s play fine (−15 dB);
  the decoder gets no frames from them (a large cover in the tag, perhaps). To be fixed on its own.

**Next after 0.13 (the owner, 2026-11-01: "Yes this comes next, first we move to release").** Searching Soulseek
needs no MusicBrainz; judging what was found does: a reference says which tracks and lengths the release has.

- *Three references, in turn:* MusicBrainz, then Discogs (its track lists, not only its genres), then Bandcamp (an
  album page's own track list and lengths, as Cratarr already reads it for playing, 0071; strong for independent,
  electronic and digital-only releases). One that agrees on the track count and each length is the target. Bandcamp
  is found through its search box's answers only, so a match counts only where the tracks agree; Cratarr keeps its
  own link to the page.
- *Checked without a reference:* each file decoded whole, lossless where it says so, no clicks or clipping; track
  numbers without gaps or doubles; one album, album artist and year in every file; the folder's name as the tags
  say; every track from one Soulseek user's folder (a mix was March 2026's mark); AcoustID per track (the right
  recording under its title); already in the library or not.
- *The hand check, where no reference agrees:* one intake card per arrival on the review sheet's pattern (0092):
  cover, where it came from, format, the tracks with their lengths, each check green, amber or red with its one
  sentence, and per track a small waveform and play buttons for its start, middle and end (seconds per album, not
  a whole listen). Keep, Replace or Delete; nothing moves or is written before that yes. All green with AcoustID
  agreeing: offered with Keep ticked; amber or red: left open with its reason. A record checked by hand is its own
  reference for its type and year after.
- *One Health item for the references of every indexer* (the owner, 2026-11-01): "References", across MusicBrainz,
  Discogs, Bandcamp and AcoustID, never one item a source. Its entries: a record no reference agrees with (its
  type, year and completeness rest on its files alone; paste a link, or "checked by hand", the record then its own
  reference); references that disagree (track count, lengths, year side by side; the owner picks the one that
  counts); a reference found by guessing (Bandcamp's search box, MusicBrainz without an id in the files), shown
  once to confirm. Open, a record shows a row a source, agreeing, missing or differing, and what each says. What
  would change the files goes through the review sheet (0092).
- *CLAP, maybe, never with certainty* (the owner, 2026-11-01: "possibly but not with any certainty"): not a reference
  (it knows a sound, not a track list), at most an amber hint where AcoustID knows nothing: a track that sounds
  unlike its album, a "Classical" that sounds like house. Never red, never blocking; only if AcoustID turns out to
  miss too much. AudioMuse runs after import, so in Health, not on the intake card.
- Mockups of the intake card first, then the server's checks and references.
- *All of it in 0.14* (the owner, 2026-11-02): Discogs' and Bandcamp's track lists and lengths as references, not only
  MusicBrainz's; a record checked by hand its own reference for its type and year; references that disagree side by
  side, and one found by guessing confirmed once; where a record came from for Lidarr and Bandcamp too.

**From SoulSync and DroppedNeedle (reviewed 2026-11-02).** The owner's rule:
0.14 stays light, only truly helpful bug fixes; the rest into 0.15 or 0.16, 0.17 only for a very good reason. Never
anything in without the owner's tick (0080); never a chat room.

- *0.14: nothing.* gapfill's two bugs are not Cratarr's: a refused enqueue fails the item at once (slskd's status, its
  failures, no batch: `slskd::fetch`), and a transfer slskd dropped fails it at the next read, every 2 s (the batch
  gone or empty is an error in `track_fetch::follow`), not after the 45 minutes. What gapfill guards, Cratarr's add
  already does: never overwriting (a file there already refuses), decoding whole, the length measured on the file
  against the recording's, AcoustID, copied in under a hidden name then renamed (no move across filesystems half
  done), a replaced track to the trash first and an Undo.
- *0.15, with the bulk intake (0096: a library's fetcher is a setting):* on to the next candidate when a peer refuses,
  errs or keeps it queued too long (its own queued limit, now one 30 minutes); a read of slskd that fails once is not
  the end of a fetch (today it refuses it and leaves slskd's download running, its file in slskd's folder); the
  intake's state on disk (in memory today: a restart forgets it); the peers that failed remembered per record; a
  ladder of searches (record and year, the title stripped, the main artist only, wildcards for artists Soulseek's
  server filters, none twice); a ladder of retries for missing tracks (none after 0 or 1 failures, 4 hours after 2, a
  day after 3, a week after 4 and more; never given up; Search now overrides; a time that cannot be read counts as
  due); each file set aside with why.
- *0.16, with each user's own music (0084):* the intake per library, each user's own and their room. Maybe a whole
  track's spectrum beside the 16 kHz gate (SoulSync's own detector is too crude to copy).
- *Not planned:* other sources (Usenet, streaming).
- To read again when building: DroppedNeedle's thin slskd client (429: one search or enqueue at a time; a circuit
  breaker; a test that keeps Soulseek's protocol out of the app) and SoulSync's retry backoff and quarantine (a JSON
  note beside each set-aside file).

## External library

Taken up for 0.12 as modes per server (the runway above). What follows is the plan as it stood. A friend's Cratarr is
the exception since 2026-11-04: a library of your own server, shape A below ([0103](decisions/0103-cratarr-peers.md)).

Another music server's library played in Cratarr's app directly: an OpenSubsonic server, a Jellyfin, through the same
kind of adapters Cratarr's own sources use (0005).

- Waits for: the thin-client model. Today another server's music reaches the app only through Cratarr's server, as one
  of its sources.
- Catches:
  - The app would need its own adapters, its own sign-in for each server, and a library view that isn't a server page.
  - Queues, Play On and the history are held by Cratarr's server (0033). A track that only the phone can reach can't be
    handed over to another player, and its plays are not counted where the rest are.
  - Crates, playlists and analysis (0024, 0002, 0035) work on what the server catalogues. An external track would have
    no tempo, loudness or waveform unless the phone analysed it.
- What is new about it (2026-10-28): Cratarr's server already reads Jellyfin and Subsonic sources (0005, 0032), but
  those name files Cratarr sees on its own disks. An external library is music Cratarr cannot see as files, such as a
  friend's Navidrome, or one's own Jellyfin in another house.
- Two shapes (the owner, 2026-10-28: "just exploring for now", nothing chosen):
  - **A. Through Cratarr's server.** The other server is a remote source. The server reads its catalogue through its
    API and relays its streams (Subsonic `stream`, Jellyfin's universal audio). Everything that needs the server keeps
    working: mixed queues, Play On, Home Assistant, the history and scrobbles, crates over its tags, downloads, Radio
    and Autoplay. Waveforms, tempo and loudness could come from streaming each track once (opt-in, it costs bandwidth).
    The cost is two trips for the music (the other server to the NAS, then to the device), which matters on mobile data
    away from home. It keeps the thin-client model ("server first").
  - **B. In the app directly** (the plan as first written). The app has its own adapters and a sign-in per server,
    in a mode of its own, as local mode (0052) is. It works where only the phone reaches that server. It loses what
    local mode loses: Play On handover, Cratarr's history, crates, analysis, Home Assistant. It also needs library
    views that are not the server's pages.
- Settled (the owner, 2026-10-28): "because of our heavy feature set, we will offer extra servers only as modes". No
  combined library across servers, ever: each extra server is a mode of its own.
- The owner's lean before that (the same day, after "what fundamentally blocks one combined library?"): **different modes**, each
  server its own mode beside Cratarr's and Local, never mixed. That avoids matching one album across servers, mixing
  each server's user data, and queues holding tracks the next player cannot reach. Still open: whether a mode goes
  through Cratarr's server (shape A, with its queues, Play On, history and Home Assistant) or only through the app
  (shape B).
- Many servers, each its own mode (the owner, 2026-10-28): "possibly 2 Cratarr servers, 1 Jellyfin and also 1 local
  (never more than 1 local)", each separate.
  - The app holds the list, with a sign-in per server, and the mode switcher shows it (as Cratarr / Local now):
    in that example four entries, switched between as the two are now.
  - A Cratarr server's mode is that server's own pages, with its queues, Play On, history and Home Assistant. Each is
    its own origin, so their kept copies and storage never mix.
  - One queue per mode, and one mode sounds at a time: switching pauses the other, as Local does. Downloads are kept
    per server.
  - Catches:
    - A Jellyfin has no Cratarr pages. Its mode needs the app's own copy of the page with an adapter (shape B), which
      also lets the app work with no Cratarr server at all.
    - Two Cratarr servers may run different versions: the app's bridge must hold with either.
    - Settings split: the device's own (output, Start and stop, the tape, levelling) shared; Home, appearance per
      server.
    - The app is a Play On player on each Cratarr server: a play started from one switches to its mode.
    - Android Auto browses the current mode, or offers the modes as top folders.
    - The installed PWA stays one server's: it cannot switch origins or read the device's files.
- Open either way:
  - Whose favourites and plays they are: Cratarr's user data, the other server's stars mirrored (as Jellyfin's), or
    both.
  - Playlists are `.m3u` files of paths: an external track needs an entry form of its own.
  - Tags: only what the other server's API gives (genres, year, sometimes BPM).

### All servers in one library, on the device (explored 2026-10-31)

The owner, 2026-10-31, on the settled "modes only": the point of a merged library is one person with several unrelated
servers (a friend's Navidrome, one's own Jellyfin elsewhere, a Cratarr), merged on their own device, where no one
server can reach the others. Not decided; written down as the step after modes.

- How: the app signs in to each server and keeps each library's index on the device (a Cratarr server's by its change
  log, 0085's third step; a Jellyfin's or a Subsonic server's by their APIs). "All servers" is one more mode, the union
  of the modes' indexes, each record marked with its server's dot. Search, the filter and crates run on the device
  over it (the shared Rust core, the matcher); the queue is the device's (0085's fourth step); each track streams from
  its own server, and what is done to it (a favourite, a rating, a play, a playlist edit) goes back to its server.
- Graceful degradation (the owner's rule: nothing shown that cannot be consumed, nothing offered that cannot be
  upheld): each track carries what its server can do; its menu offers that, and a selection across servers what all
  of them can.
- What a track from another server goes without:
  - handing over: Play On, groups, Home Assistant, a server's queue for Android Auto hold only a Cratarr server's own
    tracks; a queue that mixes servers plays on this device, and offers no Play On;
  - the sound: Sounds like, Radio, Autoplay, the similar lists, AudioMuse's facts and the tempo; crates on those match
    only analysed tracks. Within its own server, that server's mix can stand in (Subsonic's similar songs, Jellyfin's
    Instant Mix), never across servers;
  - waveforms, snippets and the tape's own view until it has played here (the device can draw them as it plays);
  - one history: each play goes to its own server, so Cratarr's Insights, its week and its graves see Cratarr's tracks;
  - playlists across servers: no server holds one, so those are the device's alone;
  - one copy: an album on two servers shows twice, folded into one where both give its MusicBrainz release;
  - the library's care: Health, Discover, Requests, release types, Classical and its works, the Edit sheet.
- Only in the apps (Android, desktop): a browser page holds one origin's sign-in.
- It ends the thin client in that mode: the app answers the page's library itself, from its indexes.
- Order: modes per server first (each needs its adapter, its sign-in and its index on the device); then All servers
  as a view over them, after the device index and beside the queue moving to the device.

**Scrobbling from the device** (the owner, 2026-10-31: "scrobbling should indeed move to the device! This also makes
more sense privacy wise"): the device that plays a track tells ListenBrainz and Last.fm itself, its own queue of them
kept while offline (Last.fm takes them up to 14 days late, ListenBrainz any time). So it works the same for every
server's tracks, and the server never sends anyone's listening out nor holds the services' keys. Today the server
does it (0068's outbox, Connections). Settled the same day (the owner, question set), for 0.13 with modes:
- Each user's choice: **from each device** (the start) or **through the server**, to sign in to a service once and
  have it everywhere. Through the server, the devices hand it their plays of every server's tracks (the track's
  artist, title, album and when), which it scrobbles as now.
- Subsonic apps and Kodi, which play from Cratarr without Cratarr's app, follow the user's choice: through the server,
  it scrobbles them as now; from each device, the server holds no keys, and those apps scrobble themselves.
- Catches: from each device, a sign-in to each service on each one; a play told once, by the player that sounded it (a
  group's leader, not its followers); the switch between the two neither losing a play nor telling one twice.

## Local library

The phone's own music files, played in Cratarr's app beside the server's.

- Taken up (2026-10-19) as [0052](decisions/0052-local-library.md): a local mode of the app, never mixed with Cratarr's
  music. What follows is the plan as it stood.

- Waits for: the thin-client model, as above.
- Catches:
  - Reading the phone's files needs Android's media permission and an index of its own on the phone.
  - The same split as the external library: queues, Play On, history and crates live on the server, the files on the
    phone. Mixing both in one queue means a queue the server can't fully play elsewhere.
  - Not the same as kept tracks (0038): those are the server's tracks copied to the phone, and stay the server's.

## CarPlay

Cratarr's player in the car, on an iPhone.

- Waits for: an app on iOS. Cratarr has an Android app only (0031).
- Catches:
  - CarPlay shows an audio app through Apple's own list and now-playing templates, not a web page. The thin client's
    pages can't be its face in the car: the browsing would be native.
  - An audio app on CarPlay needs Apple's CarPlay entitlement for it, asked for and granted per app.
  - Android Auto, the counterpart on Android, was taken out of the app with the rest of Jellyfin's extras (0031).
    It is designed again and waits for a car or head unit that runs it (0055: the owner's tabs, voice and start; the
    car's JVC unit does not), and would come before iOS: Android Auto browses through a media library service
    (Media3), the kind of service the app's player already runs in.

## A chosen output while following a group

This device's chosen output (0033, amended 2026-10-19) applies when it plays alone or leads a group, not when it follows
one: then Snapcast's own player makes the sound, and the Snapdroid build Cratarr ships (v0.29.0.2) opens its Oboe stream
without a device. The owner (2026-10-19): "for later, if ever".

- What it would take, as looked at then:
  - The change is small: snapcast's `client/player/oboe_player.cpp` (v0.29.0) builds its stream with no `setDeviceId`;
    passing the `--soundcard` option's index there (and the app giving it the chosen output's id, restarting the player
    when the choice changes, as it does for a group change) is about ten lines.
  - The work is building snapclient ourselves instead of taking Snapdroid's: its build is Gradle with CMake 3.22.1 and
    NDK 27.2, snapcast as a submodule, and eight prebuilt dependency AARs from badaix/snapcast-deps v0.29.0 (boost,
    flac, oboe, ogg, opus, soxr, tremor, vorbis). Building arm64-v8a only would do for the tablet and the phone.
- Catches: GPL-3.0, so the patch stays in the repo with the source offer; our own build to keep up with Snapcast (or the
  patch offered upstream); a test by ear on a device following a group.

## One similarity for playlists and crates

Radio, Autoplay and "more like this" each found similar music their own way from a playlist, a crate or a track
(0036's profile: shared playlists, artists, genres, tags, era and AudioMuse's sound, 0054). The owner (2026-10-23): "we
should consolidate playlist and crate similarity into a unified module or path later on. We'll handle this after all
AudioMuse analysis is done."

- Done in 74.x (2026-10-23): one path, `similarity` (signals, rarity, middle and spread, the listener's Similar by),
  for the radio, Sounds like (a track's, an album's, your week's), and the similar albums, playlists and crates at a
  list's foot; the radio and the crates read a track from the same facts (`crates::Facts::like`).
- Left, and no longer waiting: AudioMuse's analysis of the whole library (with CLAP) finished on 2026-10-29 and is in
  Cratarr (31,687 tracks): weighing the signals (all equal now, or the listener's order), CLAP text search (the owner:
  "Yes, later", a design talk first), steering the radio by mood and energy, the closeness graph last.
- Seen so far: a crate's Start radio seeds from 300 of its tracks (drawn by the server since 73.2) and leaves the seed
  out; a broad crate (Unlisted, 16,000 tracks) makes a blurry profile. Play as radio (only the crate's tracks) is a
  different path again.

## AudioMuse-AI inside Cratarr, for bigger servers

AudioMuse-AI's analysis (0054) comes from separate software: its own containers and Postgres on a stronger computer,
its results handed over as a file. The owner (2026-10-24): having Beat This! and AudioMuse "opt in integrated would be
nice though for people running bigger servers". Beat This! has that now (`CRATARR_BEAT_THIS=on`, 0049's amendment of
2026-10-24). AudioMuse-AI is a larger step.

- What it would take: its models (MusiCNN for style and the sounds-like vector, CLAP for moods) run by the server
  itself, through tract or an ONNX runtime as Beat This! is, a file at a time behind the analysis' single turn, and
  only when asked for (an environment setting, off by default).
- Why it waits: CLAP alone needs far more memory and time per track than the NAS can give (a 768 MB server already
  could not hold Beat This!'s 650 MB); the models' licences and sizes have to be checked; the separate route works.
- The catch: the results must match the separate route's, so a library analysed one way and new music the other way
  stay comparable.

## Home offline, and Home in local mode

Home's sections are the server's (the owner, 2026-10-24: chosen there under one set of rules, no album without a cover,
no artist without a biography). Two cases are left without one, and the owner accepts the experience differing where
the limits are real, as long as it degrades gracefully:

- **Offline, with a server:** the app keeps the last Home it was given and shows it without a connection, what is not
  on the device marked and not playable. One implementation, the server's; the device only remembers.
- **Local mode (0052):** a different library, the phone's own, which the server never sees, so nothing it said
  applies. A smaller Home of its own, worked out on the device from what the device knows: the newest by date added,
  what was played here, favourites. The moment, Grave digging, Sounds like your week and Artists to explore need the
  analysis, the listening history or biographies, which only the server has: left out. In Settings › Home they show
  unavailable there, not switched off (the owner, 2026-10-24): greyed, "Needs your server", not to be switched on in
  local mode, and the account's own choice for them kept, so with the server again Home is as it was chosen.

## Requests: Want for everyone, in a queue (0.9)

Discover's Want sends an album to Lidarr (0069). The owner (2026-10-24): for someone not an administrator it should not
reach Lidarr directly, but go into a queue "the way Seer works"; to come in 0.9. Until then Want is an administrator's
(the server refuses anyone else's), shown unavailable to others.

Overseerr's and Jellyseerr's model (MIT; their code is TypeScript for films and series through Radarr and Sonarr, so
the design is taken, not the code, and they are credited): permissions per account (Request, Auto-approve, Manage
requests); a request's own status (pending, approved, declined with a reason) beside the album's (requested, being
fetched, partly there, in the library), which the requester sees on the album; the administrators' queue (approve,
decline, many at once), "3 requests waiting" in Health; limits per account if wanted (so many a week).

The owner, the same day, for 0.9 too: "surface the monitor of Lidarr in Cratarr to see what is currently being
monitored". Lidarr keeps the monitored albums it has not found yet (its Wanted, `/api/v1/wanted/missing`) and what it
is fetching now (`/api/v1/queue`): shown in Cratarr beside the requests ("Lidarr is looking for these"), each with how
far it is, so the queue and Lidarr's own watch read as one.

What Lidarr is for Cratarr (the owner, 2026-10-24): an acquisition engine, a want list on MusicBrainz plus a
search-and-import pipeline that drops albums into Incoming; Cratarr is already the curator around it (the library,
Incoming's Keep, Delete and Replace, upgrades, covers, Discover deciding what is wanted). Music also comes from other
sources than Soulseek, so Lidarr stays. The owner liked the intermediate step: in 0.9 **Cratarr keeps the want list and
each request's status itself, and Lidarr is one way of carrying a request out**, behind an interface another could take
(slskd directly, say) without the requests, their queue or their statuses changing.

## Listening before Want: Bandcamp

The owner, 2026-10-24, after first deciding against it and then reading GitHub's rules (no rule against software
using another service's public pages; Bandcamp's streams carry no copy protection; NewPipe, Bandcamp support
included, has long been on GitHub): "I do want to include this. Most definitely." A Discover suggestion on Bandcamp
plays as a preview in Cratarr's own player, never counted as plays nor scrobbled: each album page lists its tracks'
streams (NewPipeExtractor's Bandcamp part, GPL-3.0-or-later, ported to the server with its notice; a browser may not
read the pages, the server can). A decision (0071) to be written first.

## Genre territories on Insights' Map

The owner, 2026-10-24, from a ChatGPT conversation they shared: the playlists' map (Insights › Map, decision 0065)
gets genre territories, like a political map. Each genre is an area drawn around the playlists where that genre makes
up much of the music, so islands, holes and enclaves (a pocket of electronic inside rock) come out by themselves. A
mock-up was made (artifact UJ4zeUZEZPw2pcUie2D25B; geometry from scratchpad `territories/geo.py`: each genre's outline
is the 0.5 contour, by marching squares, of a Gaussian field weighted by the genre's share in each playlist, only
playlists with a share of 0.25 or more counting). The owner: "Yes, it looks fine." Built in 0.9.8 (2026-10-26,
lib/listening/territories; the per-playlist `shares`): the Map's points no longer move (the owner: "no node movement, a real
map"; pan and zoom stay), the six genres follow the Map's filters, a legend tap shows one, a tap inside one highlights
its playlists, and the Map fills its page with nothing to scroll.

Decided (the owner, 2026-10-24): a playlist's genres come from its tracks' genre tags (counted per playlist; not
MusicBrainz's genres, not AudioMuse's styles); the territories are a switch on the Map, off until turned on; the top
six genres are drawn, each its own colour (the palette's categorical order), the rest no territory.

## The track map (explored 2026-11-04)

The owner, 2026-11-04, after a screenshot of Kima Hub's vibe map: "I really like this concept." Every track in the
library drawn as a point, close to the tracks it sounds and feels like, so the library can be seen and walked through.
Insights › Map (0065) draws the playlists today, with genre territories (0.9.8); `plans.md`'s "One similarity" entry
already names "the closeness graph" as what is left. Not decided and not being built: each step below becomes a
decision when the owner takes it up. When: first "probably 0.17 work" (the owner, 2026-11-04), then, the same night,
"the least important" of the ideas: 0.17 took others (the runway above), and the map comes later.

**Learned from Kima Hub** (github.com/Chevron7Locked/kima-hub, GPL-3.0, read 2026-11-04;
`backend/src/services/matching/map.ts`, `mapLayout.ts`, `mapCompute.ts`): the map's neighbours are its similar-tracks
formula's own (15 per track), laid out by UMAP in 3-D from a start on the data's main axes with a fixed seed; the
library is laid out once, when its analysis has settled; after that each new track is placed among the others by
umap-learn's transform rule and nothing that has a place moves; a full layout again only when the formula's version
changes. Colour comes from turning the map onto calm–energetic and sad–happy, averaged over each track's 50 nearest.
Its weak spot: it never lays out again for growth, so a library that changes a lot drifts away from its first layout.

### What holds the map together

- **One similarity.** The map's neighbours come from `similarity` (server/src/similarity.rs), the radio's and Sounds
  like's own signals, so tracks drawn together are tracks the radio would play together.
- **A real map** (the owner, 2026-10-26, of the playlists' map: "no node movement, a real map"). Positions are stored
  on the server. Nothing moves except in a redraw the owner asks for, and a redraw is turned to fit the last one, so
  places stay where they were remembered (the "mental map", Misue et al. 1995).
- **The map is for looking, the similarity for choosing.** Distances across a UMAP map are not reliable (Chari &
  Pachter 2023; Distill's "How to Use t-SNE Effectively"): what plays (Song Path, Blend, a region's crate) is chosen by
  the similarity, with the map only saying where to look.
- **The server works it out, the page only draws it** (as Kima, as the playlists' map).

### Steps, each useful on its own

**0. Spike, nothing for the page.** On the dev instance, from production's data (0093):
- The 15 nearest neighbours of each track with a sound vector (AudioMuse's 200 numbers, 0054, plus feel and genres
  as `similarity` weighs them). Time and memory measured on the server (one core, lowest priority) and on a desktop
  beside AudioMuse. Scoring every pair of 30,000 tracks is about 450 million pairs; if it is too slow, an approximate
  index (HNSW, Malkov & Yashunin) or NN-descent (Dong et al. 2011, what umap-learn uses).
- UMAP layouts in 2-D and 3-D, written to a file and drawn as still pictures, with the genre territories over them,
  beside AudioMuse's own map (`app_map.py`) as a baseline. The owner looks at them.
- How stable it is: the same layout with five seeds, and with 2 % of the tracks taken out, each turned onto the first
  (orthogonal Procrustes, Schönemann 1966). Two numbers: how many of each track's 15 neighbours on the map stay the
  same, and how far points move after turning. They decide whether turning is enough or a redraw must start from the
  old places (below).
- The layout code: umap-learn's method (McInnes et al. 2018) step for step, as Kima did in about 600 lines; a Rust
  crate if one is sound and deterministic. Kima's code may be adapted with credit (GPL-3.0 into AGPL-3.0, 0029).

**1. The map, stored.** Server only.
- The catalogue keeps each track's place (x, y, and z if 3-D), whether it was laid out or placed, and the layout it
  belongs to; a layout keeps its version, seed, date, size and colour frame. `MAP_VERSION` is raised when the
  arithmetic changes, as `READER_VERSION` is for tags.
- First layout once the analysis has settled. A new track with a sound vector is placed at once: it starts at the mean
  of its neighbours' places and is settled among them, the others fixed (umap-learn's *Transforming new data*).
- A track with no sound vector yet (new music before AudioMuse's next pass) gets a provisional place near its
  album's and artist's tracks, marked as such, and moves to its real place once AudioMuse has heard it.
- A gone track keeps its place until the owner has reviewed it in Health (the owner, 2026-11-04: missing tracks are
  for manual review only).
- **Redraw, only when asked.** Health says how much of the map was placed since it was drawn ("4,100 of 35,800 tracks
  placed since the map was drawn"), and offers Redraw once 20 % of it was placed after the layout. A redraw starts
  from the old places (the idea of umap-learn's *AlignedUMAP*; Kobak & Linderman 2021: the start decides the big
  shape), is turned onto the old layout, and the old layout is kept for Undo (0026).
- `GET /api/map`: places, colour and the few fields a point needs, compact.

**2. Tracks on Insights › Map.** Tracks beside Playlists. 2-D first, drawn in WebGL (the visuals' engine, 0057) so
30,000+ points stay smooth on a tablet; 3-D later.
- Colour by feel (Kima's turn onto calm–energetic and sad–happy), by genre territories (lib/listening/territories, drawn around
  tracks instead of playlists), by energy, era, or listening.
- Each mood's or genre's name at its densest pocket. Search flies to a track; the playing track is marked; tap opens
  the track's card.

**3. Tools on the map**, each its own step. First Song Path and Layers; the others after:
- **A region is a crate.** Drawn around part of the map, it is an unsaved crate (0061), and can be kept; a kept one
  keeps the region, so new tracks placed inside it join.
- **Every queue on the map.** Cratarr holds the queues (0033): each player's queue drawn as a line from track to track
  (Kima draws only its own), so listening along (0079) and sync play's groups can be seen.
- **Song Path.** Two tracks, and a path of tracks between them: evenly spaced steps along the way, each filled by the
  closest unplayed track by the similarity, an artist never twice in a row; as a queue, a playlist or a crate. Cratarr's
  own tempo and key could keep the steps smooth.
- **Blend.** "Like these, not like those": 0088's Sounds like seeds with a "not like" side, as a crate rule.
- **Layers.** What was played over the period; parts of the library never visited; Incoming albums placed where they
  would land, before Keep; each user's own music (0084).
- **Words.** CLAP text search lighting up a region (already "Yes, later", design talk first). Needs CLAP's text model:
  on a desktop with AudioMuse, or on the server within its memory (to measure).
- **A visual.** A module that flies the map to the playing track.

### Not taken

- Downloading music for the map or for Discover (nothing reaches the library without being heard first: Incoming, 0013).
- A redraw nobody asked for.
- Map distances choosing music.

### Decided (the owner, 2026-11-04)

- **2-D first**, 3-D later. The spike still makes a 3-D layout to look at.
- **A provisional place** for a track with no sound vector yet: near its album's and artist's tracks, marked
  provisional, moved to its real place once AudioMuse has heard it.
- **Redraw offered at 20 %**: once a fifth of the map's tracks were placed after its layout. Never by itself.
- **A region crate keeps the region**: new tracks placed inside it join.
- **First tools: Song Path and Layers.** Region crates, queues on the map, Blend, words and the visual wait.
- **Where the neighbour pass runs: measured first.** The spike times it on the server and on a desktop; the server
  if it fits at lowest priority within its memory limit, else the desktop beside AudioMuse.

### Sources

- McInnes, Healy & Melville, *UMAP* (arXiv 1802.03426); umap-learn's documentation: *Transforming new data*,
  *AlignedUMAP*, *Parametric UMAP*, *Reproducibility*.
- Kobak & Linderman, *Initialization is critical for preserving global data structure in both t-SNE and UMAP* (Nature
  Biotechnology, 2021).
- Schönemann, *A generalized solution of the orthogonal Procrustes problem* (Psychometrika, 1966).
- Misue, Eades, Lai & Sugiyama, *Layout adjustment and the mental map* (1995).
- Chari & Pachter, *The specious art of single-cell genomics* (PLOS Comp. Biol., 2023); Wattenberg, Viégas & Johnson,
  *How to Use t-SNE Effectively* (Distill, 2016).
- Dong, Charikar & Li, *NN-Descent* (WWW 2011); Malkov & Yashunin, *HNSW* (arXiv 1603.09320).
- Pampalk, *Islands of Music* (2001): the classic music-library map.
- Kima Hub's map code (above); AudioMuse-AI's `app_map.py`.

## One index for the whole library (explored 2026-11-07)

A server browsed on a library of 34,000 tracks holds about 490 MB, and 262 MB of that has a name: the crates' facts,
Spotify's matcher, radio's index, the alike list and the words. Each keeps its own copy of the whole library, an entry a
track, however few rows a page shows, so paging changes nothing here. At this size the trouble is not how fast a search
is, it is holding the library several times over. The figures below are estimates: each step is measured when it is built.

The steps, the biggest first:

- **One index.** Built once per library build and read by crates, radio, similarity and matching. Each keeps ids into it,
  not rows of its own.
- **Compact rows.** Words and names as integer ids from one table, the rows in one block rather than many small
  allocations, bitmaps for "the tracks with this tag". Fewer small allocations may also be what lets the allocator give
  memory back.
- **The bulky parts on disk.** The sound vectors in a flat, memory-mapped file: the system caches it and can drop it under
  pressure, so it counts far less against a memory limit. As 8-bit values, about a quarter of the size.
- **What SQLite can answer stays in SQLite.** Filters and text search, from its indexes and FTS.
- **Letting go.** What has gone quiet is dropped after some minutes, and one whole-library read runs at a time.
- **A budget.** A target for resident memory after browsing a library of a given size, checked on every preview. A setting
  for the quiet minutes only if a small server needs one.

Not taken: an approximate vector index such as HNSW, which adds memory where a plain scan of 34,000 vectors should take
milliseconds; a separate search engine; paging.

## Decisions out of the app (2026-11-07)

The app's Kotlin holds no decisions (`docs/explanation/architecture.md`), and today it still holds some. Each moves to the rules crate when
other work touches it, not as a project of its own: refactoring as part of the work, old and new side by side until the old goes.
Before a decision moves, shared cases pin what it does now, and both sides must answer them alike. One at a time. From now on
nothing new is decided in Kotlin, so the list only shrinks. Moved so far: `Radio.kt`'s top-up and inserts and `Repeat.kt`'s
next round (0.16), `Levelling.kt` (0.17).

| When | What moves | Why then |
|---|---|---|
| When the tape engine's gate passes | `StartStop.kt` retires for `deck.rs` | It can't go before the engine has proved itself: the two stand side by side until then |
| Not placed (was 0.17, not done) | The storage budget in `Kept.kt` and `Downloads.kt`, and scrobbling held against the page's | They go with the "no mobile data" setting, which touches the same logic |

## The References door (2026-11-07)

In 0.17, with the references work: MusicBrainz, Discogs, Bandcamp and AcoustID behind one door, as `docs/explanation/architecture.md` has it.
Today only MusicBrainz's turn goes through one, and the services are mostly called one by one.

## Parked

- **Deezer for artists' pictures** (the owner, 2026-11-19): an option much further down the line, noted only.
- **Slugs: names, not ids, where a person reads them** (the owner, 2026-12-03 ~23:45: "possibly unimportant and good much
  later"). The address shows an id (`#/library?view=album:cratarr/al-123`, `crate:7`), and so do shares. A slug per
  record, artist and crate, kept unique, the id only where two share a name, every old address still opening. First a
  survey of every place an id shows where a name belongs (addresses, shares, notices, the log's words, Health, exports),
  then one rule for how a subject is named, used everywhere.

Liked, not taken up:

- The visuals' VJ ideas: fused passes, a blur pyramid, the loop at a lower resolution, layers at half rate, an A/B
  crossfade between racks, ISF shaders, a meter of each module's cost.
- Discover's Weekly (a handful of records each week) and a pick of the day.
- A measured seek ("beat jump"): a seek snaps to its place in the measure, only where the beat grid (0049) passed its
  confidence gate, with bars from the downbeats and the time signature. Elsewhere, a plain seek.
- An equalizer behind the auto-gain button.
- The full-screen player's spacing: on some devices the waveform sits too close to the play row, so the cover gets
  smaller, with care.
- Giving back to MusicBrainz, very far down the line: a record Cratarr knows that has no entry there is offered back
  through MusicBrainz's own form, filled in for a person to check and send. Nothing writes to it unattended.
- The visuals' touch work, for their next round: a cable picked by touch (the canvas does not pan, and the one picked shows
  a finger-sized grip), a module's view listing its outputs and where each cable goes, and a line on a snapshot saying
  what it is. Begun on a branch of 2026-10-20.

Shelved by the owner: a live DJ mix between tracks (Auto DJ), and an MCP server in the desktop app.
