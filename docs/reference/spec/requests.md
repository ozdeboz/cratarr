# Requests and fetching

The living specification of requests, fetching through Soulseek, the bulk queue: what Cratarr does now, one rule at a time. A rule
cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

Not written yet: this area's other rules move here from the decisions and the plan's scenarios, area by area.

## Want

Want asks for a record not had. Where it shows: every record's row and sheet
([REC-7](records-and-copies.md#rec-7-every-album-opens-as-its-record-never-as-a-sources),
[REC-8](records-and-copies.md#rec-8-every-record-not-had-has-the-records-menu)).

### WNT-1 Requested takes Want's place, and does one thing

Once a record is asked for, Requested takes Want's place everywhere: the page's row, the record's sheet, every menu. A tap on it
opens the request's row in Requests. Its stage (approved, downloading) shows on the cover's mark and in that row. One word names a
request in every button and menu: Discover's "On its way" goes.

Planned: later (Discover and Want).

- **Never:** a Requested that's disabled; Want and Requested together; two names for one request.

From: the owner, 2026-12-02 (evening): Want unified "as much as appropriate"; decided: "Requested" everywhere.

Also: WU.3 (the plan's scenarios).

### WNT-2 A record only in someone else's own music is still wanted

A whole copy in a main library is everyone's; one in a person's own music is theirs alone. A request for a record that's
whole only in someone else's own music isn't done: it stays wanted until its asker has a copy in their own music.

That copy is made from the one that's here, and no fetcher is asked: at once where the record was here when it was asked
for, else at the server's next round, the oldest request first. The other person's copy is never moved or changed. A
copy that can't be made yet waits: for room or space (WNT-3), or for the library to be read again. One that fails says
why on the request's line. Where no copy can be the asker's, the request waits for an administrator (WNT-4).

- **Never:** a request done by another person's own copy; a fetcher asked for a record that's whole here; a copy made
  into the music of someone over their room.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) ("Already stored", amended
2026-11-18).

Also: I05, AL02.9 (the plan's scenarios).

### WNT-3 A Want of a record that's here waits for its asker's copy

A Want of a record that's whole here, in a main library too, is met by a copy into its asker's own music. While the
asker is over their room, or the server is below its disk floor, that copy waits, and the request with it: it says
"Waits for room" or "Waits for space", and isn't done, though a main library's copy shows for everyone. The server's
rounds leave it waiting. Once there's room or space the copy is made by itself, the oldest request first, and then the
request is delivered.

The floor doesn't hold a copy that takes no new space, nor an administrator's. Administrators have no room to be over.

- **Never:** a waiting request that says it's done; one delivered, by a round or by a Keep, before its asker's copy is
  made; one counted among those that arrived short.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) ("Room" and "The floor",
amended 2026-11-18).

Also: RF17, AL03.1 (the plan's scenarios).

### WNT-4 A record that can't be copied for its asker waits for an administrator

A record can be whole only in someone else's own music, with no copy to be made for the one who asks: their own music is
switched off, or its owner switched off the music it's in. The request then says "Waits for an administrator". No fetcher is
asked, and nothing is copied before an administrator has answered.

An administrator answers it by saving that copy into a main library: with Save to on the record's page, or with Approve on the
request. That is one act. Pressed twice, or in both places, it makes one copy. The next round then delivers the request. The
Requests page lists what waits so, for those who answer requests, with whose it is; Health lists it too, and opens the record.
Taking the request back refuses it.

Every round looks at it again. Once a copy for its asker can be made after all, it's made as WNT-2 has it. If the only copy is
deleted before an administrator has answered, the request is cancelled by itself, and says why.

- **Never:** a fetcher asked for it; a copy made before an administrator's; a request that says the record is in the library
  and stays open.

From: the owner, 2026-12-25 and 2026-12-26 (Approve on the request), by question.

## History

The rules above came from these, kept as they were:

- The plan's scenarios SCENARIOS-WU (2) (WU.3) of 2026-12-02, as the owner decided them that evening; it
  replaced SCENARIOS-WU (1).
