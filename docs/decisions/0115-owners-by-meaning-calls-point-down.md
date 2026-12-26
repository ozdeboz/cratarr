# 0115: Owners by meaning; every call points down

- Status: accepted (the owner, 2026-12-06, by question, one ruling at a time after a pattern map of the code)
- Date: 2026-12-06
- Builds on: 0106 (the crate split), 0113 (code, then data, then identity)

## Context

SE2's first part (SCENARIOS-S3) claims every table for one owner. Before the code moves to its owners in 0.20, the store's
production functions were mapped from a rust-analyzer index of trunk, one row each with its dimensions (its owner by the tables
it touches, its callers, where it would move): 1,302 functions, 19,585 lines. 876 of them belong to an owner above the store
crate, 29 below it, 350 to none or several. Four patterns lie under most open issues: types that hold every owner's methods
(`UserData`, `Catalogue`, `Library`, `Journal`), a store that calls up into its users, per-thread marks standing in for a
type, and boundaries drawn by who calls a function rather than what it means.

About 90 functions in a lower crate call a higher owner's tables. Asked for their default fix, the owner wanted them analyzed
first, then ruled each kind. A first recommendation that moved tables to whoever calls them was withdrawn: a claim follows what
the data means and who writes it, never who reads it.

## Decision

1. **Data and code belong to the owner of their meaning.** Every call points down the owner order; what spans owners is put
   together at the top. Reordering owners fixes nothing: where a lower crate needs a higher owner, the code is in the wrong
   place, the claim is wrong, or the work is orchestration.
