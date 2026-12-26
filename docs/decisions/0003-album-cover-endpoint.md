# 0003: Album covers are read from the album folder

- Status: accepted
- Date: 2026-10-12

## Context

The page should show the cover of the album of the playing track, and nothing more (no playlist covers, no
galleries). Curated album folders contain a cover image, so Jellyfin's image API is not needed.

## Decision

`GET /api/cover/{item_id}` resolves the Jellyfin item (the cached lookup used for the playing track), derives its
library entry as in 0002, takes the entry's directory and serves the first existing file of: `cover.jpg`,
`cover.jpeg`, `cover.png`, `folder.jpg`, `folder.jpeg`, `folder.png`, `front.jpg`, `front.png`, matched
case-insensitively. No resizing; the browser scales. The response has the right `Content-Type`, an `ETag` made from
modification time and size, `Cache-Control: public, max-age=86400`, and 304 for a matching `If-None-Match`.
Everything else is a 404 with a short JSON error: unknown item, track outside the library, no cover, files over
10 MB. The file is read once, never kept in memory.

Security rules:

- The item id from the URL is only a lookup key for Jellyfin (and must look like an id); it is never part of a path.
- The directory comes from the library entry, which must contain no `..`, `.` or empty components, no backslash,
  no NUL, and must not be absolute or sit directly in the library root.
- Only the fixed candidate names are ever opened; nothing from the request chooses a file name.
- The music folder, the album folder and the cover file are canonicalised and must lie inside the music folder, so
  a symlink pointing outside is never followed. The cover must be a regular file.

## Consequences

- A replaced cover shows up after the browser's cache expires (up to a day) or on the next ETag check.
- Large covers are sent as they are; the 10 MB cap bounds memory use.

## Amended (2026-11-07): lists and grids get sized covers

"No resizing" was about the playing track's cover. A grid of a hundred records fetched each whole, up to 10 MB each in the
server's memory, and a 3000 by 3000 picture is 36 MB decoded on a tablet (finding 86). The owner's call: lists and grids ask a
size, the player and a panel keep the whole one. The page asks the least of a few sizes that fills the box a cover is drawn in,
in the device's pixels (`lib/coverSize`, `lib/Cover`'s `whole` for the player and a panel's own). Cratarr makes each size once
and keeps it in decision 0030's disk cache, which Subsonic clients' sizes share, and answers a size no larger than a device's
small covers (D13) with those. A size made before costs no read of the picture. Only a size made now reads it, one at a time,
so asks waiting their turn hold nothing.

## Amended (recorded 2026-12-24): the picture in the track, and the record's cover

- 2026-10-19: a folder with no cover file answers with the picture inside the track: a cover lives inside every track
  as well as beside it ([0053](0053-covers-inside-the-files.md)).
- 2026-12-08, the owner (0.19.1): one way a cover's address answers, "its record's cover at a list's size, its record's
  whole, or the picture in the track's own file". A track whose file has none shows its record's cover, and a record
  whose cover was chosen in Cratarr's store shows that, never a file's own picture. A cover is kept as a record's is:
  for good where its address carries the cover's stamp ([0107](0107-pictures-are-facts-with-one-picker.md) point 4),
  else an hour, in place of "public, max-age=86400".
