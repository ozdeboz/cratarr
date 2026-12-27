# Changelog

Every release of Cratarr, newest first: what is new, what changed and what was fixed, as a person using it sees it.
From 0.20 on, each change writes its line as a fragment (`docs/changes/<id>.md`) and the release's cut assembles them
here (`scripts/gate/notes.mjs`); the releases before it were folded in from their What's New pages.

## 0.20.2 - 2026-12-27

### New

- **A record with a damaged track waits while a good copy of that track is looked for on Soulseek**, then everything is added at once. Its row says which track; Cancel conversion takes it back.
- **A Discogs link pasted in the search opens its record**, a release's or a master's, unofficial ones too. If it isn't here yet, Cratarr asks Discogs for its names first.
- **Soulseek also offers a folder with a track listed up to ten seconds shorter or longer.** It comes last, says how far off it is, and is fetched only when you tick it.
- **A queue that would fill itself again asks first.** When you clear it, or take out its last track, with Repeat or Autoplay on: stop after this track, or keep going.
- **The search finds a record at Discogs by a track on it.** Where no album holds your words, records with a track of that name come first, and each says which track.
- **A request without a tracklist can be searched by the one Discogs has under its names.** What that finds says "Tracklist found by name" and is only fetched once you tick it.
- **A record that isn't here shows its tracks from Discogs even without a link to it**, when Discogs has exactly one record of that artist, title and year. The page says that they were found by name.
- **Requests lists what waits for an administrator, with Approve on each.** Whoever answers requests sees whose it is. Approve saves the record into a main library, as Save to does on the record's own page, with the same Undo.
- **The MCP server's `search` also shows what the page shows beyond your library**, when asked to (`beyond`): the records MusicBrainz and Discogs have, in the page's order, and which source failed.

### Changed

- **A track from Soulseek a few seconds shorter or longer than listed is no longer refused when the difference is silence.** Up to ten seconds, its sound decides; one that breaks off is still refused.
- **A move cut off by a restart begins again by itself.** Adding or moving a record that stopped while its files were still being copied was forgotten, and had to be asked for again. If a folder of it is not there yet at the start, or is still empty because its share is not up, it waits for it. If it can no longer be done, the record stays where it was and Health says why.
- **A record that does not fit is not moved.** Adding, moving, saving or replacing a record on a disk without room for it is refused before anything is touched, and says how much more room is needed. Music that plays from it plays on.
- **A record you don't have plays from its artist's own Bandcamp page more often.** Where no source names its page, Cratarr looks in the account the artist is linked to when you open the record or want it, and uses the page if its tracks are the record's.
- **A request for a record that only someone else has in their own music can wait for an administrator.** It does where no copy can go into your own music. It says so, and nothing is fetched or copied until an administrator saves the record into a main library.
- **A downloaded file with nothing in it is called empty.** It used to show the decoder's own words.
- **Discover looks for music by itself, every night.** It is up to date when you open it, and it reads the albums of far more of your artists in a night than a look did. It stops after two weeks without a visit, and "Pause background reading" holds it.
- **More of Discover's albums can be heard.** An album MusicBrainz links no Bandcamp page of now plays from its artist's own Bandcamp account, where the artist is linked to one and it lists an album of that title.
- **Every list is ordered the same way.** A leading "The" is left aside, 2 comes before 10, and what is not known, such as a year or a tempo, comes last whichever way you turn the list. A crate and a playlist could put the same artists in a different order.
- **A request says when nobody on Soulseek answered.** It used to read the same as answers without the whole record.
- **Repeat is one of Autoplay's choices.** You find it in More music, beside Stop and Similar, and the button there shows it. The next round waits marked at the end of the queue, and the round played makes way, so a queue of six stays six. A shuffle mixes the round that waits. Repeat one is gone: to hear a track again, play it next. On a Kodi too.
- **Tracks that wait only because their length differs are checked once more.** Where the difference is silence, the track is taken by itself, and you needn't tap it.

### Fixed

- **A browser keeps its queue** when Cratarr stops it because its music moved elsewhere while it was out of reach. It was left with nothing to go on with.
- **Adding a record with a damaged track says which track it is**, and that nothing was moved, instead of "unexpected end of file".
- **A FLAC with something behind its sound plays to its end.** A tag there, or what an older, longer file left, cost up to the last tenth of a second when Cratarr converted the file or streamed it to a browser, and a record that plays through got a gap.
- **A FLAC with sound missing counts as damaged**: one cut short passed as whole when it was heard, and one with a stretch gone bad was converted with a gap.
- **A Kodi stops once it is back** when its music was moved to another player while it could not be reached. It played on beside that player.
- **A Kodi keeps its queue** when Cratarr stops it because its music moved elsewhere, and when it is sent something with no tracks in it. Both emptied it.
- **A label you find with the search opens its page.** One that Cratarr had no page of yet opened as a playlist that could not be read.
- **A track's length and a file's size read the same everywhere.** One track showed 2:59, 2:60 or 2:00, and one file 8 MB or 8.4 MB, by where you looked.
- **A link you paste on a record shows its own tracklist.** Another release's list could stand under it, and a pasted Discogs master came beside a wrong one. It now takes its place.
- **A play in the app counts by what you heard.** A track counts as played after half its length or four minutes, whichever comes first, as on the page. The app waited for nine tenths of it, and a jump there counted.
- **A browser sent something with no tracks in it says it did not start,** and why. It said nothing.
- **A record waiting in Incoming is heard again** when you open it, wherever you open it: each track is played through for damage and looked up by its sound, so a damaged file shows before you add the record. Its card stayed on "Being heard".
- **A record's problems show at once,** even while the library is being built again. Each time, Cratarr read the whole library to find them.
- **A request no longer stays open when its record moves into someone else's own music.** You get your copy as usual.
- **A request says what holds it up.** It says that its files are being checked, that Lidarr can't fetch it or isn't answering, that Soulseek didn't answer, or that Soulseek is off. Until now it kept its last word, such as "Being fetched · 100%".
- **The search says when MusicBrainz or Discogs didn't answer**, with Try again, and no longer skips records as you scroll on. While one is busy, the other's records already show.
- **A service that can't be reached is named.** A page said "A connection did not answer in time" where MusicBrainz, Last.fm or another service didn't, without saying which.
- **A shuffle in the app leaves the tracks you added in front.** With the device's own music or another server, a shuffle from the lock screen or a car mixed them with the rest. It goes by the page's rule now.
- **A record is placed as soon as you take its last track.** It could wait for its next Soulseek search, up to a week later.
- **Adding or moving a record leaves it playing**, on every player and to any disk: it stopped for up to a few minutes. The new files come first, and each old one goes once nobody plays from it. Where files are converted on the way in, the player still stops and carries on by itself.
- **The search finds a record at Discogs or MusicBrainz by its artist and title**, however far down their own list it stands: what holds all your words comes first.
- **More artists show their members, relations and pictures.** Cratarr now sees who an artist is by the records you have, also while MusicBrainz is busy.
- **Discover keeps ListenBrainz's picks when ListenBrainz doesn't answer:** its recommendations, Weekly Exploration and new releases each stay as they last were, with their date, instead of leaving Fresh and Alike empty until the next day.
- **Discover keeps what it learnt of a record when MusicBrainz doesn't answer:** its tracks, its length and where to hear it. They went with every look made while MusicBrainz was busy, so *Leave out what can't play* could empty Fresh. What is missing is asked for again every quarter of an hour.
- **Discover's look no longer waits on MusicBrainz album by album while it doesn't answer.** It stops asking after three in a row and shows what it has; the missing tracks and links follow by themselves, and Discover says so.
- **Each of Discover's pages has its own room.** All four shared one list of 500 records, and Gaps took most of it, so Fresh missed new records by your own artists. Fresh now shows every one of the last 90 days, and Gaps a few records an artist, so more artists have their turn.
- **Mobile data does what it says.** In the app, under Sync: All downloads over mobile data too, and None leaves Cratarr alone there, so only what is on the device plays. The choice was shown and changed nothing.
- **Reads from MusicBrainz keep their pace while it is busy for everyone.** They had slowed down fourfold, as if you had asked too much.
- **MusicBrainz answers again when it's busy.** On busy days it turns most questions away, and Cratarr then left it alone for up to a minute. It now asks again after a second, as MusicBrainz says, so searches, tracklists, members and links come in.
- **A search is never given the answer to another spelling.** "rem" got what "r.e.m." had found at Discogs, and was not asked itself.
- **Replacing a track asks you to sign in again when your session has ended.** It said "Cratarr said 401."
- **The last track of a Kodi's queue stops when you take it out or exclude it.** It used to play on to its end.
- **Turned away by a proxy, the app no longer asks you to sign in.** Where the way in from outside refuses the device, Cratarr did not answer, so the app says it's out of reach, as the page does. It still holds its requests back.
- **Undoing several things at once says how many were undone** when one can't be any more, and why, with Redo for the others. It said that it failed, or that all of it was undone.

## 0.20.1 - 2026-12-26

### New

- **Health says when a player went on with a track its queue no longer held.** One line per player.

### Changed

- **The right to ask for music is called "Request records" in Settings,** as everything else there says records. Someone without it reads "Requesting records is not on for this account". Who has the right stays as it was.

### Fixed

