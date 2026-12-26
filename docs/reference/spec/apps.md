# Apps and devices

The living specification of the Android app, the desktop app, the page in a browser, a device's own library: what Cratarr does
now, one rule at a time. A rule cites the decision it comes from; a rule not built yet carries its target version ("Planned:
0.20") until it ships.

## Rules

The rules move here from the decisions and the plan's scenarios, area by area; outside sources first.

### APP-1 The Library's types picker shows what it leaves out

A type the Type rows leave out shows in the picker struck through in the destructive colour, as a crate's sentence strikes its
left-out words, and its round mark is a destructive one where a type taken in has its tick. From off, a tap takes a type in and a
long-press leaves it out; either gesture on a type taken in or left out turns it off again. Nothing in the picker drops a Type row
it does not change.

Why: a "not Classical" row ticked nothing and read "Selected types"; a pick or a long-press dropped it.

- **Never:** a "not" row dropped by a gesture on another type; a left-out type shown as off.

From: the owner, 2026-12-03 (evening).

### APP-2 A record card is placed by hand

The View sheet has one row, Basic, Advanced or Debug (Debug for administrators). Basic is today's sheet; at Advanced and Debug the
card editor sits below Layout, Size and Dates: a live preview of one card whose lines and cover are drop targets (a drop above,
between or below the lines makes a new line), over a tray of chips. Everything but the title, the artist, the cover and the menu
is a chip that snaps into place, the heart and the playing mark among them; a chip in the tray is hidden. Offered: health line,
quality and format, track count, added, year, library dots, the cover's play button, length, plays, last played, rating, genres,
release type and label; at Debug too, the record's sources and links, and its catalog state (merged or retired, how its credit
was set, its pending jobs). The list and the grid each keep their own card, each with a Reset to default; the table keeps its
column picker. Built on svelte-dnd-action.

Planned: 0.22.

- **Never:** a toggle list for the card; the editor in a sheet of its own; the heart or the playing mark with a sheet of its
  own; Debug's chips offered to an account not an administrator.

From: the owner, 2026-12-03 (evening).

### APP-3 An app too old for the server says "update the app"

The server answers its version and the oldest app version it takes. An app below that says "update the app" and does nothing
else against that server; it does not fail somewhere further in. No other version skew is kept: an app is either new enough
or told to update.

Planned: 0.21.

- **Given:** a server that takes apps from 0.20.0, and an Android app at 0.19.4.
- **When:** the app connects.
- **Then:** it reads the server's version and the oldest app it takes, and shows "update the app" in place of the library.
- **Given:** the same server and an app at 0.20.1.
- **Then:** the app works as usual.
- **Never:** an app below the oldest one taken that fails later, elsewhere, or quietly; a server keeping old routes or shapes
  for older apps (no backwards compatibility).

From: [0.20](../../versions/0.20.md)'s *Version boundaries, enforced and gated* (the owner, 2026-12-08), after Kubernetes'
stated client skew.

### APP-4 The page that runs is the server's build

An app carries its own copy of the page, so it opens with Cratarr out of reach. Which page runs is one rule, shared by both
apps and the page's service worker, decided from one source: the server's build (its release and the id its files make).
The app's copy runs when it is the server's build, or when the server's build is not known (Cratarr not heard from yet, or
out of reach). Otherwise the server's page runs, newer or older than the app's, so the page always fits the server's API.
The page sends its build with each call to the API; a server serving another build answers 409 with its own build, and the
page reloads, so a page that opened before the server was heard from, or before the server changed, never keeps calling an
API it does not fit. A call with no build (a Subsonic app, Home Assistant) is never refused, nor is any call to a server
built without a page build.

Planned: 0.21.

- **Given:** an app whose copy is 0.20.1 build a1, and a server on 0.20.1 build a1.
- **When:** the app opens.
- **Then:** the app's copy runs.
- **Given:** the same app, and a server on 0.20.0, on 0.20.2, or on 0.20.1 built again as b2.
- **Then:** the server's page runs.
- **Given:** the same app, and the server out of reach or not yet heard from.
- **Then:** the app's copy runs. When the server is heard from on another build, the page's next call is answered 409 with
  that build, and the page reloads into the server's.
