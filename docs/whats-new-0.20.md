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
