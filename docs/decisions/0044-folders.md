# 0044: Folders, chosen and shown

- Status: accepted (the owner, 2026-10-17: "Approve.")
- Date: 2026-10-17
- Builds on: 0009 (libraries and their uses), 0032 (Cratarr is its own source), 0034 (each library's own settings)

## Context

Cratarr's own source finds its libraries itself: the music folders under what is mounted into its container (0032).
Settings → Libraries can only give each one a use (Music, Incoming, not used) and its settings (0034). A folder it does
not find (empty, nested deeper, no audio yet) cannot be added; one it finds cannot be removed. Paths show as text,
without browsing, free space, track count or whether Cratarr can write there until something fails. What writes into
Music (the playlists' folder, the trash, file naming) sits in different places; other servers' paths (Jellyfin's) are
mapped to Cratarr's mounts silently, with only a warning when that fails. The owner: "less than nominal path
management", asked how comparable apps do it.

Jellyfin's and Plex's libraries, the *arr apps' Root Folders (Lidarr, Sonarr, Radarr) and Audiobookshelf all have a
folder added explicitly, picked in a browser of what the server can see, shown with its path, free space and problems;
nothing is added unasked. The *arr apps add a remote path mapping where another app sees the same files elsewhere.

## Decision

**One Folders list** (Settings → Libraries), the Root Folders model:

1. **Folders are chosen.** Each is a row: its name, its path as Cratarr sees it, its use (Music, Incoming, Off), and a
   status line: tracks, free space, writable or not. A folder that is gone or cannot be read says so in one line.
2. **Add folder** opens a browser of what Cratarr can see (its mounts only, nothing above them), each folder with how
   much audio is in it and whether Cratarr can write there. The music folders Cratarr finds by itself are offered as
   suggestions to add, never added silently.
3. **Remove** stops using a folder; its files stay as they are.
4. **What writes into a Music folder is under it:** the playlists' folder, the trash and how long it keeps things,
   file naming.
5. **Other servers** get a path mapping row only where their paths do not map to Cratarr's mounts by themselves.
6. **Mounting** a disk or share into the container stays outside Cratarr (a Docker change); Cratarr keeps its one-line
   hint for a folder it cannot see.
7. **Nothing changes on the day:** the libraries found today become chosen folders once, by themselves.

Errors are one short line; no other prose.

## Consequences

- A new folder (an empty Incoming, a second disk) is added before music is in it, and nothing appears unasked.
- Problems (read-only, missing, a full disk) show before an action fails.
- The libraries' ids stay their paths, so uses, policies and everything kept by library carry over.

## The work

- Cratarr's own source listing the chosen folders and offering the found ones as suggestions (`source/cratarr.rs`'s
  library methods).
- The browser, the folders' status (free space, writable, tracks), the settings and their one-time carry-over, the
  path mappings, and the page.

## Amended (recorded 2026-12-24): main libraries, what lies under them, ids for life

- **Uses** (2026-11-02): Music became main, any number of them, equal, beside Incoming and not used
  ([0096](0096-libraries-equal.md) points 2 and 3); each account's own music lies in a folder of its own
  ([0101](0101-own-music-one-track-id-library-on-the-device.md) point 9).
- **What writes into a Music folder** (2026-11-02): the playlists' folder is no longer under it. Playlists are in
  Cratarr's database, their `.m3u` copies written into a folder of their own (0096 point 1; 0101 point 12). Each library
  keeps its own trash ([0034](0034-one-library-page-and-moves.md), amended 2026-10-16), and how long is one Retention
  setting for every library (the owner, 2026-11-02: "we can delete from any library, so this should probably be called
  retention instead of incoming").
- **Ids** (2026-11-07): "The libraries' ids stay their paths" no longer holds. A library's folder has an id for life,
  so a rename or a moved mount keeps its switches (0101, amended 2026-11-07;
  [MTC-5](../reference/spec/records-and-copies.md#mtc-5-a-gone-file-is-found-by-its-own-facts-first-never-by-a-guess)).

## Amended (2026-12-25): the path mapping row waits

Point 5's path mapping row for another server is not built. It is kept for later (the owner, 2026-12-25; [Plans](../plans.md),
*Cratarr across devices and machines*): someone else's server may see the same folders under other paths.