- **Given:** a page of build a1 calling a server that serves b2.
- **Then:** the server answers 409 naming b2.
- **Given:** a Subsonic app or Home Assistant calling with no build.
- **Then:** it is answered as always.
- **Never:** a page that keeps running against a server of another build once the server has answered; an app's newer page
  against an older server; two places deciding which page runs; a call with no build refused.

From: [0.20](../../versions/0.20.md)'s *One rule for which page runs* (the owner, 2026-12-08); the server's page over an
app's newer copy, and the app's copy when Cratarr is out of reach (the owner, 2026-12-10, by question).

### APP-5 The page's code by owner, every import pointing down

The page's code in `web/src/lib` stands in one folder per owner (records, crates, playlists, playing, requests, health,
settings and the others), each with its views, its state and its pure rules. Under them, `ui/` holds the generic parts and
`core/` the infrastructure: the API client's transport, the live channel, the page cache, the device's reads and what is kept
while Cratarr is out of reach, with the server's generated types (`generated/`) and the rules' WebAssembly (`wasm/`). The
owners stand in tiers, as the server's crates do (OWN-1): an owner imports only `core`, `ui` and owners on lower tiers, each
of those only the files its door lists: `door.txt` in its folder, its public files, which another owner imports by
name (no barrel: an `index.ts` that re-exports runs every module it names, so taking one rule would load an owner's
state, its outside reads and its views); `ui` imports only `core`; `core` imports no other part of the page. The shell
and the views (`App.svelte`, the pages, `main.ts`) wire owners together. The owners' tiers, from the bottom: lists; listening;
playing; home; crates; requests; incoming; library; discover; records; files; search; health; settings; visuals; downloads;
playlists; shell. Each tier is earned, as the server's are (OWN-2): the order the lib's imports give, the fewest pointing up.
What holds every owner's part today (the API client's calls, the display preferences, the live state, the page cache, what
answers while Cratarr is away) is split by owner, each part in its owner's folder over core's. A door's list only shrinks, each
file on it judged by what its owner hides, not by who reaches it today; a file with no owner's meaning (a plural, a cover's
address) stands in `ui/` or `core/`, never with the lowest owner that every reader reaches. The files move by script, one owner
a landing; until a file moves, the owner map names its owner and the check judges it as moved. An import check holds the rule,
and the imports that break it are listed in a list that only shrinks.

- **Given:** the owners' tiers, `playlists` on a tier above `records`.
- **When:** a playlist's view imports a file records' door lists, to open a record's sheet, and the import check runs.
- **Then:** it passes.
- **When:** a change makes `records` import a file playlists' door lists.
- **Then:** the check fails, naming the import: an owner imports only lower tiers, never its own.
- **When:** a change makes `crates` import `records/RecordEdit.svelte`.
- **Then:** it fails: another owner's files are reached only as its door lists them, and its door does not list it.
- **When:** a change makes `ui/MenuSheet.svelte` import an owner, or `core` import `ui`.
- **Then:** it fails, naming the import.
- **Given:** a file not moved yet, its owner named in the owner map.
- **When:** the check runs.
- **Then:** its imports are judged as its owner's. A file in the lib's root that the map does not name fails.
- **Given:** the breaks listed when the moves began.
- **When:** a change removes one, or adds one.
- **Then:** the check fails until the list drops the one removed; the one added fails until it is gone.
- **Given:** one owner's files moved by the script.
- **When:** svelte-check and the page's tests run.
- **Then:** they pass, and the move changed nothing but paths.
- **Never:** an import up or across the tiers; an owner's file its door does not list reached from another; a barrel
  re-exporting an owner's files; `core` or `ui` importing an
  owner; a move edited by hand; a break added to the list.

From: [0.20](../../versions/0.20.md)'s *The page's lib by owner, as the server* (the owner, 2026-12-06); the hubs split by
owner as the server's handles, the owners in tiers, and the moves first by script with a list of known breaks that only
shrinks (the owner, 2026-12-10, by question); each owner's door its declared public files, not a barrel (the owner,
2026-12-11, by question, after barrel doors failed the page's Node tests).