2. **A typed handle per owner, the files shared.** `RecordsDb`, `CatalogueDb`, `MediaDb` and the others, each over the shared
   file's connection; the connection is infrastructure in core. No per-thread marks. The store keeps infrastructure only. An
   owner with a crate below the store keeps its handle there (Records in `discography`, Served in `library`, Catalogue and
   Media in theirs); its features stay in its upper crate. No data moves.
   Amended 2026-12-21: the marks stay through B1a (the owner, by question); whether anything replaces them is open, for
   B1b or 0.21. Amended 2026-12-24 (the owner, by question, on the sources): an owner's methods are its trait on the
   shared store ([0.20](../versions/0.20.md)'s *Extension traits, in two passes*), a handle only where a measurement
   shows access must be cut. The fifteen handles nothing uses go ([Yagni](https://martinfowler.com/bliki/Yagni.html));
   `DiscographyDb`, which 19 files use, stays.
3. **Open steps and build parts: an ordered list at the top.** The server crate holds each file's open steps and build
   parts in order; the store's runner runs them.
4. **Writes across owners: one unit of work at the top**, one transaction over both handles: a handle's methods take the
   transaction they run in, and the top opens it (the owner, 2026-12-14, by question), so two owners' writes compose
   into one. Catalogue and Records stay separate owners.
5. **The upward calls, by kind:** code in the wrong crate moves to its owner; a table claimed by the wrong owner is claimed by
   its meaning; an outer adapter (Cratarr's server face for apps) moves above what it serves; orchestration goes to the top;
   plain helpers (an HTTP client, a sent request) are infrastructure and owned by no one. A table holding unrelated owners'
   facts under string keys is split, each owner its own, typed.
6. **The cuts, by kind** (the owner, 2026-12-11, by question, from B1's first tiers, where every cut was one of four): a
   call that stays where it is but points up is cut in one of four ways, named in each cut rule, and a cut that fits none
   is a decision, not an improvisation.
   - *A port in the lowest shared tier*: the trait the lower code needs, in the lowest crate both sides see (often core),
     implemented above, handed in (Bandcamp's pages, an album's gains, the records followed).
   - *A notice, not a call*: the lower code tells core's notices what happened; whoever cares listens (the library
     changed, the lines folder, a label's lists read).
   - *Wiring at the top*: what is opened, attached or ordered is put together in the server crate and handed down (the
     open steps' list, the stores, the attaches); a test below the top is handed the part it reaches.
   - *The test goes with its code*: a test that reads a higher owner's tables moves up to where that owner is.
   Before a port is added, the shallow-port question (Ousterhout's deep modules): a trait with one implementor and one or
   two methods hides little; where moving the code, or merging two crates always used together, removes the edge, that is
   the cut instead.
7. **A server's own state stands with its owner; the top makes, then starts** (the owner, 2026-12-24, on a design another
   session had read to break it). What one server knows while it runs is one struct in its owner's crate, its fields private,
   its methods the owner's rules: no map keyed by type, no cell another crate fills, no service found back by its type. The top
   makes every owner, lowest tier first, and only then starts their passes, handing each what stands higher, so nothing is
   filled in late. A function takes the owner's struct or handle it uses, a route its part of the App's state. The process-wide
   globals (0.21's C8) follow into the same homes. By point 1, axum's own
   [substates](https://docs.rs/axum/latest/axum/extract/struct.State.html), and the
   [composition root](https://blog.ploeh.dk/2011/07/28/CompositionRoot/) against the
   [service locator](https://blog.ploeh.dk/2010/02/03/ServiceLocatorisanAnti-Pattern/).
   Amended 2026-12-25: carried out. What the server object knew went to its owners: who may sign in to `Accounts` (accounts), the
   covers' stamps and who hears of a change to the served `Library` (index), what the catalogue owes the change log to
   `RecordLog` (discography), what keeps a record not had to Records' handle. The top opens the catalogue, the journal and the
   outside services first and hands them over at once (`Made`), so no part of it is filled late. What is left, `Serve`,
   is the top's bag of those parts ([OWN-1](../reference/spec/server.md#own-1-a-crate-uses-only-the-crates-below-it)).

## Consequences

- The moves each ruling names are listed in [0.20](../versions/0.20.md), with SE2's second part.
- Architecture's rules gain an eighth ([How the code is shaped](../explanation/architecture.md#how-the-code-is-shaped)).
- The pattern map is run again against the per-owner handles, so the moves can be scripted.

## Outcome: a change stays with its owner (2026-12-11)

The owner, 2026-12-11, after the code shape grew from its first chart to 3,070 moves: the shape has one measured outcome,
and a move is made only where it serves it.

- **The outcome** (Parnas' criterion: a module hides a decision that may change): a change to one owner's facts or
  behaviour touches that owner's crate, with what spans owners put together at the top.
- **The measure:** of the server's change commits (moves, cuts, splits and renames left out), the share touching one
  crate, and the share touching four or more. Baseline, 2026-11-20 to 2026-12-11, 1,262 commits: one crate 52%, two
  or fewer 72%, four or more 17%. Measured again at each 0.20 batch; the code-shape tool prints it beside its findings.
  Amended 2026-12-25: the tool never printed it and went with 0.20's clean-up; the measure is taken from git's history.
  Taken that day, by a recipe that gives the baseline again within a point (merges, and commits whose subject says a move, a
  cut, a split or a rename, left out; a commit's crates those of every file it changes under `server/`): from the baseline to
  the move (840 commits) one crate 69%, two or fewer 84%, four or more 10%. After the move (167 commits, most of them taking
  the server apart) 31%, 51% and 35%, which says nothing of the shape yet: of the 40 that are ordinary fixes, 68%, 85% and
  12%. It is taken again in 0.21, on a month of ordinary changes.
- **What it decides:** a planned move whose unit has changed together with another owner's code in the history is made;
  one whose unit has not, and that breaks no tier, waits, and the plan says so. Zero findings is the check that the
  tiers hold, not the goal.
- **The comparison** (2026-12-11): Lemmy's 41 crates stand on about 11 levels, its views composed of views and its
  lowest crates infrastructure only; its one reversal merged two view crates always used together. So the depth is
  normal at this size; a split is kept where it is used apart, and crates always changed together are merged.
- **Crates above Listening, Playlists and Records** (the owner, 2026-12-11) by meaning, not by count: a crate is put
  together from those owners' facts, and no lower crate uses it.

## Amended (2026-12-18, recorded 2026-12-24): extension traits on the hubs carry the move, not handles

The owner, 2026-12-18, by question ("Types stay, traits move"): point 2's "a typed handle per owner" is not the move's
shape. Each owner's methods on a hub become its extension trait in the owner's crate, implemented there for the hub; a
handle comes only where a measurement shows access must be cut, and the handles already built stay, none the move's
receiver. Point 4's handles taking the transaction rested on handles joining one unit of work, so 0.20's items for them
were superseded by the same ruling. [0.20](../versions/0.20.md) has it as *Extension traits, in two passes*: B1a one
mechanical pass for every owner, B1b the calls up that remain.
