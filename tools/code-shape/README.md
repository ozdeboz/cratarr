# code-shape: the 0.20 move's plan, checked

`shape.py check` reads an index of the server (SCIP, or refs.json made from one), the server tree and the
rules tables in `rules/`, and writes the plan's tables (moves, stays, test moves, traits, up-references) with
its findings. `judge.py` decides what counts as a finding; `steps/` holds one step per table.

`shape.py split-files <the run's folder> [file ...]` lists the files the move splits, those whose items end in two
crates or more; with files named, only those, exit 1 where one is split.

## B1a and the tiers

The move is phased (the owner's ruling): B1a is the mechanical pass, moving each unit to the crate its rules
or its owner give it; B1b then cuts the calls that still go up a tier. So B1a's tables do not promise a clean
tier graph: the edges that break the tiers after B1a are B1b's starting set, listed by `steps/target.py`
("N edges break the tiers") and in the findings as "breaks the tiers". A B1a table is final when nothing is
left for a ruling, no file stays without a verdict and no crate cycle is closed. The other tier edges are handed
to B1b as they stand; one that closes a cycle cannot be: cargo takes no two crates that need each other, and the
mover refuses such a plan. The findings say each as "closes a crate cycle", its references in
`target-cycles.tsv`, and each needs a place or a source change before B1a.

Joining records (the owner, 2026-12-21, by question; replaces 2026-12-20's place in catalogue): the joins, their helpers,
types and guards, `pages_read_in` and `merge_records_in` go to discography, since they write the records' tables. The work
that moves tracks (`join_split_in`, `join_had_in`) stays in app; the identity question stays a rule.
A named exception to "Serve stays whole in served through B1a" (the same day): `out_everywhere` goes to listening,
`playlist_named` and `playlist_gone_for_others` to playlists.
A test that kept a method's body in store moves up in B1a (the same day): to the crate that sees what it uses, or app.
The private items those tests use are named in `rules/test-exports.tsv` until the code holds their forwarders.
The credits test helper `testing::said` reading `credits_read` stays B1b's.
Since the 0.19.6-0.19.8 forward (2026-12-20): records' `incomplete::due_albums` and `discogs_facts::pass_due` call
served's `lacking`, and index's `words_stamp::stamp` calls served's `changed_at`: B1b's, by ruling for `pass_due`.
What 0.19.9 added across the tiers is not B1b's: it was placed (the owner, 2026-12-21, by question), `shown_fact` and
`Library::confirm_hits` with the served library's build, a playlist's `Lines` in domain.