### APP-6 Each Back changes one place: the panel's steps first

With a panel open beside the page, the device's Back and the panel's own Back take the panel's steps first, one each, and
change nothing in the page. The Back that takes the panel's first level closes the panel. Only then does Back walk the
page's own steps. A search a result was opened from comes back in the page with the Back that closes the panel, not before.
A step taken in the page while the panel is open (a filter's pick, a search's Show all) leaves the panel as it is: Back
takes the panel's steps, then the page's, newest first. A sheet open over either is closed first, as now. On a touch device, a
phone or a tablet, the browser's Back is the device's and does the same. On a computer the browser's own Back (its button, a
mouse's back key) follows the browser's history as it is.

Why: on 2026-12-11, one Back changed the page and the panel together, since search belongs to both, and a filter's pick
closed the panel the owner was browsing.

- **Given:** a search for "bosco", a result opened in the panel, and two more steps in the panel.
- **When:** Back is pressed four times on the device.
- **Then:** the first two take the panel's steps, the page unchanged and the search not shown; the third closes the panel
  and shows the search's results in the page; the fourth goes back in the page.
- **Given:** an artist open in the panel, then Classical picked in the Library's filter.
- **When:** the filter is picked.
- **Then:** the panel stays open. Back closes the panel's artist, then the next Back takes Classical off.
- **Never:** one Back changing the page and the panel; a page's step closing the panel; the page's history walked while the
  panel has a step to take.

From: the owner, 2026-12-11, by question: the device's Back and the panel's Back walk the panel first; its first level
closes it; a search comes back when the panel closes; a page's step never closes the panel; the browser's own Back as it is;
0.20, after the page's lib is moved by owner. And 2026-12-25, by question: phones in the browser go through the panel first too.

### APP-7 The search opens before its page, and Home gives way to it

A page asked for that is not ready yet has its row at once. Its search opens and takes words from there; Back, the filter, View
and the page's own buttons wait until the page shows. Opening the search is the arrival for its words: the page before's go then,
or Back's come, and nothing of what is typed after is taken when the page shows. A page's list takes the words when it shows. On
Home the results show at once, over a Home still loading.

From the first word Home gives way: what it still waits for, its pictures too, is let go of and its connection freed, and nothing
new is asked. The search over, Home asks again. What was let go of is no failure: nothing says so, and nothing logs it.

Why: opening Home from another page left its search dead until Home showed, ten seconds where Cratarr was slow. A browser keeps
six connections to one server, and Home's asks held them while the search's waited behind.

- **Given:** the Library showing, and a Cratarr slow to answer Home.
- **When:** Home is opened and its search tapped before it shows, and words are typed.
- **Then:** the field opens empty, the results come while Home's answers are still out, and none of Home's asks holds a connection.
- **When:** Home shows.
- **Then:** the words, the results, the field's focus and the place in the results are as they were.
- **When:** the search is emptied.
- **Then:** Home asks again, and shows with nothing said to have failed.
- **Given:** the app opened straight on Home, where the search was never held back.
- **When:** words are typed while Home loads.
- **Then:** Home gives way the same.
- **Never:** words typed before a page shows emptied when it does; the page before's words counted as Home's search, so that Home
  waits for itself; an ask let go of in the page and still out in its service worker; one taken for Cratarr being out of reach.

From: the owner, 2026-12-26: "it would be very much better if it would not be disabled, so that we can open the search page
straight away. And from that moment on, loading homepage is less important than showing search results."

## History

The decisions and scenarios this area's rules came from, linked as they move here.

- APP-3: [0.20](../../versions/0.20.md)'s version boundaries, enforced and gated (the owner, 2026-12-08).
- APP-4: [0.20](../../versions/0.20.md)'s one rule for which page runs (the owner, 2026-12-08 and 2026-12-10).
- APP-5: [0.20](../../versions/0.20.md)'s page's lib by owner, as the server (the owner, 2026-12-06 and 2026-12-10).
- APP-6: [0.20](../../versions/0.20.md)'s back, one place at a time (the owner, 2026-12-11).
- APP-7: the owner, 2026-12-26.