- **A deluxe or expanded edition is no longer listed as missing on the artist's page when you have the regular one,** nor the regular when you have the deluxe. Live versions, remixes and reissues are still listed.
- **Previous or Next held on a Kodi skips the track,** as a tap does. It did nothing.
- **A picture with enormous dimensions is refused,** where opening it could take half of the server's memory: for a crate or an album, and inside a music file alike.
- **A label's page no longer lists an album as missing when you have it in another pressing.**
- **A page that takes a moment to load shows the loading sign again.** Since 0.13.0 it stayed empty until everything was in.
- **What a player is shown to play is always what it plays.** If a player goes on with a track its queue no longer holds, it gets its queue again.
- **A browser or desktop player no longer goes silent to other devices** when the server once fails to answer it. It gives up after ten seconds and reports again.
- **A record by two artists is no longer listed under "Not in your library" on the second artist's page** when you have it.
- **An album you have is no longer listed as missing because it's on a second Bandcamp page,** the label's beside the artist's. If the two pages are known to have different tracks, it's still listed.
- **An album you have is no longer listed as missing on the artist's page because its title is spelled a little differently there:** "&" for "and", an accent, or a leading "The".
- **About marks every source that has the tracklist shown,** where MusicBrainz and Bandcamp list the same tracks: it marked only the first. On a record you have, it now marks the sources of a list an administrator picked.
- **An album you don't have is listed as missing on the artist's page** also when only its Discogs master tells it from one you have of the same title.
- **Removing, moving or jumping to a track on another device never hits a different track.** If that device no longer has the track, nothing changes there.
- **A track you exclude from another device stops playing there,** and the next one plays. It used to play on, under the name of the track after it.
- **An album you have in one pressing is no longer listed as missing because of another,** on the artist's page and in Discover. That holds when you have two pressings and it's a third, too. When you ask for one edition, it's still that edition you get, and it stays on the artist's page until your request ends.
- **Back changes one thing at a time:** with a panel open it goes back through the panel and closes it, then through the page. A search comes back when what you opened from it closes, and choosing a filter leaves the panel open.
- **A record you don't have keeps its artist while Soulseek's list can't be read,** also when Discogs' list of that artist leaves it out. Once the list is put back or removed, it goes as before.
- **A record you don't have is no longer forgotten while Soulseek's list can't be read.** The daily clean-up now waits until the list Cratarr set aside is put back or removed, as Health describes.
- **Large pictures are read one at a time.** A few uploaded for crates at the same moment could take all of the server's memory, and stop it.
- **Playlists found in a Music folder that is named later reach an app that had connected before.** It was not told of them.
- **The visuals' dice, held, only roll everything.** Their help no longer opens over the picture with it; it comes by `?`.
- **A record that's only in two people's own music can be edited by the one whose copy came first,** also where nobody knows when the other copy came. That one's owner got the right instead.
- **The search opens at once on a page still loading,** and Home gives way to it: as soon as you type, what Home was still loading waits until you are done, so the results come first.
- **The visuals' help says what the dice, the pins, Snapshots, Undo and Reset do now,** where it still told of the visuals from before the rack.
- **What arrives for your request is yours to add or delete,** also when part of the record was here before you asked for it. And when an administrator deletes it, your request closes instead of staying open.

## 0.20.0 - 2026-12-26

### Changed

- **For who runs Cratarr: it opens data of 0.18 and later.** On an older data folder it stops at the start and changes nothing; its log says what to do: install 0.18.x, start it once, then 0.20.
- **Settings ends each section as every other panel does,** without the extra empty room at the bottom.
- **For who runs Cratarr: the first start builds the library again, once.** Nothing is moved or converted. It takes a few minutes, in which the lists still fill. Going back to 0.19.10 is its image on the same data folder; only a folder made new by 0.20 cannot go back.
- **"Written to files" in Settings offers types and years alone.** Its switches for genre, style, mood and tags wrote nothing, as no page led to their review. What you chose there is kept.

### Fixed

- **A Want that arrived short is called that in Health and on Home,** where both said only "Finding".
- **After signing out, the next person to sign in starts on Home,** not on the page the one before was on.
- **Search finds a record by its new words after an edit,** also where the edit leaves the library with as many tracks as before.

## 0.19.10 - 2026-12-24

### Changed

- **Less memory after new music:** the library, the crates' facts and the radio are built from fewer copies of the same
  tags. In our test of a busy server the peak went from about 650 MB to about 550.

### Fixed

