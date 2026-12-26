# Health

The living specification of Health: its findings and its fixes: what Cratarr does now, one rule at a time. A rule cites the
decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

## Rules

The rules move here from the decisions and the plan's scenarios, area by area; the rest are not written yet.

### HLT-1 The library hears what it holds

A job runs the flaw check on the files the libraries hold, as the gate runs it on a file coming in (clicks, pops and clipping
in sound that decodes fine; where a lossy encoder cut the highs), so the library and the gate agree on what a flaw is. New files
are heard first, the rest at a gentle pace that gives way to playing and to work someone asked for. What a file was found to
have is kept with the file, and a file is heard again only when it changed. Hearing reads a file once, and the visuals, the
beats and the waveform take what they need from that same decode.

A record with a flagged track is a Health finding: the record, each flagged track and what was heard in it, where in the track
(a pop at its end, clipping from 2:14), and Find a better copy for the record (CPY-7) as its fix. The finding goes when no
track of the record is flagged any more.

Planned: 0.21.

- **Never:** a file changed, moved or refused by being heard (hearing only tells); a file heard again that did not change; a
  file decoded twice for hearing it; a flaw the gate would let in flagged in the library, or the reverse.

From: [0.20](../../versions/0.20.md) (the owner, 2026-12-06): the library hears what it holds, and one decode per file for the
background's hearing; [decision 0080](../../decisions/0080-single-track-intake.md) (the gate hears the sound, amended
2026-10-30).

### HLT-2 The stores agree with one another

A job checks that what one store says about another's rows is still so: a play, a star or a playlist's line names a track the
catalogue holds; a crate's line or a record's copy names a record and files that are there; a request names a record that
exists. Each store owns its checks over the ids it holds of others, and the job runs them all off the request path, after an
upgrade, daily, and when someone asks with Check now in Health. What does not agree is a Health finding: the two stores, how
many rows, a few of them by name, and what each would need. The check only reads and reports.

Planned: 0.21.

- **Given:** a play in the user data for a track id the catalogue no longer holds.
- **When:** the check runs.
- **Then:** Health shows one finding: plays that name a track not in the catalogue, with the count and the first few by
  title as they were played.
- **When:** the check runs again and they still disagree.
- **Then:** it is the same finding, updated, never a second one.
- **Never:** a row changed or deleted by the check; a request waiting on it; a disagreement found and not shown; a finding
  that stays once the stores agree.

From: [0.20](../../versions/0.20.md)'s foundation (a consistency check across stores, reported in Health). The owner, 2026-12-07
(by question): report only; after upgrades, daily and on demand.

## History

The decisions and scenarios this area's rules came from, linked as they move here.

- HLT-1: [0.20](../../versions/0.20.md)'s "The library hears what it holds"; the flaw check, [decision
  0080](../../decisions/0080-single-track-intake.md).
- HLT-2: [0.20](../../versions/0.20.md)'s foundation: a consistency check across stores.
