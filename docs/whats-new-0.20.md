# What's new in 0.20

Since 0.19.10. Cratarr's own code has moved: each part of the server now stands with what it belongs to, and the page the
same way. That is what 0.20 is, and you should notice nothing of it. What you can notice is below.

## Changed

- **"Written to files" in Settings offers types and years alone.** Its switches for genre, style, mood and tags wrote
  nothing, as no page led to their review. What you chose there is kept.
- **Settings ends each section as every other panel does,** without the extra empty room at the bottom.

## Fixed

- **After signing out, the next person to sign in starts on Home,** not on the page the one before was on.
- **Search finds a record by its new words after an edit,** also where the edit leaves the library with as many tracks as
  before.
- **A Want that arrived short is called that in Health and on Home,** where both said only "Finding".

## For who runs Cratarr

- **The first start builds the library again, once.** Nothing is moved or converted. It takes a few minutes, in which the
  lists still fill.
- **It opens data of 0.18 and later.** On an older data folder it stops at the start and changes nothing; its log says what
  to do: install 0.18.x, start it once, then 0.20.
- **Going back to 0.19.10** is its image on the same data folder. Only a folder made new by 0.20 cannot go back.

## 0.20.1 (2026-12-26)

### Finding your way

- **The search opens at once on a page still loading,** and Home gives way to it: as soon as you type, what Home was still
  loading waits until you are done, so the results come first.
- **Back changes one thing at a time:** with a panel open it goes back through the panel and closes it, then through the
  page. A search comes back when what you opened from it closes, and choosing a filter leaves the panel open.
- **A page that takes a moment to load shows the loading sign again.** Since 0.13.0 it stayed empty until everything was in.

### What you have is no longer listed as missing

- **An album you have in another pressing** isn't, on the artist's page, on a label's and in Discover. When you ask for one
  edition, it's still that edition you get.
- **Nor a record by two artists,** on the second artist's page.
- **Nor a deluxe or expanded edition when you have the regular one,** and the other way round. Live versions, remixes and
  reissues are still listed.
- **Nor an album whose title is spelled a little differently there,** or that has a second Bandcamp page.
- **An album you don't have is listed as missing** also when only its Discogs master tells it from one you have.

### Playing on another device

- **A track you exclude there stops,** and the next one plays. It used to play on, under the name of the track after it.
- **Removing, moving or jumping to a track there never hits a different track.**
- **What a player is shown to play is always what it plays,** and Health says when one went on with a track its queue no
  longer held.
- **A browser or desktop player no longer goes silent to other devices** when the server once fails to answer it.
- **Previous or Next held on a Kodi skips the track,** as a tap does.

### Requests and records

- **What arrives for your request is yours to add or delete,** also when part of the record was here before you asked. When an
  administrator deletes it, your request closes.
- **The right to ask for music is called "Request records",** as everything else says records.
- **A record in two people's own music can be edited by the one whose copy came first.**
- **A record you don't have is kept, with its artist, while Soulseek's list can't be read.**
- **About marks every source that has the tracklist shown.**
- **Playlists found in a Music folder named later** reach an app that had connected before.

### Pictures and visuals

- **Large pictures are read one at a time, and one with enormous dimensions is refused.** Either could take much of the
  server's memory.
- **The visuals' dice, held, only roll everything,** and the visuals' help says what is there now.

## 0.20.2 (2026-12-27)

### Repeat and the queue

- **Repeat is one of Autoplay's choices now,** in More music, beside Stop and Similar. The next round waits, marked, at
  the end of the queue, and the round played makes way. Repeat one is gone: to hear a track again, play it next.
- **A queue that would fill itself again asks first,** when you clear it or take out its last track: stop after this
  track, or keep going.
- **Adding or moving a record leaves it playing,** on every player; it stopped for up to a few minutes. Only where files
  are converted on the way in does the player still stop, and it goes on by itself.
- **A FLAC plays to its very end,** so a record that plays through has no gap where a file had something behind its
  sound.
- **A browser and a Kodi keep their queue** when their music is moved elsewhere, and a Kodi that comes back later stops
  instead of playing on beside the other player.

### Discover

- **Discover looks for music by itself, every night,** so it is up to date when you open it, and it reads far more of
  your artists than a look did.
- **Each of its pages has its own room.** Fresh shows every new record by your artists of the last 90 days; Gaps no
  longer takes its place.
- **It keeps what it knows when ListenBrainz or MusicBrainz doesn't answer,** and asks for the rest later.
- **More albums can be heard:** from the artist's own Bandcamp page, where the artist is linked to one and it has that
  album. A record you don't have plays from it too, once its tracks are the same.

### Finding a record

- **The search finds a record at Discogs and MusicBrainz by its artist and title,** however far down their lists it
  stands, and at Discogs by a track on it.
- **A Discogs link pasted in the search opens its record,** unofficial ones too.
- **It says when MusicBrainz or Discogs didn't answer,** with Try again. While one is busy, the other's records already
  show.
- **A record that isn't here shows its tracks from Discogs, also without a link,** when Discogs has exactly one of that
  artist, title and year. The page says that they were found by name.
- **A link you paste on a record shows its own tracklist,** no longer another release's.
- **More artists show their members, relations and pictures,** also while MusicBrainz is busy.
- **A label you find with the search opens its page.**

### Requests and Soulseek

- **A track a few seconds shorter or longer than listed is no longer refused when the difference is silence.** Up to ten
  seconds, its sound decides. A folder with such a track is offered too: last, and only with your tick.
- **A request says what holds it up,** such as files being checked, Lidarr not answering, or nobody on Soulseek
  answering.
- **Requests lists what waits for an administrator, with Approve on each.** A record that only someone else has in their
  own music waits there too, where no copy can go into yours.
- **A request without a tracklist can be searched by the one Discogs has under its names.** It says so, and nothing is
  fetched without your tick.
- **A record is placed as soon as you take its last track.** It could wait up to a week.

### Damaged files, and moving records

- **A record with a damaged track waits while a good copy of that track is looked for on Soulseek.** Then everything is
  added at once. Its row says which track it is; Cancel conversion takes it back.
- **A FLAC with sound missing counts as damaged,** and an empty download is called empty.
- **A record waiting in Incoming is heard again when you open it,** so a damaged file shows before you add the record.
- **A move cut off by a restart begins again by itself,** and a record that doesn't fit on the disk is refused before
  anything is touched.

### In the Android app

- **Mobile data does what it says:** All downloads over mobile data too, None leaves Cratarr alone there. The choice was
  shown and changed nothing, so set it once more.
- **A shuffle leaves the tracks you added in front,** also from the lock screen and in a car.
- **A track counts as played after half its length or four minutes,** as on the page.
- **Turned away by a proxy, the app no longer asks you to sign in.**

### Everywhere

- **Every list is ordered the same way:** a leading "The" is left aside, 2 comes before 10, and what isn't known comes
  last.
- **A length and a size read the same everywhere.**
- **A record's problems show at once,** also while the library is being built again.
- **Undoing several things at once says how many were undone,** and why the others were not.
- **A service that can't be reached is named.**

### For who runs Cratarr

- **Going back to 0.20.1** is its image on the same data folder. A player whose queue is on Repeat starts with an empty
  queue there.
- **The MCP server's `search` can also show what is beyond your library,** when asked to (`beyond`).