- **A seek inside an MP3 on the iPhone plays from the place you asked,** where it went silent or on to the next track
  (pull request #15).
- **A track's Favourite comes back by itself** after Cratarr was out of reach for a moment; until then the menu keeps it
  in its place, disabled.
- **A placeholder date is no year:** "0001" or "0000" in a file's tags no longer gives a folder, a playlist's row or an
  Incoming card a year. A real old one, such as an opera's 1870, stays.
- **A playlist's row shows its record's year,** the one the record's own page shows.
- **A label you put Out stays Out,** also after its last record left and its music came back.
- **A discography stops asking MusicBrainz for artists it can't know,** those another source named, so the others are read
  sooner (pull request #16).
- **A favourite counts for its own account's crates alone.** Where a media server keeps one user's favourites, another
  account's crates see a new one within a minute.
- **A tag Cratarr writes reaches the disk before it takes the track's place,** so a power cut leaves the old file or the
  new one. The file keeps its owner where Cratarr may set it, and a write that fails leaves no copy behind.

## 0.19.9 - 2026-12-20

### New

- **A record you don't have plays the tracks its Bandcamp page has,** each row the page's preview; a row the page
  doesn't have stays unplayable.
- **A sidebar section can stay open** while you pick its links: "Keep the sidebar section open" in Settings → Layout,
  off by default. Thanks to izzypeuleu (PR #13).
- **A request says what fetches it,** Lidarr or Soulseek ("Soulseek searches for it" for a Discogs-only Want), or in one
  line why nothing does; Hand over again shows only then.
- **Ask Lidarr again** hands a Want Lidarr didn't take back to it, Soulseek's search left as it is.
- **A Want that arrived short says "Arrived short: 9 of 10 tracks",** and **Accept** takes it as delivered, with Undo: for its
  asker, or anyone who answers requests.
- **Health lists the Wants that arrived short,** each with its Accept.
- **Health counts the Wants Lidarr refused,** with the newest reason, and **the Wants nothing fetches,** each saying why.
- **A record found by a name search confirms itself** when its tracklist matches your files in Music or your own music,
  for Discogs and MusicBrainz alike, and goes back to a guess if the files stop matching. A copy waiting in Incoming
  doesn't count yet. **"That's it" is yours,** and nothing undoes it.
- **Cratarr says when it can't write in a library:** what needs to write there isn't offered, a write the disk refuses
  says "Cratarr can't write in {library}" and is not offered again, and Settings shows which library is read-only.
- **The MCP has a `requests` tool:** your account's requests, each one's state, what fetches it, and whether Accept is
  open.

### Changed

- **A page playing music takes a new Cratarr between tracks,** where it kept the old one until it stopped.
- **The playing dots step four times a second,** the same look without keeping the graphics busy every frame.
- **An artist field that gives one name two ways shows the plain one** on its songs and its record ("A Hawk and a
  Hacksaw" beside "hawk and a hacksaw, a"), and **a name in sort form alone shows turned round:** "Beatles, The" as
  "The Beatles".
- **"and" between two artists prints as "&"** everywhere a credit is shown.
- **A record's artist chip names the artist it opens.**
- **A record's genre rows below a short profile run the panel's whole width.**
- **A track row names its artists only where they are others** than the record's.
- **A title condition is found however it is written:** "record titles starting with …", "whose title", a bare "starts
  with", quotes or none.
- **Users moves someone's music only where both libraries allow it,** and says how many records can't be moved.
- **A copy into your own music** says when Cratarr can't write there, and why.
- **A play scrobbles only past the services' floor:** a track over 30 seconds, heard for half its length or 4 minutes.
  Cratarr's own history still keeps every play.

### Fixed

- **Space types a space in every field,** a name you write in place too, instead of pausing the music.
- **A tap on a row in a full queue plays the track you tapped,** not a moment of another.
- **An artist every track spells another way is the album's one artist:** "YĪN YĪN" on the tracks and "Yin Yin" on the
  album are one chip.
- **A Want Lidarr was away for is asked again** once it answers, at the next round.
- **A download placed for a record with no files is that record's copy,** its missing or extra tracks shown on it, and
  one placed as another edition of it joins it at the next start, its plays and favourites with it.
- **A classical record's card says its artist, then its performers,** never the performers in the artist's place.
- **A record you don't have never flashes "Missing file"** on its rows while it opens.
- **A section says "none" once a source answered with nothing,** and a source that answered quiets no other's failure;
  Discogs' "none" as a catalogue number is no number.
- **Two saves of a crate at once both keep,** the later one after the first, and a crate whose name ends in a space no
  longer reads as refused.
- **A row with a long artist line keeps its pane's width,** the line cut short with an ellipsis.
- **Your favourites crate fills in by itself** once your music server answers with your favourites, with no reload.
- **Subsonic apps show a playlist's tracks where they are now,** so a Replace that moved a file plays at once.
- **Soulseek's file check no longer holds up the folder pass,** which could stand still for half an hour.

## 0.19.8 - 2026-12-20

### New

- **A crate can hold records or tracks by their title:** a title condition, typed and on its own row, read alike on the
  server and on a device's own library.

### Changed

- **Search's records come in Best match order while you type,** a record whose name matches the words better first.
- **A record's header runs its words around its profile** on a wide panel, then the whole width below it.

### Fixed

- **An artist named in sort form** ("Hawk and a Hacksaw, A") is one artist with the plain name, which is the one shown.
- **A record with no source at all says "No source"**, where it used to say a MusicBrainz id was missing.
- **The Requests page counts every request,** no longer stopping at 200, and older ones come in as you scroll.
- **Jobs waiting for memory take their turns by one rule,** so checks no longer wait behind one crate-facts build after
  another (issue #12).

## 0.19.7 - 2026-12-19

### New

- **A Bandcamp record's sheet has Shuffle, Play next and Add to queue,** as its card menu has.
- **A Bandcamp album link pasted in search** opens its view.
- **Started again with --player,** the app comes to the front with the full player open over the page.

### Changed

- **Tapping a track already in the queue plays it there:** the queue moves to it, and tracks you added by hand stay.
  **A track already played starts again as a new entry**, so the queue's past only grows.
- **The artist page lists and plays every record of the artist,** whatever the libraries' switch says (as New for you
  does).

### Fixed

- **The app (Android): a player silenced by another app** (a voice input, for one) shows paused, and one Play plays it
  again.
- **Files with no album or no artist named** are gathered by their folder, so untagged folders no longer run together as
  one "[Unknown Album]"; a record's disc folders stay one record.
- **Soulseek's sheet no longer fails** when a folder set aside twice was listed twice; it is one entry, with both
  fetches' reasons.

## 0.19.6 - 2026-12-17

### New

- **Choosing This device while it drives a player that plays asks:** "Move music" brings the music here, as before;
  "Decouple music" only takes this device's controls back and leaves that player playing.
- **Previous and Next on the mini player:** two rows in Settings › Layout, off until switched on; the swipe stays.
- **The cover has five zones** (its corners and its middle, which draws a larger button) for Play and the heart; a card
  not edited keeps Play upper right and the heart lower left (#9).
- **A full panel has Close** beside Back and Home: it closes every level and leaves the page as it was (#8).

### Changed

- **A Play makes a new queue:** Play and Shuffle start a new queue, and a New queue toast's Undo takes the old one up
  again. Tracks you added by hand are kept or cleared as a sheet asks (Keep, Clear, "Always do this", also in Settings'
  Player part); where no sheet can show (a car, the lock screen, Home Assistant) they are kept. A row's tap still plays
  the track now and leaves the queue as it was.
- **Every radio replaces the queue** and keeps to its artist, label or crate for as long as it runs, with the same short
  Undo (#7).
- **The card's heart is the icon set's heart:** on the cover a green circle like Play's, in the rows the accent's heart.
- **Chips after the artist** each have " · " before them, and **library dots after the artist** show, with room from the
  name (#9).
- **A failure says what failed** in plain words, never a bare status such as "Server returned 500".
- **Every error a page or the app shows is in Cratarr's log,** a request the page gave up on too (#6).
- **The queue keeps at most 500 played tracks** behind the playing one, so Repeat all and Autoplay no longer grow it for
  days.
- **A closed window goes to the tray only where one shows;** where none does (GNOME as Debian ships it) the app ends.
- **Every page the app shows keeps to Cratarr's address,** a popup's too; other links open in the computer's browser.
- **Every change to library files takes the one turn,** and a track's Add, a cover run and "Before adding"'s cover are
  kept as runs with an Undo that puts back only what they wrote. "Before adding"'s cover is kept in Cratarr's store, and
  no file of the copy changes.
- **A data file that cannot be read is set aside,** never written over (the conversion queue's too).
- **Soulseek's folders** are named by the library's naming rules, and **a fetch recognizes a file** on another recording
  of the same release group.

### Fixed

- **A track this device cannot play is skipped** with a line naming it, instead of a silent, stuck player.
- **The sleep timer's "End of track"** fires only when a track ends by itself; Next, Previous or a new play keeps the
  timer, which then pauses at the end of the track playing.
- **Radio's tracks are no longer lost** when the playing track's details arrive first.
- **A deleted playlist leaves every level of the panel,** as a deleted crate does.
- **A library switched off** reaches an open crate preview and search at once.
- **Crates alike is quick again:** each account's crates are read once and kept until the crates or the library change
  (#5).
- **The guest page** never shows an answer for words since changed.
- **Stay ready comes back after a restart** on Android 15, and **its notification is quiet:** least importance, no dot
  on the icon.
- **Kept items sync from the background** again; a pass that ends is logged.
- **A play from the page starts at the track tapped,** and no longer ends the app when the list it plays is shorter.
- **Volume keys step a driven player** once per press, also in a quick burst.
- **A play counted while scrobbles go out** no longer waits for them.
- **The media controls** are given the position only when it changes, so Linux desktops no longer hear four seeks a
  second.
- **A failed library build is built again** at the next check, and one that cannot follow its marks compares every row.
- **Each account's time of day** goes by its own page's clock.
- **Plays, stars and bookmarks follow a song to its new id.**
- **A heart from a player** reaches a favourites crate at once, and **ListenBrainz and Last.fm** switch and disconnect
  from Settings again.
- **The health check** dials the address the server is bound to.

## 0.19.5 - 2026-12-12

### Fixed

- **A stop lets its music go:** after a stop (Away stopping a player, say), a resume, a toggle or the media controls'
  play no longer starts the stopped track again while the page says nothing plays, and the track leaves the system's media
  controls.
- **Closing the full player leaves the record** you opened from a search: the search no longer comes back over it.

## 0.19.4 - 2026-12-11

### New

- **A Bandcamp album's artist** is found on MusicBrainz by its link, else its name. Its chip opens who was found, a
  candidate you pick is kept, and the artist's About says how Bandcamp found them, in a few words.

### Changed

- **Listeners are named by their source:** a record's and Discover's listener counts now say whose they are
  ("on ListenBrainz").
- **Artists listed in one tag** are read as separate people: a role tag's "A/B", an ID3v2.3 list joined by "/", and "|".
- **Every sheet's head copies its item**, the same way everywhere.
- **The globe is a step of the history** (Back closes it), and Home undoes a search.
- **A crate's and the Filter sheet's counts** say what the other conditions leave: each condition's values are counted
  over the tracks or records the rest of the filter holds, its own left out, sorted by that count, so the styles of Hip
  Hop are first when Genre is Hip Hop.

### Fixed

- **Discover's New artists** holds only artists you don't have yet.
- **A Discover card opens its record**, also when it has no Bandcamp preview, and **one album shows as one card**.
- **A panel beneath a covering player** is no longer drawn, so its buttons don't show through, and its ✕ is never a dead one.
- **A Bandcamp album's Want and Requested** are one state in every view, and every open page hears when your requests or
  a Bandcamp lookup change.
- **A settings read that failed** recovers as soon as the server answers again.

## 0.19.3 - 2026-12-11

### Changed

- **Only an administrator's key** reaches the MCP health tool, and only an administrator starts a library scan.
- **A change asked from another site's page** is refused.
- **The app trusts its home address** only once that address proves it is this Cratarr, by signing a challenge; the
  proof answers on the home network only.

### Fixed

- **A key of an account that is gone** lets no one in.
- **Tracking switched off on another device** stops this device's scrobbles too.
- **One listen ListenBrainz refuses** no longer drops the batch it came in.
- **A track from a server** shows its cover where it's published, without a sign-in.

## 0.19.2 - 2026-12-10

### New

- **Each list in a panel has its own Filter:** a label's records had and not had, an artist's records and those they
  appear on, a crate's and a playlist's tracks. It works on that list, offers only the conditions its records can answer,
  and is forgotten when the panel closes (Back brings it back). A record's panel has none.
- **A record you don't have** answers a Filter from its own facts: its year, type, label and artists.

### Changed

- **A label's and an artist's records not had** are read on Cratarr's own library, whichever server you look from.
- **The desktop app:** hidden to the tray (or minimized, on Linux), its page draws nothing (less CPU and heat), and a
  start from rest or a handover still sounds on time; its setup connects to every current server again; it runs on
  Electron 45.7.0.

### Fixed

- **A loader draws only where it can be seen:** a long crate's foot, out of sight under its first page, no longer moves
  for as long as its panel is open (about half a core); it moves only while more of the crate is read.
- **A crate searched or filtered reads on** while its foot stays in view, until the view fills or the crate ends: it no
  longer stops after its first page.
- **A crate deleted** right after its save closes every view of it: Back never reopens its empty builder.
- **A record's view with no record** is never opened.
- **A Kodi left on an expired link** is stopped within a minute, its playlist kept, and Health names it: it no longer asks
  for the link all night.

## 0.19.1 - 2026-12-09

### New

- **Artists perhaps one** in Health: names that may be one artist, each with Keep (join them) or Keep apart.
- **A record's tracks by disc,** and a vinyl record's sides ("Disc 1 · Side A").

### Changed

- **At the first start** about 3,400 files whose tags name an artist twice are read again in the background, a hundred at a
  time, and artists that were split by a spelling are joined (each a change in the journal you can undo).
- **An artist's discography** shows one card for the versions of one title, kind and date.
- **Basic or Advanced** is kept per device, for the page and the panel apart.
- **Soulseek's queue moves on:** a record waiting for its list to be chosen is set aside as "choose a list" (in Requests
  and Health), and a record whose copy is partly there no longer leads every round.
- **Dependencies with known security advisories** updated (zip, SQLite, the beat model's runtime, the FLAC encoder).

### Fixed

- **One band, one artist:** a file's main tag counts first, so a second tag's spelling no longer makes a second artist; names
  that differ only by accents, case or punctuation in one credit are one artist.
- **An artist's MusicBrainz id** stands only beside its own name: a joint credit or a compilation no longer lends it to a
  member.
- **A rock record is not classical:** the Classical page follows the genres the record shows.
- **Delete and Undo show at once.**
- **Global search** works the same from every page.
- **The player's full screen** is its own: leaving it puts back what was there.
- **A track's cover** answers as its record's at any size.
- **An artist's real name** is hidden when it only lists the members.
- **The desktop app** finds its server again.
- **Soulseek:** a release split into discs fetches each disc to its own folder, and a track's length is judged by one rule.
- **The MCP tools** see the libraries the key's account has switched on.

## 0.19.0 - 2026-12-08

### New

- **The types picker shows what it leaves out:** a type left out (a long-press, or a right-click or Ctrl-click with a
  mouse; or a "Type is not" row in the filter) is struck through, and the picker's label says so: "Records excluding
  classical", shortened to fit.

### Changed

- **At the first start** 0.19's step moves 0.18's data into its new places, once. Keep a copy of the data folder from before
  the upgrade: going back to 0.18 means restoring it.
- **One year per record:** the original one, the earliest of the files' and the release group's first release. The
  edition's year is in the record's details.
- **Genres and styles come from one store,** so every surface shows the same words; a list field's values (genres, moods,
  styles, artists) are split by their library's own encoding, never shown as one joined chip.
- **Basic or Advanced** opens a sheet saying what each shows; the button is lit while on Advanced.
- **The top bar is one glass on every page,** its buttons in one order, and a Settings part on a phone shows its crumb.
- **Lower memory:** the filter's builds are bounded per account, a newer one cancelling the older.

### Fixed

- **The Library keeps its type** when a panel closes.
- **A record whose last track is gone retires with it,** wherever that track went.
- **Health's Missing no longer lists empty leftovers** with no title, artist, album or file.
- **An arrival's refusal goes when its record leaves Incoming.**
- **Kodi's renewal** signs a link the server still admits.
- **Cratarr's own background work** is no longer read as everyone's: what it does on an account's behalf is that account's.

## 0.18.9 - 2026-12-03

### Fixed

- **A source's pause holds every AcoustID check:** a single track's fetch and the bulk queue wait too.
- **An arrival's search refused during MusicBrainz's pause** is asked again after it, not at the next restart.
- **The signed links' secret is never replaced** when reading it fails, so links keep working.
- **Play On's warning no longer logs Home Assistant's webhook address.**
- **A comma in a credit takes no space before it:** "Rowan Fell, Oda Brenn".

## 0.18.8 - 2026-12-03

### Fixed

- **Kodi keeps playing:** a signed link carries its signature in its path, as Kodi drops a link's query, and Kodi's
  playlist is signed anew when Cratarr reconnects ([0043](decisions/0043-sign-in-everywhere.md), amended).
- **Only a folder inside the one fetched is a disc folder,** so a Soulseek batch folder named like a disc is no disc.
- **An album built again after a restart** keeps its artists' ids, and a cover's Undo after a restart works.

## 0.18.7 - 2026-12-03

### Changed

- **Credits by id,** never by the credit's line of text.
- **One rule for lossless,** and one wording on every line that shows quality.

### Fixed

- **A classical movement is named by its work** everywhere it plays, is queued, scrobbled or listed by an app
  ([0110](decisions/0110-linked-by-id-is-named-by-it.md)).
- **A classical record is found by its performer,** in search and in an artist shelf's filter.
- **Last.fm without Pro** stops gracefully, and ListenBrainz takes its place for Discover, listeners and loved tracks.

## 0.18.6 - 2026-12-02

### Changed

- **The record types' menu** groups its types by layer, its Records row says All, and while several types are ticked a
  tap takes one in or out with the menu staying open.
- **The Filter sheet** shows the last conditions at once while they are counted again.
- **A sidebar section** opens only on a tap of its name, and folds after a pick or a tap elsewhere.

### Fixed

- **Files read again:** an MP3 with padding after its tag is read as 0.17 read it, and the files that failed are read
  again at the next start, only they.

## 0.18.5 - 2026-12-02

### Changed

- **One spelling per style:** "Drum n Bass" is "Drum & Bass", and lowercase words are capitalized, on every page.
- **A crate shown as records** is grouped on the server, paged by record and counted whole.

### Fixed

- **A record not in the library can't be edited:** no Split, Change or Reset of its artists.

## 0.18.4 - 2026-12-02

### Changed

- **The crates' facts build** waits at most 15 minutes for room, then goes once it fits.

### Fixed

- **A record's page opens it:** viewing it starts its due reads, a library album's Discogs link among them.
- **A file's genres are split** by its library's encoding wherever they are read: an album's, a track's sheet, the tempo
  analysis. A record's About shows its Genres and Styles as its header does.
- **A page's request marks never wait on Lidarr.**
- **A cover's image is new with each address,** so a changed cover shows at once.

## 0.18.3 - 2026-12-02

### Fixed

- **An artist's records not had and Discover's missing list** show the server's names, and a row that no record holds
  still opens.

## 0.18.2 - 2026-12-02

### Changed

- **Discover's Bandcamp look takes MusicBrainz's link alone,** never a search by name. What Discover's search kept before
  is no longer read.

## 0.18.1 - 2026-12-02

### Fixed

- **No stall when many pages ask for missing albums at once:** the list is made one at a time, and once after a start.
  A page asking meanwhile gets the list kept before.

## 0.18.0 - 2026-11-27

### New

- **A record's artists by hand:** Split into artists and Change artist on each main artist, and Reset artists on a credit
  set by hand. The record's sheet shows the server's own offers.
- **What waits shows, not only what runs:** Activity lists the reads waiting their turn, and a record's sheet and its
  References show its own pending reads.

### Changed

- **At the first start** 0.18's step moves 0.17's data into its new places, once: the playlists' sync rows by id, the
  stored filters, artists kept by id, the artists' lists into their own store, and the visuals' analysis detail into a file
  of its own (`signals.sqlite`). Keep a copy of the data folder from before the upgrade: going back to 0.17 means restoring
  it.
- **Each record, artist and label is one thing with one id,** and its menu offers only what you may do with it. No
  menu offers an action that is then refused.
- **An artist's picture** is one picture on every surface, kept on the artist's id, never replaced by a stale one.
- **An artist's relations** are read once, kept by source on ids, and shown to every account.
- **A label's sheet** offers what you may do: add its records to a playlist, favorite it, a radio within the label, or
  put it out everywhere, with Undo. A label put out leaves out its records on a device as on the server.
- **An artist kept by its name** is kept by the id Cratarr found for it, its files staying where they are.
- **The hand, then the files, then the services as equals:** no outside source's answer wins by its order
  ([0105](decisions/0105-no-source-ranks-above-another.md)). Where sources disagree, each version names its sources.
- **An artist or label list says when its read ends,** found nothing or failed, so nothing waits on a poll.
- **Radio and Autoplay say when they find nothing,** and why: "Radio found nothing like this track", or in red, "Radio
  can't choose offline on this device". Once, and in the log.
- **Radio asks again** for a track whose answer came late, and for every track of a new queue.
- **Levelling is one rule** for the page and the app: a track's level is set at its start and held to its end, with one
  number shown. A level that could not be read is asked again at the next start.
- **No approval step:** a Want goes ahead, and Discover's request row says "On its way".
- **Settings › Connections** shows each service's state in one word, the same word Health uses.
- **A record's issues** are decided in one place, so Health, the record and its rows say the same.
- **Each library keeps the path the page opened it with,** and the page's own errors reach the server's log.
- **The server stays responsive at its memory limit:** reads go through readers and never wait on a write, one
  whole-library build runs at a time, and big answers are compressed.
- **A crate's rows say "preparing"** while they are worked out, instead of making the page wait. The same crate is worked
  out once, however many ask for it at the same time.

## 0.17.0 - 2026-11-20

### New

- **A record you do not have is a page:** its cover, facts and labels, its tracklist (not playable), who has it, and
  Want. Its Bandcamp preview plays from there where it has one. A record that was in Music says until when.
- **One missing list per artist,** from MusicBrainz, Discogs and Bandcamp, read in the background. What is kept shows
  at once.
- **Records you do not have are forgotten** after six months in which no list showed them and nobody opened them,
  unless something points at them: a request, a choice by hand, a Soulseek item. A link to a forgotten one says it is no
  longer known. The library's artists' lists are read again once a month, so their albums stay.
- **One artist page by id, for anyone,** with albums here or none: About, related artists, the photo, the missing list
  and the heart. Opened by a name, it moves to the artist's id.
- **Two artists of one name** each have their own page and heart. "Rone (2)" shows where a list holds both.
- **A label has a page:** its records by year, had or not, with their catalogue numbers and requests, from MusicBrainz
  and Discogs. More is read as you scroll. A record's labels in its About open it.
- **Save to:** an administrator saves a record into someone's own music as a copy, and the original stays where it
  is. One Undo takes the copy away. On btrfs the copy shares its blocks with the original. The history says "Saved to".
- **A Want of a record the house has copies it into your music,** with no download: from a main library first, else
  your own music, else someone else's. Only a whole copy. The request says "Copied into your music".
- **Replace in Music from someone's own music:** an administrator replaces Music's copy with a better one from someone's
  own music. The menu says whose: "Replace in Music from Your music", or "from Bob's music". That copy stays.
- **Each user has a room,** 100 GB unless an administrator sets another (Settings › Users). Requests show your own room:
  "40 of 100 GB". Only music that has arrived counts, and a copy that shares its bytes with Music or someone's own music
  is free. Administrators have none.
- **Over room, a Want waits,** saying so, and goes by itself once there is room. Nothing is removed. A delete gives room
  back at once.
- **The disk's floor,** 200 GB unless set (Settings › Libraries › Disk space). Below it, users' new Wants wait and
  Soulseek starts no transfer of theirs; administrators' go on. Health says "Short of space", and so does the health
  answer Home Assistant reads.
- **You can take back your own Wants,** waiting ones too, and undo your own Add to and Delete in Incoming.
- **Own music per account,** on or off in Settings › Libraries. Off, the account has no own music, and only an
  administrator adds its requested albums.
- **Automatic when certain.** A record whose best folder is certain by the usual checks starts by itself: only that
  folder, lossless first, from a search within the hour. The others wait for an administrator's tick, as before. Lidarr
  still goes first. Below the disk's floor nothing starts by itself, an administrator's record included, and a user's
  record waits while they are over their room. Each says so, and starts once there is space or room.
- **Set-aside folders are kept 14 days.** A queue that can't be read is set aside, and Health says so until the file is
  dealt with.
- **Bandcamp has a switch** (Settings › Connections). After its browser check Cratarr stops asking it for a day, and
  Health says until when. Its `/music` pages are no longer read.
- **"Pause background reading"** (Settings › Connections) stops what reads in the background. What a page asks for
  still goes.
- A user is told when the conversions their page queued end, with their own Undo.

### Changed

- **At the first start** 0.17's step moves what 0.16 knew of each record's references into the catalogue, once (below).
  Keep a copy of the data folder from before the upgrade: going back to 0.16.3 means restoring it.
- **Every album not in the library opens its record:** an artist's missing albums, a label's records, search's
  "beyond", Spotify's. Never by its name alone.
- **Search's "beyond"** lists each album and artist once, by its reference. Two albums of one name stay two.
- **Related artists and Beyond's artists open their artist page,** not Bandcamp or MusicBrainz. So does Discover's
  "Go to artist".
- **Move to** takes a record only into a main library.
- **Incoming's upgrades come from copies:** the badge says "Upgrade", or "In Music", with why. A copy with the same
  tracks as an untagged album in Music is an upgrade of it. A different tracklist is another edition, as the intake card
  says.
- **A move, a copy and a Replace do what their sheet showed.** A tap whose copy changed since is refused.
- **The Undo of a copy** is refused whole when a copied file was changed since, and names it.
- **"Request albums" is enough:** a Want goes ahead with no administrator's yes. "Approve requests automatically" is
  gone. 0.16's pending requests go ahead at the upgrade.
- **Each request names its record,** so Want works on any record a source knows. An account has one open request of a
  record.
- **Lidarr goes first, Soulseek five minutes later,** or at once where Lidarr cannot take the album or its download fails.
  An album not out yet waits for its release day. The first arrival stops the other fetcher. A fetcher out of reach for
  over an hour shows on Health.
- **Where a request stands is said one way everywhere:** Waiting, Waits for room, Arrived, Partly there (3 of 10), In
  the library, Delivered, Rejected and the rest. A copy missing tracks reads "Partly there", and the fetchers keep
  looking.
- **A request is delivered** once its album is in a library. It stays in the history.
- **Deleting an arrival** rejects its request. Deleting a copy leaves Lidarr fetching for the others who asked.
- **Several downloads at once, never two from one user.** slskd is asked one thing at a time, so its "only one
  concurrent operation" is tried again shortly, never kept on the item and never held against a user. Downloaded
  folders are checked one at a time, in the order they ended, and free space counts every download under way.
- **Out of the list** also stops a transfer under way and removes its partial files; the request stays.
- **Clipping, a pop at the very end and clicks are notes, not rejections,** for Soulseek's records: they show on the
  arrival's card. Real faults still set a folder aside.
- **Judged by the record's tracklist** from MusicBrainz, Discogs or Bandcamp: no MusicBrainz id is needed. A record with
  no tracklist anywhere is Stuck, and says why. While a source can't be reached, the record waits.
- **Disc folders (CD1, CD2) are one album.** A file named as another version (Live, Remix, Instrumental) is not the
  track. A fuller folder is offered for an administrator's tick when no exact one is found.
- **Placed whole,** through a hidden folder, with the cover beside it. A placement that fails keeps the checked files and
  tries again.
- **Cratarr's own trouble blames no user:** a full disk or a missing folder holds the record, and Health says when
  Soulseek can't store files or place albums.
- **One guard for every call out:** https only, each purpose its own hosts, nothing at a home address, and answers
  capped in size.
- **MusicBrainz is asked one question at a time, server-wide,** and Cratarr backs off when it is busy. Last.fm,
  AcoustID and Discogs are paced too.
- Covers known to be missing are not asked for again.
- Only administrators and Home Assistant's key can make a player announce, and only from an http(s) address.
- `cratarr-server --version` prints the version and stops. An unknown argument starts nothing.
- A Want's cover is taken only from Cratarr's own covers and known image hosts.
- **The analysis pass no longer reads the visuals' signals** to find its next files. Each look read about 1.5 GB of
  the catalogue, and now reads about 25 MB. This was the thrashing seen on 0.16.2.
- **0.17's step runs in parts,** each saying in the log as it begins. It moves 0.16's references and discographies into
  the catalogue, gives each request its record, moves the waveforms in three bands to a table of their own, and credits
  the records you have to their artists and labels.
- **Its report** is in `/api/admin/migration`, part "references". A part that fails stops the start and names itself.
- **A second open request of one record** from one account is closed as "Asked twice", and listed.
- **Approved requests no fetcher spoke of** are handed to Lidarr once, when it can be reached.
- **0.16.3's Soulseek queue is read whole.** Items held by slskd's "only one concurrent operation" go ahead; found items
  are searched again and start by themselves where certain; users set aside for notes alone are asked again, once.
- **Away from Cratarr,** a page the device can't answer says so in one line ("Discover needs Cratarr."). Playlists are
  listed and opened from the device, and play what is downloaded.
- **Every loader says what it waits for,** a busy Cratarr included ("Waiting for Cratarr").
- **A crate with a Sounds like opens on Most alike:** closest to that sound first, the taste only among those as alike.
  "Closest first" goes.
- **Making a crate:** typed words wait for Pick (or Enter), and its profile shows only when opened. The closeness
  curve's handle stops where it is let go.
- **One record, its copies and its editions:** two copies of one album are one record. Editions with another tracklist
  stay records of their own, shown as one card that counts them on artist, search and label pages. An EP and an album of
  one name join only when their types agree. A record's type set by hand wins.
- **No source ranks above another:** a busy source is passed over and asked again later, never taken as an answer.
- **Bandcamp is reached only through MusicBrainz's link** to an artist's or a record's page, never by searching a name.
- **Who an artist is:** the one whose id their files carry. Namesakes on Discogs and MusicBrainz stay apart, and nothing
  is merged or moved by a name.
- **A label is shown once,** its catalogue numbers together ("Schema · SCEP 317, SCNP 317").
- **One cover rule:** a record's cover has one address, which tries each of its pictures in turn.
- **A record you do not have** counts the tracks it lists, shows no media provider, and offers Want in its menu too.
- **About's sources:** one chip per source, opening the album's page there, the edition on the same chip. "Tracklist"
  marks a source whose list is shown.
- **The files line** says what it would write ("Not in its files yet: release type album · Write"), and its sheet
  writes it with one Undo. A record's Health line opens its sheet in place.
- **Menus name the record's type:** View EP, Delete compilation, and, on tracks in lists, the queue and Health, Go to EP.
  Save to and Move to as above; Other versions has an icon of its own.
- **Artist chips:** one per credited artist, each with their photo and opening their own page.
- **Search answers quickly:** the lists of missing albums and crates' tracks are no longer made again inside a search.
- **A page that asks the same thing over and over** is held back before the server, and says so in the console.
- **A label page's header** counts the records you have.
- **Health's intake card:** its first row says what this copy is and where it came from; each track plays once, from its
  middle; a length that differs from MusicBrainz's says so ("MusicBrainz says 10:38"); while it reads, its own loader
  says "Checking its files".
- **The intake card's Reference** says what it compared ("Compared with MusicBrainz's editions: …") and which
  track's length differs.

### Fixed

- **A heart set away from Cratarr stays shown.**
- **Offline search:** a track found through its record's exact title comes above a near spelling.
- **A device's first Sounds like and Radio pick** answer at once.
- **Play On finds a playlist by its name again,** whatever its capitals.
- **The desktop app** no longer opens blank for minutes when Cratarr's address is silent: after 3 s it uses its own
  copy of the page.
- **An artist's Discogs list keeps their own records:** their albums and EPs, not every compilation they appear on.
- **Only a present copy is had:** a copy that went or sits in the trash no longer counts.
- **Back keeps your place** in every panel, as pages do.
- **Loaders:** the mark stays put while its words come and go, sits in the middle of its room, and in a one-row section
  has its words beside it. Where more of a crate is coming: "Reading more tracks: 120 of 340".
- **A cover that failed** is asked again later. Only a real "no cover" is kept.
- **A record's artist chips** open each artist by their id, so two artists of one name never mix.
- **A crate with a Sounds like** asks for itself once, where it asked again and again.
- **Namesakes on MusicBrainz too:** an artist is never matched by name where MusicBrainz has another of the same name.
- **A busy MusicBrainz no longer stops Discogs:** an artist's Discogs entry is still looked for, by name where
  Discogs itself names no namesake, and MusicBrainz's link is asked again later.
- **A cover the server could not read** answers as an error, not as "no cover", so the page asks again.

## 0.16.2 - 2026-11-08

### Fixed

- Away from Cratarr, the player names the track that plays: a cover that never came kept the track before named.

## 0.16.1 - 2026-11-08

### Fixed

- With Cratarr out of reach and another player chosen, music plays on this device. Once it has played here, this device stays the chosen player.
- Covers that failed to load while away load again when Cratarr is back, without a reload.
- A waveform no longer stays flat after the network drops: each analysis request gives up after a minute.
- While the library on this device opens for the first answer away from Cratarr, the page shows its loader and says so.
- Away from Cratarr, the app keeps taking the page's commands: taps in the queue, Play and Next work offline, and an offline start opens in seconds instead of waiting for ever.
- A network that goes silent counts as away within seconds, so the page opens on what the device has.
- Play from a record's menu in Downloads and in search results works again.
- Available offline lists albums synced to the device.
- Space plays and pauses everywhere.
- A device that comes back to a group it led pauses and keeps its queue, and "This device" brings the other screens along.
- Every Move, Add and Replace on a record of several copies names the copy it acts on, and the player's Quality and File describe the copy that plays.
- Search shows its answer in one step, the crate card with the results; artists with tracks only show no album count.
- An album action's page in Changes to files shows the files it moved, and its Undo.
- Health's missing tracks say when nothing was kept of them.

## 0.16.0 - 2026-11-08

### New

- **The best copy plays,** and a record's menu can **Play from** another copy, for that queue only. A far seek, Next
  and Repeat one keep it; pressing Play again is the best copy.
- **Health** lists what has no file, and a person can say what a track is now.
- **Each user's own music:** a library per account, named for who is looking, theirs to add to and delete from. The
  Users panel handles someone who leaves.
- **Kept on the device, whole once and then what changed:** the library's index, the sounds behind Sounds like, the
  account's own counts and fits, and every record's small cover. In the app the app keeps it, with no page open. This
  device shows when it last stood where Cratarr does, and asks before a whole fetch on mobile data.
- **With Cratarr out of reach:** browsing shows what is here, what is not, and the covers; search finds the library;
  crates, Sounds like, Radio and Autoplay are worked out on the device, among what plays here.
- **Cratarr gone mid-play:** the player stops at the place reached, keeps the queue, and carries on when Cratarr
  answers. The queue is kept on the device for each account and mode, and Play On takes it up.
- **The moment's weather** from Open-Meteo while Cratarr is away, if switched on in This device (off by default).
- **Several accounts on one device stay apart:** hearts, crates, plays, the library's own counts and downloads are each
  account's, through a sign-out and another's sign-in, and come back as they were at the next.

### Changed

- **At the first start** every user-data table moves to the new ids, in one step (below). **Every device starts fresh
  once:** it fetches its library again, and each account's downloads come again under the new ids at that account's
  own sign-in, on the network its downloads may use. The queue stays.
- **A record is one release, whatever holds it.** The same album in Music, in Incoming and in someone's own music is
  one card, with a dot for each copy and what the viewer may do with each. Its tracks are one track each, however many
  files hold them.
- **What acts on a record names the copy it acts on:** Delete, Add to, Move, Replace, a conversion, a cover or a length
  fix, and each says which library. A tag or a cover written to a record goes into every copy.
- **Artists have ids for life.**
- **The catalogue's track ids are the truth.** Plays, hearts, playlists, ratings and every other thing kept about a
  track follow it through a move, a retag or a better copy. A lost catalogue stops Cratarr and says so, rather than
  starting again under new ids.
- **The move to them happens once, at the first start,** with a report for an administrator
  (`/api/admin/migration`): rows before and after, and what matched nothing. Nothing that matched nothing is dropped:
  a missing playlist entry shows what its track was. Old shared links still open.
- **Libraries are equal:** several main libraries, Incoming libraries, and each user's own music, in one list in
  Settings, by kind, in order. Keep, Move and Replace go into any main library; an Incoming record or one in someone's
  own music can be added to a library.
- **Playlists live in the database.**
- **The person's preferences are kept on their account:** pins, libraries switched off, filters, told live to every
  device.
- **Sounds like of many seeds** is about twice as quick, with the same answer. The app frees the memory it answered
  with as soon as Cratarr is back.
- **Lists and grids ask covers at the size they show.**
- **The app asks once, as it starts,** for what playing in the background needs.
- **The outbox:** a play Cratarr can't count yet waits rather than being sent straight back; a 403 or a change cut off
  half way no longer stalls it.
- **Changes to files:** a run is written down before its first file, a stop keeps to what it wrote, an Undo puts the
  originals back, and a library that reads empty is never taken for every file deleted.
- **Administrators only:** reviewing Incoming, an album's tags, sharing playlists in a batch. An app password signs in
  to no page.

### Fixed

- **A download whose file is gone** shows as not here, and can be fetched again. A kept list that cannot be read says
  so, and starts again with the music staying, each download given back to whoever held it last.
- **A request by name finds the album Lidarr has,** and keeps its id.
- **A Soulseek search gets its full 15 seconds.**
- **A crate's favourites toggle never set takes favourites in, everywhere:** on the Crates page, when opened and when
  played. Unlisted and Second chance included, which played without them before.
- **Headset and car Next and Previous** go where the page's controls point.
- **The media session hears every event of the player again** (lock screen and car controls).
- **The waveform's bars stand still during a held zoom.**

## 0.15.0 - 2026-11-04

### New

- **Modes per server** ([0098](decisions/0098-modes-per-server.md)): a Jellyfin or Subsonic server in the app, a mode
  beside Cratarr's and Local, added in This device › Servers. Its Home, records, playlists (edited on that server),
  search and hearts, its own Radio; downloads kept per server. Home is per server, Appearance shared.
- **From each device or through the server** ([0091](decisions/0091-scrobbling-from-the-device.md)), each account's
  choice in Tracking: the player that sounds a track tells ListenBrainz and Last.fm itself, with this device's own
  sign-ins; through the server, as before, other servers' plays handed over to it.
- **Words' controls** ([0097](decisions/0097-words.md)): in Catalogue, "Written to files" (which kinds go into the
  files) and Sources and spellings (each kind's sources, one word spelled as one). A record's Edit sets its styles,
  moods and tags by hand, a track's Edit its own; a word's menu says where it came from, renames it everywhere, merges
  it into another, or takes it off a record.
- **Soulseek in Cratarr** ([0099](decisions/0099-soulseek-in-cratarr.md)): whole records judged by their release,
  fetched on a tick, each file checked. Lidarr and Soulseek are siblings: Fetchers in Connections, and "Fetched by" on a
  library. Soulseek takes only approved Requests, and in 0.15 only records MusicBrainz knows (Discogs- and Bandcamp-only
  records come with 0100 in 0.16). It waits until a library is fetched by it.
- **Missing tracks, again and again:** each says how often and when it is looked for next (a ladder of retries, never
  given up, Search now overriding); kept across a restart; the next candidate when a user fails.
- **Rhythm:** "four on the floor" and a time signature ("4/4") as terms in the crate sentence and as conditions. The time
  signature is filled at the first start; four on the floor once the library is measured again.
- **Sound on the playlist map:** a fourth closeness switch beside shared tracks, genre and artists, from each pair's
  energy, danceability, tempo and moods.
- **Health:** a broken seek table's fix offered; a file's row opens to its problem and its fix.

### Changed

- **Type and year are written to the files by default.** Health lists the records whose files say otherwise, for review;
  nothing is written by itself.
- **The tape measured truthfully,** in the app and the page: no guessing where the sound is; a brake from playing
  backwards slows down, never first speeding up.
- **A player back after more than five minutes** gets its queue back paused, where it was, not playing; within five
  minutes it plays on.
- **The review a sheet** over where it was opened from, not a panel of its own.
- **What the page shows is read again** when the server says it changed: Health, the Library, the panel's rows.

### Fixed

- **The app's heard place** only while it sounds (a turn from backwards play no longer reports it gone).
- **Go to album from the player** keeps the album open; the player closes within a second of a Go to from it.
- **A panel's left glass** takes taps again beside the page.
- **Similar albums** asked once a record.

## 0.14.0 - 2026-11-03

### New

- **References for every record:** MusicBrainz, Discogs, Bandcamp and AcoustID, each saying whether it agrees, differs,
  was found or is missing, with its track lengths. Use this, Paste a link, Checked by hand and Confirm on the record's
  References; Health counts the records without one.
- **An intake card for a record waiting in Incoming:** where it came from (Bandcamp, Soulseek, Lidarr or a folder),
  its checks (a reference, AcoustID, its sound, one record, the folder's name, one Soulseek user, already in the
  library), and each track's snippet and wave. Health's "Records waiting for you" lists them and opens each card.
- **A FLAC's broken seek table** is a file problem, and its fix rewrites the table as padding.
- **Second chance:** a built-in crate of tracks you skipped that fit your taste.
- **Energy and danceability** on the library's 0–100% in the profile, the filter's window lit on its bars.
- **The crate sentence reads a tempo:** "120-130 bpm", "over 120 bpm", "about 90 bpm".
- **A library's quality limit** ([0096](decisions/0096-libraries-equal.md)) in four steps; Move and Replace say what
  converts. Adding to Music asks where.
- **Retention:** a library can keep deleted records.
- **Words** ([0097](decisions/0097-words.md)): one store of every record's and track's words by kind, each with where it
  came from; a record's words a row per kind.
- **A record's own problems** on its page.
- **Search through every part** of Settings, Health and Insights.
- **Play on** in the mini-player's place while nothing plays.

### Changed

- **Every writer on one path** ([0092](decisions/0092-one-way-to-change-files.md),
  [the map](explanation/writers-onto-0092.md)): Health's fixes, the intake, Renumber, the tempo, the covers, the length fixes and
  a single track added are each a plan to review, then a run in Changes to files with one Undo. Each field says how
  sure it is; a genre with several answers offers them.
- **One taste per account** ([0094](decisions/0094-taste-in-sequences-and-lists.md)): Best match on every list (records,
  artists, playlists) and every crate's first order; Your taste as Autoplay's and the radio's mode; skips keeping tracks
  away gently, not for good.
- **One radio sheet** wherever radio starts.
- **Favourites are one truth:** an own crate's heart and disc are its conditions, the same as typing them; a new crate
  starts at All tracks. "Album" in conditions is "Record".
- **One track plays now** and keeps the queue on every player; a list of one is that one track; a Play that replaces
  the queue offers Undo.
- **A crate showing nothing says why,** the search one of the causes; its conditions are counted over the libraries
  switched on.
- **Only what's switched on:** every count, list and play uses the libraries switched on; Home's crates are the one
  exception.
- **A count said once,** a files finding listing its own items and offering Review the fixes; findings name records, not
  albums.
- **One way to say nothing** ([0095](decisions/0095-one-way-to-say-nothing.md)): every list the search empties says so
  with one cause; a long-press says what hides part of a list; the folded search with words kept shows ! on the magnifier.
- **The glass:** the panel's actions on its glass's extension, the open search taking the row, edit mode's buttons on
  the top right glass, the beside panel locking by a long-press on its grip and keeping its own history.
- **Choice controls** one row everywhere: one of many, several, a switch or a value.
- **Settings' Resets** from each section, opening its sheet.

### Fixed

- The false "no sound" on some MP3s.
- Resume shows only where there is something to resume.

## 0.13.0 - 2026-11-02

### New

- **One crate, two views** ([0088](decisions/0088-one-crate-two-views.md)). Every crate has a Sentence and a
  Conditions view of the same conditions; a change in one shows in the other. Sounds like blends its artists ("and")
  or takes any one of them ("or"); a genre, style, mood or tag takes any or all of its values.
- **The sentence reads more.** "but not", "without", "except", "excluding" and "no" leave a term out ("jazz and blues
  but not techno"); "before", "after", "since" and "until" a year or a decade make an open span, and "seventies",
  "70s-80s" and "1970s-80s" are decades. Two terms of one kind joined by "or" or "and" make a crate ("jazz or
  blues"), as does one kind with something left out.
- **A record in a crate opens in a sheet** of its crate tracks: Play and Shuffle, each track with its snippet. In a
  crate's or playlist's flow of covers, a tap on the right half brings the next record forward, on the left the one
  before, and on the front cover opens its tracks.
- **Scrolled to what a link leads to.** A track's Go to album, a track found by global search, Home's track cards and
  the player's album open the album at that track, marked. Beside the panel, the page's records, crates and
  playlists bring what it opened into sight. Nothing a page scrolls to ends up under the bar, the mini-player, a
  sticky action bar or the glass.
- **Back undoes a filter.** A pick beside back, or what was changed while the Filter sheet was open, is one step: Back
  shows the list as it was (Library, Playlists, Downloads).
- **Breadcrumbs:** a tap on a level opens its siblings; a long-press switches between the short trail and the whole
  one. Settings, Health and Insights lead with their group.
- **Edit** ([0089](decisions/0089-facts-set-by-hand.md); administrators'): a record's type, year, secondary types,
  genres and Classical set by hand, for one record or a selection, each with a Reset.
- **Playlists** order by Length and Last played (their columns too), with a Missing column. The records' Format column
  is named Quality, as its order.
- **Disc numbers:** albums whose track numbers start again without disc tags, or whose release has more discs than the
  files say, with Renumber.
- **Missing tracks, many at once:** tick albums, Cratarr searches Soulseek for their missing tracks in turn, and one
  review list shows what it found; nothing goes in without your tick, and each track has its Undo.
- **Write types and years into files** (Settings → Libraries; off at the start): Health then lists the records whose
  files differ from Cratarr's types, year and Classical. **Review** shows each record's fields as the files have them
  and as Cratarr has them, and where from; tick what to write, **Write**.
- **The record says it** under its title: its files differ (Review), are waiting, are being written, were written
  (Undo), or a file changed since (Review).
- **Changes to files** (Health → Files) lists every run: the one writing and those waiting, then by day with Undo, and
  what was set aside and why. Undo puts back only what still holds what was written.
- **Cratarr as an MCP server** ([0090](decisions/0090-mcp-server.md)): an assistant reads your library through
  `/mcp`, with a read-only key from Settings → Connections → MCP (search, records with their type and why, classical
  composers and works, Health's findings, your crates).
- **A track's menu** has Exclude this track everywhere as a switch beside the artist's.
- **Libraries of Cratarr's own have a name,** their folder's until another is given. Checks, Keep and Replace, and
  Health look across every library; Incoming's tracks go in playlists and exports.

### Changed

- **Shown and built in the panel.** Crates' + opens the builder empty; a crate of your own heads its tracks with its
  sentence, and a change there opens its edit mode. Crates searches its crates as every page does.
- **One crate card atop every search.** Where the words read as a crate, global search and every page's own search
  lead with it: its covers, its sentence (each term a tap), its count, Grab this crate and Play. Nothing shows while
  it loads, and nothing where the words make no crate.
- **Play spreads records:** never two tracks of one record back to back, with the same spread on the server and the
  page. The built-in crates say in a few words what they are ("sounds like your week").
- **A crate's head:** Edit left of the heart for a crate of your own; a tap on its count switches records and tracks;
  the crates that can't be edited (Home's, Sounds like) have the Filter.
- **A page's search shows its list as the table**, on a phone too; emptied, the list comes back where it was. Where
  the words read as a crate, the page's list matches by its terms.
- **An empty search says so from the magnifier:** "No records for [words ✕]", the ✕ clearing them, on Records,
  Composers, Playlists, Crates, Discover, Health and Settings.
- **Global search follows you one page only:** the next page opens on its own search with the same words.
- **One loading rule:** a list waiting for its answer keeps what it showed, the loader taking its place at 300 ms; a
  page swap shows its sign at 300 ms too.
- **The glass moves as one.** The floating controls and the bar of pages change shape in one smooth step: the
  search opening, More, a page's buttons coming and going, the title making way. Nothing in them is laid out again
  while they move, so they keep moving while a page is busy drawing.
- **Typing on a phone:** the bar and the glass at the top stay where they are; along the bottom only the glass being
  typed in stands over the keyboard, the rest making way. With the search open, the Library's picker makes way for the
  field rather than cutting it short.
- **Back and the pill are one glass each,** their buttons on it; what goes beside them stretches the glass. Menus
  from the glass have its look and stay inside the window.
- **Asked in a sheet:** what needs a yes (Reset, Remove, Replace) asks in a sheet from the bottom.
- **An error says so,** with Try again, never shown as an empty list or a wait without end.
- **Three layers** ([0081](decisions/0081-release-types.md), amended): one release type (Album, EP, Single,
  Broadcast, Other), any number of extra types (Compilation, Live, Soundtrack…), and Classical. A record counts under
  every type it has. Incomplete is no type now: a record missing tracks is its whole release's type, and its panel says
  "7 of 12 tracks", a tap opening Health.
- **The picker beside back** lists every type the Library has, most records first, each with its count. One type
  reads as its name ("Albums", "Live"); more read "Selected types".
- **The Filter sheet's Type row** says what it asks: "or" within a layer, "and" across ("Album or EP and Live").
- **Records from other servers** are typed by the same rule. The library is built again once on the first start.
- **Classical says why** a record is or is not; a compilation or soundtrack goes by most of its tracks, not one; works
  show on classical records only; names in Latin letters.
- **Laid out as Settings:** problems grouped by kind as rows; a problem opens in one panel, its items opening in
  place; Work through takes them one at a time.
- **One way to change files** ([0092](decisions/0092-one-way-to-change-files.md)). Every change Cratarr makes to the
  library's files is reviewed first, written one album at a time, recorded with one Undo, and shown the same way.
- **Saved as they change:** each sheet's OK, switch or choice saves, no Unsaved changes bar. A connection's address,
  user and secrets are one sheet with one Save; refused, the settings stand as they were and why is said.
- **One Reset sheet:** a part's Reset (on a phone in the pill) puts back all of it, a section's Reset its own, each
  listing what changes.

### Fixed

- **The loading sign sits still** while the page under it is scrolled.
- **A file's other tags stay as they were:** writing a tag changes only the tags it writes.
- **The wind window** keeps the crosshair in its middle every frame, and at a wall it is never wider than centring
  allows.
- **The tape deck** keeps its narrow-panel size at any width, and its row keeps its height.

## 0.12.0 - 2026-10-31

### New

- **Grab a crate.** At the top of Crates a line waits for words; until you type, Crates is its usual page. Type
  freely, "hip hop 90s Miles Davis": years and decades are taken out first, then the longest names that match
  something, each a term. A comma still splits.
- **It reads as a sentence.** "Hip Hop *from the* 1990s *that sounds like* Miles Davis": the terms underlined, the
  words between them saying how each counts, and typing goes on after "and…". A tap on a term shows its other
  readings, a field for another word, Sounds like or By, and Remove. Several terms of one kind join with "or";
  different kinds all apply at once.
- **From anywhere.** In global search, words that read as two or more kinds show the crate they make first: four of
  its covers, its sentence, its count, **Grab this crate** and Play. **Sounds like this** in a track's, an album's
  or an artist's menu, and **Grab a crate** in a genre's or a label's, open Crates with the crate started.
- **A track's menu shows its snippet**: its waveform under the menu's head with 20 seconds lit, the first lively
  stretch (usually the first chorus). **Play snippet from 1:52** plays it there, with a playhead running; again, it
  stops, and closing the menu stops it too. The menu plays nothing by itself, and the track itself plays from Play.
- **Your music ducks** to a fifth of its volume meanwhile and comes back after, when it plays on this device; a
  snippet never touches the queue or a Play On player. In the Android app the app plays it.
- **In the crate search** each track has a round button: it opens the row on the same waveform and plays its
  snippet; again, it stops and folds. One at a time.
- **Settings → This device → Snippets in menus** turns the menus' snippets off.
- A snippet reads only what the server has already worked out (a track's waveform and beats): without them it starts
  a third of the way in, and nothing is analysed for a menu.
- **Results have menus**: a long-press, right-click or ⋮ on a track, album, artist, genre, label, crate or playlist
  in global search opens its own menu.
- **A composer's works come first,** most recorded first, then their records. A work opens its recordings, each
  playable as its movements in order.
- **On an album, a work's movements sit under its heading**, named by movement only ("I. Allegro con brio"), with
  Play and a menu for the work. Movements, recordings and headings have their menus (Play next, Add to queue, the
  snippet).
- **Search finds works**, by title, catalogue number or composer ("goldberg bach", "BWV 988", "op 67"): a Works
  group with each work's composers and how many recordings you have; a tap opens it.
- **Downloads works offline**: what's on the device keeps its details and small covers, so it shows, searches and
  orders with no network. Downloads from before 0.12 fill in by themselves while Cratarr answers.
- **Nothing done offline is lost.** Favourites, ratings, playlist changes, exclusions and plays are kept on the device
  first and sent when Cratarr answers again, each once ("N to send" on the connection line meanwhile). The last
  change wins.
- **Changes from your other devices arrive** within a minute while the page is open.
- **Your own playlists can be edited offline**: what you take out or move is sent as it was done.
- **Genre aliases:** a hand-kept list for now (DnB, R&B, EDM and the like): search's genres and a crate's words
  know them, so "dnb" finds Drum and Bass. A page's own filter (the pill on a genre list) doesn't use them yet.

### Changed

- **How alike,** for an artist to sound like: the closeness curve under the sentence, counted among the tracks the
  other words let through, so its numbers are the crate's.
- **One matcher for the server and the page,** so both find the same: separators don't count ("hiphop" is Hip Hop),
  a typo still finds the name, and the best match leads (exact, then the start of a name, then close). The page's
  copy loads in the background after it opens and is kept for offline.
- **The same number of bars across it, always**, while you hold Previous or Next, through the zoom and across tracks.
  At a steady zoom the bars only slide; through the zoom they widen or narrow from the middle. No flashes, no
  sideways jumps, and each track keeps its own colour during and after a hold.
- **One table header everywhere**: a tap on a column's name orders the list by it, a second turns it round, and an
  arrow shows which. A crate seen as records is a table too.
- **Menus offer only what works away**, with one line, "The rest needs Cratarr."; the crate search and New playlist
  say so in one line too.
- **One sign-in for the app's two addresses**: signed in at home or over the internet, the app is signed in on both.
- **A browser's and the desktop app's queues are kept by Cratarr**, so the Queues you see are the same on the device
  and from another device driving it.
- **The media server's player is gone from Cratarr's own list of players.** It returns as its server's own mode
  (0.13).

## 0.11.1 - 2026-10-30

### Fixed

- The player's menu no longer blinks its Want, Not interested and Other versions.
- Driving another player, the device shows where it really is through a wind; a late wind to a point still lands
  there.
- Discover no longer fills the server's memory when asked many times at once.

## 0.11.0 - 2026-10-30

### New

- **A crate from a few words.** Type them in the field at the top of Crates, or search and tap **Make a crate of
  this** at the top of the results. Each word (commas between them) becomes a chip that shows how it was read: a
  year or a decade first, then the best match, a genre, an artist, a label or an album. A tap on a chip shows its
  other readings, and Remove.
- **An artist means "sounds like".** Their chip switches between Sounds like and By. Sounding like an artist leaves
  their own tracks out, unless **Their own tracks** keeps them.
- **How alike.** With an artist to sound like, a curve shows how many tracks are how alike; its handle moves the cut.
  It starts close. Saved, the crate's condition reads "at least N% alike".
- **At once.** The crate shows its count and its first tracks while you type. **Play** and **Shuffle** play it as it
  is (its first 500), **Save** makes it a crate of your own and opens it, **Edit** opens it in the crate builder.
- **Kept until saved.** The last five unsaved quick crates stay on the device, offered while no words are typed.
- Quick crates show only when the server makes them.
- **Labels** have a group of their own in search. A label opens its crate, as a genre does: the files' label tags,
  else the labels Discogs already gave.
- **Other versions, marked.** In an album's tracks, a track with other recordings of its piece carries a quiet mark
  after its title; a tap opens its menu at Other versions.
- **The server lists what it can do** (`GET /api/capabilities`, signed in): what this version's code does and what is
  set up here. The page asks once, keeps the answer for offline, and leaves out what the server can't do
  ([0085](decisions/0085-offline-first.md), step 1).
- **The Android app carries its own page.** It opens with the server out of reach, and the newer of the two pages is
  the one used (each page's `build.json`, `/api/health`'s `web`).
- **The rules in Rust in the Android app**, a spike behind a switch that is off: the tape's brake from the shared
  rules crate, compared with the app's own. Its answers match; a call costs about 100 µs, so the one tape engine
  ([0075](decisions/0075-one-tape-engine.md)) will cross into Rust once per frame, never per value.
- The closeness curve counts among the tracks the crate's other words let through, so its numbers match the crate's.

### Changed

- **The page is served from a folder,** not from inside the server's binary: `CRATARR_WEB_DIR`, else the image's
  `/web`. A fix to the page alone no longer means building the server again.

## 0.10.1 - 2026-10-30

### Fixed

- Next shows the new cover at once: the next and previous covers are ready ahead.
- Holding Previous or Next: the waveform's window stays centred on where letting go lands, stops at a track's start
  and end, and keeps its width at top speed; the current track keeps one colour.
- A hold back never comes out playing forward, the knob always agrees with what plays, and holding back while playing
  backwards speeds it up backwards.
- The tape deck grows up to three times its size on a large landscape screen.
- The desktop app quits when asked, and an update restarts a running copy.

## 0.10.0 - 2026-10-30

### New

- **Follow another listener.** Anyone who switches on "Let others follow me" (Play On's sheet, at its foot) can be
  followed: your player plays what theirs plays, in time, wherever you are. Plays heard while following count in your
  history, not in your taste.
- **Ask for a track.** Following someone, Play next and Add to queue become a request. It shows in their queue where
  it would go, "Asked by" you, with a thumbs up and a thumbs down; they can mark people whose requests go straight in.
  You hear back either way ([0079](decisions/0079-follow-and-queue-requests.md)).
- **A guest page** at `/guest`, on your home network only and off until you switch it on (Settings → Authentication):
  a guest gives a name, sees what plays, searches the library and asks for a track, which you accept as any request.
- **The screen follows the music.** When another device takes the music over, the one it left, and every screen that
  showed it, show the player it went to. Followers, requests, shared visuals and the sleep timer go along.
- **Shared devices at home.** Another user can play on, follow or control a device you share only from your home
  network. You use your own devices from anywhere. Settings → Authentication → Home networks names any address that
  counts as home besides the local ones.
- **Classical** is a kind of record beside Albums, EPs, Singles and Compilations: it opens on its composers, and shows
  each record's performers. Each record shows in its own kind only, unless the filter says otherwise. An
  administrator can mark a record Classical or not ([0082](decisions/0082-classical-and-other-versions.md)).
- **Other versions** in a track's menu: the library's other recordings of the same piece.
- **Length** as a column and an order of the Library.
- **Excluding an artist:** "Exclude everywhere" (out of every crate, Radio, Autoplay, Discover and Home) or "Not in
  this crate", from the artist's menu; listed in Settings → Listening ([0083](decisions/0083-excluding-an-artist.md)).
  The Artist filter now counts every credit ("Air feat. Beck" is Beck's too).
- **Crates as Records or Tracks**, in a crate's View sheet.
- **Bandcamp previews in the queue**, on any player: Play next and Add to queue.
- From Soulseek or **from a file on the server** (its download folder), in an album's Missing tracks.
- **The visuals** can open by themselves after the screen is left alone while music plays (a long press on the
  visuals button, or Settings → This device), from a snapshot of your choice; a knob that steps (a Lens's kind, a
  Mix's mode) now glides from one to the next.

### Changed

- **Under the hood:** The player, the tape, navigation and each device's settings were rebuilt so that each has one place in the code, and
  the server, the page and the Android app now share their message types and their rules from one source. Little of it
  should show, but it touches playing everywhere: if something plays, winds or stops differently from 0.9.18, please
  say so.
- **New for you** shows at most three albums of an artist, compilations aside.
- **Requested** marks go once an album is in the library (the Requests page keeps them).
- **One Download…** on everything with tracks, crates and queues included. In the app: to this device, or as files.
  Formats: the original files, FLAC at CD quality, Opus, and now MP3 at 320 kb/s or V0. One file comes as itself,
  several as one zip. Bandcamp previews are never downloaded.
- **Every menu** follows one table: the same entries in the same groups and order everywhere.
- Each copy is checked before it is added: whole and undamaged, the right length, the right recording (AcoustID), and
  now **truly lossless** (no lossy cutoff in a "FLAC") and **free of clicks, pops and clipping**. A copy that fails is
  refused with the reason ([0080](decisions/0080-single-track-intake.md)).
- **The sidebar** keeps one section open at a time (Library's kinds or Discover's modes), and the current page in sight.
- **Search** keeps its results when you go back from one, and Show all has a back of its own.
- **Home greets you by your directory's display name.**
- Versions are plain numbers from now on (0.10.0, 0.10.1); a hotfix is a patch version.
- Settings → Appearance's "Capital first letter" for the greeting is gone (the display name replaces it).
- Export… and Download once are one entry now, Download….

### Fixed

- **Waking up:** a computer (the desktop app) or a browser that slept reconnects at once.
