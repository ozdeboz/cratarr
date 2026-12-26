# The server

How Cratarr's server answers and works: what a request may do, how derived data is built and kept, who a piece of work acts for,
and how an install is upgraded. One rule at a time, each with its id (see [rule ids](README.md#rule-ids)) and where it comes from.

The budget every rule here serves (the owner's): a light route answers within 100 ms, every page's request within 500 ms at the
95th percentile on one CPU, and no request waits on background work.

## Derived data

Derived data is what Cratarr works out from the library rather than reads from it: the crates' facts, the similarity library,
Home's sections, a crate's selection, a playlist's similar playlists, insights, the health report, a device's index.

### DRV-1 Built by a job, never by a request

The crates' facts and the similarity library are built by a job of their own. A request that needs them gets the last complete
version at once and, where it is stale, a rebuild is begun behind it; the next request after the job ends gets the new version.
Before any version exists, the job runs at start, and a request meanwhile answers that it is being prepared, in the page's
existing waiting state.

From: the 0.18 speed work.

Also: S3.1 (the plan's scenarios).

### DRV-2 Rebuilds wait for quiet, and say why

A run of writes rebuilds once: when the writes have been quiet for 30 seconds, or every 5 minutes at most while they go on. A
rebuild for writes, harvested words or credits also waits for the later of 5 minutes after the last build and four times that
build's time, so it holds at most about a fifth of one CPU at any library's size. A new library build, a change of folders, tag
rules or marks rebuilds at once. Each rebuild logs how many files it read, how long it took and which input changed.

So a new arrival or a credit shows in crates within about 5 minutes.

From: the 0.18 speed work; the spacing, the owner, 2026-11-28 (by question).

Also: S3.2.

### DRV-3 One mechanism for every derived result

Every kind of derived data has a key (what it is for: its kind, the account, the look), a builder (a pure decision over what it
reads) and the stamps of what it was built from. The mechanism keeps the last complete result per key with those stamps; a
result is stale only when one of them moves. No kind keeps a cache of its own beside it.

Planned: 0.21. Kinds still keep caches of their own in the server's memory; each goes as its kind moves onto the
mechanism (DRV-7).

- **Given:** Home's "Jump back in" kept for an account, built from that account's plays at one stamp.
- **When:** another account plays a track; then the account itself does.
- **Then:** the first leaves the result current; the second makes it stale.
- **Never:** a kind keeping its own cache; a key built from anything but what is handed to it.

Also: J1.

### DRV-4 A request reads; only a job builds

Planned: 0.21.

A request for a derived result answers at once: the current result, or the stale one with a rebuild begun behind it, or
"preparing" with a build begun when none is kept. Onto this, in order: the device's index and the own index, insights, Home's
sections, the crates' selections, a playlist's similar playlists, the health report.

- **Given:** a builder held back, as a slow build would be.
- **When:** a request asks for its result, kept or not.
- **Then:** it answers within 50 ms, the old result or "preparing"; once the build ends, the next request has the new one.
- **Never:** a request building, or waiting on a build or its lock; a request's handle able to call a waiting read at all.

Also: J2, J4, S3.3, S3.4, S3.5, S3.6, S4.1b, S4.2.

### DRV-5 One build per key, within the memory there is

Planned: 0.21.

At most one build per key runs, and one waits behind it; asks in between join the waiting one. A stale key waits for its inputs
to be quiet, as DRV-2 says, unless a person's own change made it stale: then at once. A build first asks for the memory it needs,
and kinds whose needs together pass the room never build side by side. Each build logs its kind, key, why, its time and its
memory.

- **Given:** three asks for one stale key while its build runs.
- **Then:** one more build follows the running one, not three.
- **Never:** two builds of one key at once; a build that does not fit started anyway.

Also: J3.

### DRV-6 What is kept survives a restart

Planned: 0.21.

Kept results live in their owner's store with what they were built from. After a restart they answer at once while still
current, and are rebuilt behind where not.

Also: S3.7.

### DRV-7 Every derived index is kept in tables, built in order

The library's derived data is kept in tables, not memory, each built by a job (DRV-1 to DRV-6). Crates and filters run as SQL
over it, as Navidrome's smart playlists do. The indexes move onto it in this order: the served index first, then the device
index and the own index, insights, Home and the crates' selections, then radio's and similarity's indexes. The whole-library
turn then goes, as no request needs it (SRV-3).

The served index (`library.sqlite`) is built as a job and kept with the catalogue's version it was built from. Its columns that
only copy the catalogue's facts (an artist's name, its MusicBrainz id) are joined or stamped, never a second home. Its `artists`
table is renamed `artist_index`, so no table name means two things.

Planned: 0.21. The first half (0.19) is proven before this begins, and each index lands whole on its own.

- **Given:** an artist renamed in the catalogue.
- **When:** the served index is next read.
- **Then:** it shows the new name at once, joined from the catalogue, or is marked as built from the catalogue's older
  version and rebuilt behind.
- **Given:** the served index's first build not finished.
- **Then:** an app asking it is told "preparing", never an empty library.
- **Never:** a fact the catalogue holds kept a second time in a derived index; two tables in different files with one name; a
  request building an index; an index moved before the one before it has landed.

From: [0.20](../../versions/0.20.md)'s "Its second half" (the owner, 2026-11-29, 2026-11-30 and 2026-12-05).

## Who acts

### ACT-1 Who acts is always named

Every request past the access check, and every piece of Cratarr's own work (a pass, a schedule, a job, a signed link), acts for
someone named: an account, or Cratarr itself. With sign-in off, the access check names the owner's account, there and nowhere
else.

- **Never:** work acting for no one, left to each reader to guess what that means.

Also: A1.

### ACT-2 Handed on, never looked up

Who acts is handed to every reader that needs it, and to work handed on (spawned, run on the blocking pool, a job begun) as an
argument, so the compiler finds each place. Nothing decides by a value read from the running task.

- **Given:** a device asking for its offline facts.
- **Then:** the facts carry that account's plays.
- **Never:** an account's own data left out because its account was lost on the way.

Also: A2.

### ACT-3 Cratarr's own work sees what it is said to see

Cratarr's own work has an identity of its own, not the first administrator's. Each reader says what it gets: every account's
players, for instance, but no account's own data (plays, stars, crates, insights, Home), as it has no account.

- **Given:** Cratarr's own work.
- **When:** it reads the players, then asks for insights and Home.
- **Then:** it sees every account's players; insights answer none; Home is never kept under an account's key.
- **Never:** an account's work read as Cratarr's; Cratarr's own work kept under an account's key.

Also: A3.

## The server as a whole

### SRV-1 A request never waits on background work

What a request may call and what only a job may call are apart by type. Each store's reads go through its readers and its writes
through its writer, so a read on the writer does not compile. A request's handle cannot reach a job's waiting read.

- **Given:** a job holding the user data's writer through a long import.
- **When:** a page asks for the account's stars.
- **Then:** it answers within 50 ms, from a reader.
- **Never:** a request waiting behind a job's transaction; a read on a writer.

Also: H1, H2, H3, H4.

### SRV-2 Each piece of work holds the server it was begun for

Planned: 0.21 (moved from 0.19: 0.19 leaves 170 process-wide statics and 23 thread-locals, the job runner among them).

Work reaches the server it was begun for, handed to it, never a process-wide one. So two servers in one process, as tests have
them, never see each other's data, and what a server keeps is its own. The job runner is the App's, not the process's.

The first step is a census from the index of every process-wide static and thread-local, each sorted into one of two kinds. A
server's state goes into the App. What is truly process-wide (a pure cache of constants, a metrics counter) stays, with its
reason stated beside it. A guard fails a static or a thread-local that has no stated reason.

- **Given:** two servers in one process, each with its own job runner.
- **When:** one queues a library check.
- **Then:** only that server's runner runs it, and the other sees nothing of it.
- **Given:** a new `static` holding a server's settings.
- **When:** the guard runs.
- **Then:** it fails, naming the static: it has no stated reason.
- **Never:** a process-wide store of a server's state; a static or thread-local without a stated reason.

From: the plan's G items; the census's counts on 0.19 (2026-12-07). The owner, 2026-12-07: what is left of it is 0.20's.

Also: G1, G2, G3, G4, G5.

### SRV-3 Busy, said, past the cap

Requests run at most so many at once. Past that, a request waits a moment, then is answered busy (503, with when to try again),
never queued without end. Work that is heavy whatever the reads do (analyses, a build) still waits for the memory it needs. The
whole-library turn still holds every request; it goes once no request reads the whole library (DRV-7, planned: 0.21).

Also: J4.

### SRV-4 A change sent again is made once

A change sent with an `Idempotency-Key` is made once: the same key again, from the same account, for the same method and path,
gets the first answer back, marked as replayed. Kept a day in memory and 30 days in the user data where the answer is small. So a
device that lost an answer can send its change again safely.

From: [decision 0087](../../decisions/0087-offline-writes.md); the offline changes of 0.9.15.

### SRV-5 One spelling, on disk too

Planned: 0.21 (moved from 0.19, 2026-12-03).

The names Cratarr stores (its database files, their tables and columns, the keys in its API and settings) use American spelling,
as the documentation and the interface do. An upgrade renames them once in an existing install, as steps on each store's list
(SRV-12), in the same parts as SE2's tables (SRC-6), so each table is touched once. The apps change alongside. The saved column
orders' keys are renamed with them, and the one table's `saved_as` in the same step.

- **Given:** an install last run on 0.19, with `catalogue.sqlite`.
- **When:** 0.20 starts for the first time.
- **Then:** it is `catalog.sqlite`, its tables and columns renamed, every record, play, setting and saved column order kept.
- **Never:** two spellings of one name at once; data lost or left behind by the rename; a table renamed in one step and
  split in another.

From: the owner, 2026-12-02; moved to 0.20 on 2026-12-03 ([0.20](../../versions/0.20.md)'s *Interface text*: the renames'
upgrade step is the riskiest migration); the runway's 0.20 line (in the same parts as SE2's; the saved column orders' keys).

### SRV-6 Ready says whether Cratarr can work

`/api/health` says the server is up: it is open and always 200, and the container's health check stays on it, so a broken share
never restarts the server in a loop. `/api/health/ready` says whether every part Cratarr needs answers: 200 when it can work,
503 when it cannot. Anyone, signed in or not, gets that status, which is all a probe or a test needs. A signed-in administrator
also sees each broken part and why, the needed stores first, then the libraries by name. So does a health key.

A health key is a read-only key an administrator makes for a monitor, such as Cratarr's Home Assistant integration, as that
integration already has its own control key. It reads the health routes under `/api/health` and nothing else. It belongs to
no account and acts as nobody, so deleting a person never breaks monitoring. A monitor never signs in with a person's
password.

The parts Cratarr needs are its five stores: what it knows of the music, what it serves, the people's own data, their sign-ins
and the journal. Each switched-on library's folder is a part too. Every 30 seconds, off the request path, a probe opens each
store to read and asks it one question, and reads each library's folder. A part is broken after two failed probes in a row, so
one busy moment of the disk is no alarm, and whole again at its next pass. A library is not ready until its first pass over its
folders since the server started has ended, so nothing is built on a library half read. The answer is the last judgment kept,
never a probe run for the request. The other stores (artist info, Spotify, diagnostics, playlist sync, the visuals' signals)
take a feature away when broken. They are not judged here.

Planned: 0.21.

- **Given:** a switched-on library whose share is gone, and the other parts whole.
- **When:** two probes in a row fail to read its folder.
- **Then:** `/api/health/ready` answers 503. An administrator sees the library by name with the read's cause. `/api/health`
  still answers 200, and the server keeps serving the other libraries.
- **Given:** a fresh start, the stores whole, and a library's first pass still reading its folders.
- **When:** `/api/health/ready` is asked.
- **Then:** it answers 503, naming the library with "first pass not ended". Once the pass ends, it answers 200.
- **Given:** a needed store with no probe wired to it.
- **Then:** it is broken, "not checked".
- **Given:** a health key, and a library whose share is gone.
- **When:** a monitor asks `/api/health/ready` with the key.
- **Then:** it gets 503 with the broken library and its cause, as an administrator would.
- **When:** the same key asks any route outside `/api/health` (a record, the settings, a player command, a playlist).
- **Then:** it is refused, and nothing is read or changed.
- **Never:** a request waiting on a probe; one failed probe making a part broken; a needed part with no probe counted whole; a
  library counted ready before its first pass has ended; `/api/health` failing for a broken part; a library's path or a cause
  shown without an administrator's sign-in or a health key; a health key that reads or changes anything outside the health
  routes; a monitor using a person's password.

From: [0.20](../../versions/0.20.md)'s whole-stack health (the owner, 2026-12-04, the runway's triage: "`/api/health` fails when
a part Cratarr needs is broken, not only when the server itself is down"). The owner, 2026-12-07: a separate readiness route,
`/api/health` always 200; the status open to anyone, the parts and causes to an administrator and to a health-scoped, read-only
key. The owner, 2026-12-07 (by question): the health key belongs to no account. The owner, 2026-12-08: a library ready only once
its first pass has ended.

### SRV-7 A refused or failed answer says why, in the log

Every answer the server refuses or fails is logged at warn or above, on the router's one error path. The line carries the route's
template (never the path with its ids filled in), the status, the id of the record or item the route is about, and the cause
with each cause behind it. So a refusal is understood from the log, without reading the code.

Planned: 0.21.

- **Given:** a request to a record's route that Cratarr refuses.
- **When:** it answers 4xx or 5xx.
- **Then:** one structured warn line has the route's template, the status, the record's id and the cause chain. A guard test
  makes a route fail and reads that line.
- **Never:** a refused or failed answer with no line; a line with no cause or no id where the route has one; a route's own
  handler logging what the error path logs, twice.

From: [0.20](../../versions/0.20.md)'s production observability (the owner, 2026-12-07; the night's 25 refusals needed the
code read to be understood).

### SRV-8 Cratarr measures its own objectives

Cratarr keeps what it answers in memory, with no new container. For each route template it counts answers by status class and
duration, in 5-minute buckets for the last hour. One pure rule judges each objective over two windows: missed over the hour is
breached; missed over the last 5 minutes alone is burning; otherwise ok, with the hour's value. A window with fewer answers than
the least is not judged, so a quiet night's one error is not 50%. The defaults are one table:

- Error answers (5xx): at most 1% over the hour, with at least 20 requests.
- Response time: p95 at most 2 seconds. Streams, event feeds, a listen-in and a download are never timed.
- Each background pass (the library check, the crate facts job, Soulseek's round) finishes within its gap. Up to two gaps
  since it last finished is burning; beyond that, breached. A pass that never finished counts from the server's start.

`GET /api/health/objectives`, to an administrator signed in or a health key (SRV-6), answers each objective's verdict, its value
and window, and its top three offenders: the route, how many answers missed, and the last cause and id. Each verdict carries its
runbook's key. `/api/health` stays open and always 200.

Cratarr's Home Assistant integration polls the route every 60 seconds with its health key, as one problem sensor per objective,
and nothing of one house is in Cratarr. The automations notify through the one notify script after 10 minutes in problem. A
dead-man's switch alerts after 15 minutes unheard. Each alert (errors, slow, background late, unreachable) names a runbook kept
in the repo. The alerts only alert until they are proven.

Planned: 0.21.

- **Given:** 200 answers in the last hour, 4 of them 5xx, all in the last 5 minutes, from one route.
- **When:** the objectives are asked.
- **Then:** errors is breached at 20 thousandths over the hour, and that route is its first offender, with its last cause and
  id.
- **Given:** an hour with 10 answers, 1 of them 5xx.
- **Then:** errors is ok: too few answers to judge.
- **Given:** the library check, with a 30-minute gap, last finished 70 minutes ago.
- **Then:** its pass is breached. At 45 minutes it would be burning.
- **Given:** Home Assistant has not heard from Cratarr for 15 minutes.
- **Then:** the dead-man's switch alerts, naming the "unreachable" runbook.
- **Never:** a metrics platform or a new container for it; a stream's length counted as slow; an objective judged on too few
  answers; an alert with no runbook; a request waiting on the measuring; the objectives open without a sign-in or a health key.

From: [0.20](../../versions/0.20.md)'s production observability (the owner, 2026-12-07), within nas-infra decision 0002 (one
bus, no metrics platform, a runbook per alert, a dead-man's switch per monitor, alert-only until proven).

### SRV-9 0.20 opens what 0.18 and 0.19 wrote

0.20 opens data a 0.18.x or 0.19.x Cratarr wrote. Anything older is a required stop: 0.20 stops at start and leaves it
untouched, and the release notes say the way forward. The upgrade steps from 0.16 to 0.18 are gone with their tests: 0.17's
step, `step_018` and its rounds, 0.16's first start, library keys to ids, and the name-keyed stores' upgrade.

- **Given:** an install last run on 0.19.
- **When:** 0.20 starts on it.
- **Then:** it upgrades and opens, every record, play and setting kept.
- **Given:** an install last run on 0.17.
- **When:** 0.20 starts on it.
- **Then:** it stops at start, leaving every file as it was. Its log line names the way forward: install 0.18.x, start it
  once, then 0.20.
- **Given:** the start check's table: each mark of the old steps, and where it lives.
- **When:** its vectors run, one per version the window names and one for the version below it, each that version's data.
- **Then:** 0.18.x's and 0.19.x's data open, and 0.17's stops naming the marks it misses. A release that moves the window
  changes the table and these vectors in the same change, in the landing tier.
- **Never:** an older install's data half upgraded, read wrong, or changed by 0.20; a stop that does not say what to do; a
  window stated here that the start check's vectors do not hold (SRV-15).

From: [0.20](../../versions/0.20.md) (the owner, 2026-12-06): the upgrade steps from 0.16 to 0.18 deleted. The owner,
2026-12-07: 0.18.x and 0.19.x open; anything older a required stop, its log line naming the way. The owner, 2026-12-08
(*Version boundaries, enforced and gated*): the window is the start check's table, its vectors those versions' data.

### SRV-15 The plan check holds the upgrade window to the vectors

The window SRV-9 states (the versions that open, the version below them that stops) and the start check's vectors say the
same. The plan check reads both and fails where they differ, in the fast tier, so the spec and the code cannot drift apart.

Planned: 0.21.

- **Given:** SRV-9 names 0.18.x and 0.19.x, and the vectors hold 0.18's and 0.19's data opening and 0.17's stopping.
- **When:** the plan check runs.
- **Then:** it passes.
- **Given:** a release moves the window to 0.19.x and 0.20.x in SRV-9 alone, the vectors as they were.
- **When:** the plan check runs.
- **Then:** it fails, naming each version the two disagree on.
- **Never:** a window held by the text alone; a version opening in the vectors that SRV-9 does not name, or the reverse.

From: [0.20](../../versions/0.20.md)'s *Version boundaries, enforced and gated* (the owner, 2026-12-08).

### SRV-16 The way back is drilled once a release

The way back SRV-14 states is tried, not assumed. Once a release, a scheduled check restores the upgrade's copy whole beside
the running install, starts the previous release's image on it, and passes when that image reports itself healthy (SRV-6).
The check touches neither the running install nor its data, and its result is kept like any other check's.

Planned: 0.21.

- **Given:** 0.20 released, the copy 0.20's upgrade made, and the 0.19 image.
- **When:** the restore drill runs.
- **Then:** the copy is restored whole into a folder of its own, the 0.19 image starts on it, and its readiness answers ready.
  The drill passes, then removes what it made.
- **Given:** the 0.19 image does not reach ready on the restored copy.
- **Then:** the drill fails, naming the stage that did not finish, and the release's way back is reported broken.
- **Never:** a drill that writes the running install's data; a way back claimed that no drill has tried for this release; a
  down-step.

From: [0.20](../../versions/0.20.md)'s *Version boundaries, enforced and gated* (the owner, 2026-12-08): no down-steps, the way
back the previous image and SRV-14's copy.

### SRV-10 One route document, made from the routes

Each route describes itself (utoipa), and one OpenAPI document is made from those descriptions. The document is a generated
file in the repo; a copy that no longer matches the routes fails the suites. The checks that scan the routes' source today
become tests over the document.

Planned: 0.21.

- **Given:** a route given a new query parameter.
- **When:** the suites run before the document is generated again.
- **Then:** they fail, naming the route and the parameter.
- **Never:** a route missing from the document; a document written by hand; a check that reads the routes' source text.

From: [0.20](../../versions/0.20.md)'s "The route document and start's stages" (T1, K4; the owner, 2026-12-07).

### SRV-11 Start is named stages

The server starts as named stages, each taking what the one before made (such as the settings, the stores' open steps,
the jobs and the routes). Start's order, and the parts of each step, are values a test reads.

Planned: 0.21.

- **Given:** a stage that needs the stores open.
- **When:** it is placed before the open steps.
- **Then:** it does not compile: it has nothing to take.
- **Given:** a start that fails in one stage.
- **Then:** the log names the stage, and the stages after it never run.
- **Never:** a start step that reaches for something not yet made; an order a test can only find by reading the source.

From: [0.20](../../versions/0.20.md)'s "The route document and start's stages" (G0, K5; the owner, 2026-12-07).

### SRV-12 Each store upgrades by its own numbered steps

Each store has one list of numbered upgrade steps, kept by its owner, and records the last step it finished in the store itself.
At start each store runs the steps it has not finished, in order, each in its own transaction, before anything reads it. A step
cut off (the server stopped, the disk full) is rolled back whole, and the next start runs it again from its beginning. So an
upgrade can always be resumed. A step that touches files (a database file renamed, a JSON file read in) cannot be one
transaction, so it is written to be run again: it checks what is already done and finishes the rest. Each step is tested two
ways. A small made-up fixture of the previous release's data is kept beside the step, and a file step is also tested from each
point it can be cut off at. And before the release, every step is rehearsed on a copy of production's data, made locally on
demand by a script (`scripts/gate/scrub.mjs`, its fields in `scrub-fields.txt` beside it; the gate's release tier rehearses
on it), its personal data replaced, and never committed to any repository. Replaced: account and directory names,
listening history's times and devices, device and player names, folder and file paths, playlist and crate names. Dropped:
passwords, keys and sessions. Kept: record and artist names and their MusicBrainz ids, so matching and search are rehearsed on
real names.

Planned: 0.21.

- **Given:** a 0.19 install, and 0.20 with three new steps for the user data.
- **When:** 0.20 starts, and the server is stopped during the second step.
- **Then:** the first step is kept, the second is rolled back, and the user data says step one. The next start runs the second
  and third, and every play, star and setting is as it was.
- **Given:** a step's fixture of the previous release's data.
- **When:** the suites run.
- **Then:** the step runs on it and the result is checked, row by row, against what the step says it does.
- **Given:** a request table that still has the columns no code reads since the request's state moved into one machine
  (decision 0104), each found by a census from the index and listed in 0.20's order before the step.
- **When:** 0.20's step for it runs.
- **Then:** those columns are gone, every request keeps its state and its dates, and a test fails if code names a dropped
  column.
- **Never:** a store read before its steps are done; a step half done; a step run twice on the same data; two lists of steps
  for one store; a step with no test on the previous release's data; a copy of production's data in a repository.

From: [0.20](../../versions/0.20.md)'s foundation (one migration framework per store, resumable and tested from the previous
release's data; old request columns dropped); [decision 0104](../../decisions/0104-the-domain-core.md) (a request moves by one
machine). The owner, 2026-12-07 (by question): a step that touches files is written to be run again; the old columns found by a
census. The owner, 2026-12-08 (by question): the fields replaced, dropped and kept in the rehearsal's copy.

### SRV-13 Running state is kept in SQLite

What Cratarr keeps while it runs lives in its owners' SQLite tables, not in JSON files beside them. That covers the play queues
and players, the convert queue, the track intake, Soulseek's state, Incoming's albums, the covers kept, and the plays already
seen. A change to it is a transaction, so a crash mid-write never leaves half a file. `settings.json` stays a file: a person can
read it, and back it up or restore it alone.

An upgrade step (SRV-12) reads each JSON file once into its owner's table and, once the rows are safely written, deletes the
file. `subsonic-users.json`, the passwords the classic Subsonic login needs, goes into the accounts' own store (ACC-3),
owner-only and outside the user data and its backups.

Planned: 0.21.

- **Given:** a 0.19 install with three queued tracks in `queues.json` and a half-finished intake in `track-intake.json`.
- **When:** 0.20 starts.
- **Then:** the queue plays the same three tracks and the intake goes on where it was. The two files are gone.
- **Given:** the server stopped after the rows were written but before the file was deleted.
- **Then:** the next start finds the rows there, deletes the file, and reads nothing twice.
- **Given:** the server killed while a queue changes.
- **Then:** the queue after restart is the one before the change or the one after, never a broken one.
- **Never:** running state written to a JSON file; a file deleted before its rows are safely written; a file read twice;
  `settings.json` moved into a database; a Subsonic password in the user data or its backups.

From: [0.20](../../versions/0.20.md)'s foundation (running state from JSON files into SQLite; `settings.json` stays a file). The
owner, 2026-12-07 (by question): each file deleted once its rows are written; the Subsonic passwords with the accounts, outside
the backups.

### SRV-14 A copy before the first change, and the way back

Before an upgrade's first step changes anything, the upgrade copies the whole data folder (the stores, the running state's
files, `settings.json`, the accounts' secrets), with SQLite's online backup for the databases. Its log line names where the copy
lies. If the copy cannot be made whole, no step runs and the server stops at start, saying why. The copy is the whole folder,
caches and rebuildable indexes too, so the previous release, restored, finds exactly what it left. It goes beside the data
folder, on the same disk, so it is quick to make and to restore; the backups still guard the disk. The last two upgrades' copies
are kept, and the upgrade deletes older ones.

The way back from a failed upgrade is the previous release's image with that copy restored whole. There are no down-steps,
and no release reads data a later one wrote.

Planned: 0.21.

- **Given:** a 0.19 install, and 0.20 starting on it for the first time.
- **When:** the upgrade begins.
- **Then:** the copy is made before the first step, and the log names its place. Then the steps run.
- **Given:** too little room for the copy.
- **Then:** nothing is changed, and the server stops at start, naming the room it needs.
- **Given:** 0.20 failed after its steps had run.
- **When:** the 0.19 image is started on the copy, restored whole.
- **Then:** 0.19 runs as it did before the upgrade.
- **Never:** a step run before the copy is whole; a down-step; a release that reads a later release's data; a copy whose place
  the log does not name.

From: the owner, 2026-12-08 (an upgrade's safety: the JSON files deleted at once, so the copy is the only way back); [decision
0113](../../decisions/0113-code-then-data-then-identity.md) (each migration part rehearsed); no backwards compatibility. The
owner, 2026-12-08 (by question): the whole folder, beside the data on its disk, the last two kept.

## Owners

### OWN-1 A crate uses only the crates below it

Every production function, type and constant has one owner, and its crate stands on one of twelve tiers: rules, assign and
privacy; domain; core; store and media; runner, catalogue, index, accounts, outside, fetchers and sources; discography and
base; file-changes, records, listening, playlists and served; discover, crates and analyses; playing, requests, incoming,
libraries, record-writes, search and health; app; api; server. A crate uses only lower tiers. Two
owners meet through a small interface below them, in their user's words, and are wired together at the top.
Twelve tiers were the target (the owner, 2026-12-21), and the longest chain is 12 crates, down from 20. Base stands level with
discography, as neither uses the other. Served, the server's bag of parts, uses discography and is used in production by the
app, the API and the server alone, so it stands level with the owners over discography; those owners' tests open a server by it.
A server's own state stands with its owner ([0115](../../decisions/0115-owners-by-meaning-calls-point-down.md), point 7). `Serve`
is the top's bag of the parts it opened: the data folder, the served library, the user data, the accounts, the catalogue, the
journal and the outside services. It is made in `main` and by the tests, every part of it there from its making, and it has no
rule of its own: a function takes the parts it uses, so none below app names `Serve` in its signature (crates that do: 3,
the app, the API and the server).
Assign, the rules' assignment solver, uses no other crate and stands with
them (the owner, 2026-12-10, by question). Outside, fetchers and sources are 0.19's three crates of outside
services, where 12-06 had one `clients`, and privacy is pure, using no crate (the owner, 2026-12-10 evening, by question).
Discover, its suggestions and their answer store, stands on a tier of its own: playing, search, requests and incoming
all use its pipeline, so it is demoted below them (levelization's demotion), not wired to its peers through interfaces (the
owner, 2026-12-10 evening, by question, on the simulation: 137 references across or up fall to 77). Crates stands with Discover
(the owner, 2026-12-11, by question): a crate is put together from Listening's, Playlists' and Records' facts and no lower
crate uses it, so it stands above them by its meaning (0115), and 12-06's cut of it and its two interfaces go. Server
stands one tier above API (the same day): API holds the routes, Server mounts them and wires the owners, so the two are
no longer peers.
A crate holds one meaning, not what happened to sit in it (the owner, 2026-12-14, by question, once `incoming` was found
holding 0092's runs, the Library page, the analyses and records' work beside its own 5,000 lines). `file-changes` (today's
`gate`) is the one way any file changes: the sheet, the run and its Undo, writing tags and covers, moves and the trash.
Owners propose and it applies: Health its fixes, `record-writes` a record's numbers, facts, words and cover into its files,
`libraries` the Library page's moves between libraries. `analyses` holds the analysis code, its stored results and the
passes, one tier above `file-changes`; media keeps decoding. `accounts` holds sign-in,
access, LDAP, users and the signed-in devices; `index` (today's `library`) what devices browse and sync from. The shape
tool judges this too: a file of an owner's tier staying only because it is in that crate today needs a verdict naming
why it belongs.
A new interface between owners is set-shaped (the owner, 2026-12-11, on the essay "Potato programming"): it takes and
returns sets (ids, keys, accounts), so its user never loops over single calls and its owner can answer a set at once,
in one query or one transaction; its inside may start as a loop over single rows and be made faster later without a
caller changing. An outside service's own interface is taken as it is (MusicBrainz asks one at a time).

- **Given:** the tiers and a fresh index of the code.
- **When:** the gate's check simulates every reference.
- **Then:** none points up or across a tier. The level count and the heaviest chain's share of the lines are no higher than
  the ratchet's line.
- **When:** a change makes `records` call into `requests`.
- **Then:** the check fails and names the reference: Records takes what it needs through an interface of its own.
- **Given:** the images before and after the moves, each on its own copy of one prepared snapshot.
- **When:** the same-answers run asks both the same calls.
- **Then:** every answer is the same, byte for byte. The moves land only on that run's exit 0.
- **Never:** a call up or across a tier; a downcast through `as_any` to reach another owner; an owner reaching another's
  insides; a move that changes an answer.

From: [decision 0115](../../decisions/0115-owners-by-meaning-calls-point-down.md); [0.20](../../versions/0.20.md)'s flat crate
graph and code shape (the owner, 2026-12-06).

### OWN-2 Every tier is earned

A crate's tier is the height its uses give it. A step up that only a handful of uses hold is a finding: those uses become an
interface of their user's, or the code moves. The verdicts that placed each item, each cut with its reason, are the gate check's
data. A simulation replays them on a fresh index.

Planned: later (a check of the gate's own: 0.20's tiers were earned once, by the move's tool and its simulation).

- **Given:** a crate that stands one tier higher than it otherwise would, because of three uses.
- **When:** the gate's check runs.
- **Then:** it names the step and the three uses.
- **Never:** a tier held by a handful of uses unremarked; a verdict that no longer matches the index left standing.

From: [0.20](../../versions/0.20.md)'s "Every tier earned" (the owner, 2026-12-06: "a robust and clean infrastructure").

### OWN-3 Work over two owners is one unit at the top

A write that changes two owners' tables is one unit of work in `app`, not one owner calling the other. Examples: merging records
with the tracks they join, moving tracks and albums, deleting an album, importing playlists. Each owner reaches its own tables
through its own methods, its trait on the shared store. The stores open in one ordered list of steps in `server`, and each owner
starts its own tables there.

- **Given:** an album deleted.
- **When:** its files go and its record's places change.
- **Then:** one unit at the top asks each owner in turn (the catalogue, the analyses, Records), and none of them calls
  another.
- **Never:** an owner writing another's table; a table reached except through its owner's methods.

From: [decision 0115](../../decisions/0115-owners-by-meaning-calls-point-down.md) point 4; [0.20](../../versions/0.20.md)'s
"Units of work at the top".

### OWN-4 Each table has one owner

A table belongs to one owner, which alone writes it. The two tables shared today are split. `import_choices`, every crate's
settings under string keys, becomes each owner's own typed settings, its rows moved once within the same file. `refusals`, which
holds both Records' reference reads and Requests' matching, becomes each owner's own, keyed by type.

Planned: 0.21.

- **Given:** a 0.18 install with Incoming's and Records' choices in `import_choices`, and refusals of both kinds.
- **When:** 0.20's upgrade step runs.
- **Then:** each choice is in its owner's typed settings with the same value, each refusal in its owner's table, and the two
  shared tables are gone.
- **Never:** a setting read by a string key another owner might spell; a row lost or doubled by the move; a table two owners
  write.

From: [0.20](../../versions/0.20.md)'s "Tables split by owner".

### OWN-5 Every file opened through one path

Every store file is opened through one path. That path installs its owners' check by the file's name, so a raw connection is
checked as a store's is: Radio's read-only connection onto the served index, and the catalogue's steps at open.

Planned: 0.21 (0.19 declares those reads, and leaves the writes at open unmarked).

- **Given:** a connection Radio opens onto `library.sqlite` to read.
- **When:** a statement through it writes, or reads a table the served index does not own.
- **Then:** the owners' check refuses it, as it would through the store.
- **Never:** a store file opened except through the one path; a raw connection the check does not see.

From: [0.20](../../versions/0.20.md)'s "Answers apart from conclusions" (the owner, 2026-12-06).

### OWN-6 Tables typed, each owner writing only its own

Each table is read and written through its owner's typed rows, so a column's type and a row's shape are checked where they are
built. The top opens the transaction, one for each file it writes, and each owner writes only its own tables in it. The page's
keys that are plain strings today (a sort, a column, a view's name) are typed too, with what is left of 0.19's typed-contract
ratchet.

Planned: 0.21.

- **Given:** a caller that would write a track's rating as text.
- **Then:** it does not compile.
- **Given:** a page that would sort by a column the server has no name for.
- **Then:** the page's check fails.
- **Never:** a row built from loose strings; an owner writing another's table in the transaction it is handed; a key the page
  and the server spell separately.

From: [0.20](../../versions/0.20.md)'s "The other type classes" (the owner, 2026-12-06) and "The transactions" (S11; who opens
one: the owner, 2026-12-24, by question, on the sources).

### OWN-7 A decision is made in the pure core

What Cratarr decides (whether a record is had, what a request does next, what a viewer may do, which value of a fact wins, what
a state's words are) is a pure function in `domain` or `rules`, as [decision 0104](../../decisions/0104-the-domain-core.md)
has it: no store, no clock, no file read inside it. The code around it gathers what the decision needs, asks it, and does what
it says. A decision still made inside a handler, a job or a store moves into the core with vectors: a census from the index
finds them, each listed in 0.20's order. A guard fails a store, a file or the clock reached from `domain`'s public functions.

Planned: 0.21.

- **Given:** a handler that works out from a copy's rows whether a record is had.
- **When:** it moves.
- **Then:** the handler asks the core's one rule for a record's holding and shows its answer. The rule's vectors cover the
  case the handler had.
- **Never:** one decision worked out in two places; a decision that reads a store or the clock itself; a decision with no
  vectors.

From: [0.20](../../versions/0.20.md)'s foundation (decisions moved into the pure core); [decision
0104](../../decisions/0104-the-domain-core.md). The owner, 2026-12-07 (by question): a census from the index, and a guard.

## Proof

### PRF-1 A test's fakes are given, not reached for

What a test fakes is handed to the server it builds, never set from outside. The clock is a `Clock` the App holds. Hooks are a
`Hooks` value given at construction. A probe is a counter the test reads, or a type. The per-thread overrides go, and then
`TEST_STATE` and its takings, so the suites run at cargo's default threads.

Planned: 0.21. 0.19 keeps G4's outside fakes: one transport seam per outside service, and one counting fake.

- **Given:** two tests in one process, one with its clock at midnight and one at noon.
- **When:** both run at once.
- **Then:** each sees only its own clock and its own hooks.
- **Never:** a fake set through a global, a thread-local or an environment variable; a suite that needs one thread to pass.

From: [0.20](../../versions/0.20.md)'s "A test's fakes are given, not reached for, the rest" (G4, the owner, 2026-12-07).

### PRF-2 Time is given to jobs, builds and the engine

Jobs, builds and the tape engine take their time from the `Clock` and their turns from a scheduler they are given. A test can
then step time and order exactly. The runner and the stores are rebuilt on it.

Planned: 0.21.

- **Given:** a rebuild that waits 30 seconds of quiet (DRV-2), and a test's clock.
- **When:** the test moves the clock 29 seconds, then 1 more.
- **Then:** the rebuild has not started, then has started once, with no real waiting and the same order on every run.
- **Never:** a test that sleeps to wait for a job; an outcome that depends on which thread ran first.

From: [decision 0114](../../decisions/0114-proof-as-code.md) (the owner, 2026-12-04).

## History

- The plan's scenarios S3 (0.18's speed work: S3.1 to S3.8; 0.19's first half: A1 to A5, G1 to G5, H1 to H4; its second half: J1
  to J5) and S4 (S4.1b, S4.2).
- [Decision 0087](../../decisions/0087-offline-writes.md) (a change sent again).
- SRV-6: [0.21](../../versions/0.21.md)'s whole-stack health.
- SRV-7, SRV-8: [0.21](../../versions/0.21.md)'s production observability.
- SRV-9, OWN-1 to OWN-3: [0.20](../../versions/0.20.md)'s moves to their owners, flat crate graph and code shape; [decision
  0115](../../decisions/0115-owners-by-meaning-calls-point-down.md).
- OWN-4: [0.21](../../versions/0.21.md)'s tables split by owner.
- OWN-5: [0.21](../../versions/0.21.md)'s answers apart from conclusions.
- DRV-7: [0.21](../../versions/0.21.md)'s second half of derived data.
- OWN-6: [0.21](../../versions/0.21.md)'s other type classes.
- PRF-1, PRF-2: [0.21](../../versions/0.21.md)'s fakes given (G4); [decision 0114](../../decisions/0114-proof-as-code.md).
- SRV-10, SRV-11: [0.21](../../versions/0.21.md)'s route document and start's stages.
- SRV-12: [0.21](../../versions/0.21.md)'s foundation: one migration framework per store.
- SRV-13: [0.21](../../versions/0.21.md)'s foundation: running state into SQLite.
- SRV-14: the owner, 2026-12-08: a copy before an upgrade's first change, and the way back.
- SRV-15, SRV-16: [0.21](../../versions/0.21.md)'s version boundaries, enforced and gated (the owner, 2026-12-08); after
  GitLab's required stops, Nextcloud's backup before each upgrade; Fowler's parallel change declined as backwards compatibility.
- OWN-7: [0.20](../../versions/0.20.md)'s foundation: decisions into the pure core; [decision
  0104](../../decisions/0104-the-domain-core.md).
