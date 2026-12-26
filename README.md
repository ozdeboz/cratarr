> **Work in progress.** Cratarr changes every week. It is played every day on one home server, but pages, settings and
> data still move between versions: read a release's notes before updating, and keep a backup of its data folder.

# Cratarr

A self-hosted music server for the music you own. It plays your library in its web app, its Android and desktop
apps and any OpenSubsonic app, moves the music between them, and finds more to play in what you already have. Every
playlist is also written out as a plain `.m3u` file in its data folder.

## Try it

There is no published release yet: the image, the apps and their downloads come with the first one. Until then,
build it from this repository (Docker is all it needs):

```sh
git clone https://github.com/ozdeboz/cratarr && cd cratarr
docker build -t cratarr .
mkdir -p ~/cratarr
docker run -d --name cratarr -p 8080:8080 --user "$(id -u):$(id -g)"   -v /path/to/your/music:/music -v ~/cratarr:/data   cratarr
```

Open `http://localhost:8080`, make the first account, and in Settings → Libraries choose your music folder. Cratarr
reads it once (covers, waveforms, tempo, loudness), and plays while it does.

Until that first account exists, anyone who reaches the server can make it, and act as its owner (as Navidrome's first
run). Make it before the server can be reached from outside your home.

The Android app and the desktop app are built from [android/](android) and [desktop/](desktop) (each folder says how);
give them your server's address. Once releases are published, each will carry a ready image (amd64 and arm64,
`ghcr.io/ozdeboz/cratarr`), the Android app and `SHA256SUMS` of them all; the desktop app is built where it is used.

## What it does

**Play it anywhere**
- In the browser (installable over HTTPS), the Android app (offline too, and with the screen locked) and the desktop
  app (a player that starts at login and keeps playing with its window closed); Subsonic and OpenSubsonic apps sign in
  with your Cratarr account ([0030](docs/decisions/0030-cratarr-serves-opensubsonic.md),
  [0078](docs/decisions/0078-a-desktop-app.md)).
- **Play On**: Cratarr holds every queue, so music moves from one player (a browser, a phone, a computer, a Kodi box)
  to another where it was, any player is controlled from any other, and several play one queue in step
  ([0033](docs/decisions/0033-cratarr-holds-the-queues.md), [0037](docs/decisions/0037-sync-play.md)).
- **Listen along**: follow another listener's player and ask for tracks, which they accept or decline in their queue;
  guests at home can ask too, from `/guest` ([0079](docs/decisions/0079-follow-and-queue-requests.md)).
- A tape deck's feel, if you want it: Start and stop that spin up and down, and winding through a track while you hold
  ([0074](docs/decisions/0074-winding.md)).
- Visuals: a full-screen picture that moves with the track, built from modules you can patch, and opening by itself
  when the screen is left alone if you like ([0046](docs/decisions/0046-visuals.md),
  [0057](docs/decisions/0057-one-engine.md)).

**Keep it in order**
- **Playlists are `.m3u` files** in your music folder, so any player reads them. Every change is backed up and can be
  undone ([0002](docs/decisions/0002-playlists-are-m3u-files.md), [0026](docs/decisions/0026-one-undo-journal.md)).
- **The Library** lists your records by kind (albums, EPs, singles, compilations, classical by composer) as rows,
  covers or a table, with one filter for everything: genre, year, tempo, mood, length, what you played
  ([0061](docs/decisions/0061-filters-are-unsaved-crates.md),
  [0082](docs/decisions/0082-classical-and-other-versions.md)).
- **Crates** are playlists that fill themselves from rules, shown as records or as tracks; an artist can be left out
  of one crate or of everything ([0024](docs/decisions/0024-crates.md),
  [0083](docs/decisions/0083-excluding-an-artist.md)).
- **Incoming**: new music waits in a folder of its own until you have heard it. Keep moves an album into your library,
  named as the library names albums; Delete moves it to a trash you can undo from
  ([0013](docs/decisions/0013-keep-and-replace.md), [0034](docs/decisions/0034-one-library-page-and-moves.md)).
- **Health** says what needs you: missing tracks, unreadable files, a server that can't be reached
  ([0063](docs/decisions/0063-one-health-report.md)). A missing track can be fetched on its own, through slskd or from
  a file on the server, and is checked before it is added: the right recording (AcoustID), the right length, truly
  lossless, no clicks ([0080](docs/decisions/0080-single-track-intake.md)).

**Find more in what you have**
- **Home**: music for the moment (the time of day and, with Home Assistant, the weather), new albums, what you used to
  play, artists to explore.
- **Radio** after each track and **Autoplay** when the queue ends, chosen from your own library
  ([0036](docs/decisions/0036-radio.md)).
- **Discover**: new records from the artists you play, records like what you play, what is missing from your artists,
  and new artists, from MusicBrainz and Discogs ([0069](docs/decisions/0069-discover.md)). A record you don't have
  plays the previews its Bandcamp page has, track by track, before you ask for it
  ([0071](docs/decisions/0071-listening-before-want.md)). Your Spotify library, if you bring it, shows what of it you
  already have ([0073](docs/decisions/0073-spotify-library.md)).
- **Requests**: a record you ask for is fetched whole through Lidarr or Soulseek (slskd), whichever fetches for its
  library, and checked as it arrives. Each request says what fetches it; one that arrived short can be accepted as it
  is ([0070](docs/decisions/0070-requests.md), [0099](docs/decisions/0099-soulseek-in-cratarr.md)).
- **Search** finds everywhere at once: the library, what Cratarr knows of elsewhere, and MusicBrainz
  ([0076](docs/decisions/0076-search-three-universes.md)).
- With [AudioMuse-AI](https://github.com/NeptuneHub/AudioMuse-AI)'s analysis (optional, separate software; see
  [how to add it](docs/how-to/add-analysis-from-audiomuse-ai-or-beat-this.md)), mood, energy, danceability and style for
  every track, and similarity that knows how things sound ([0054](docs/decisions/0054-audiomuse-import.md)).
- **Insights**: your collection, your listening, and a map of your playlists
  ([0064](docs/decisions/0064-one-listening-history.md), [0065](docs/decisions/0065-insights-collection-listening-map.md));
  scrobbling to ListenBrainz or Last.fm ([0068](docs/decisions/0068-one-way-in-for-listening.md)).

**Run it**
- Several accounts, each with their own playlists, favourites and history; sign-in on every request, API keys for
  Home Assistant, and optionally an LDAP directory ([0051](docs/decisions/0051-several-users.md),
  [0043](docs/decisions/0043-sign-in-everywhere.md)). A device you share with the others is theirs to use at home only.
- Each account can keep its own music in a library of its own beside the shared one; every library counts alike,
  switched on or off per account ([0084](docs/decisions/0084-each-users-own-music.md),
  [0096](docs/decisions/0096-libraries-equal.md)).
- One container: a single static binary with the web app built in, and a small memory budget.
- Diagnostics: what happened and why, across the server and its players, kept for 14 days
  ([0045](docs/decisions/0045-diagnostics.md)).
- Optionally Jellyfin as a second source, and Lidarr and slskd for getting music
  ([0005](docs/decisions/0005-pluggable-sources.md)).

## Running it for good

One task a page, in the [how-to guides](docs/how-to/README.md):

- [Run Cratarr with Docker Compose](docs/how-to/run-cratarr-with-docker-compose.md): the mounts, the user, memory and the first
  account.
- [Reach Cratarr from outside your home](docs/how-to/reach-cratarr-from-outside-your-home.md), behind a reverse proxy with HTTPS.
- [Back up Cratarr's data](docs/how-to/back-up-cratarrs-data.md).
- [Add analysis from AudioMuse-AI or Beat This!](docs/how-to/add-analysis-from-audiomuse-ai-or-beat-this.md), both optional.

Every port, mount and environment variable is in the [configuration](docs/reference/configuration.md).

### Apps

- **Web**: every page of Cratarr. It plays by itself, and over HTTPS it installs as an app.
- **Android**: [android/](android), a thin app around Cratarr's pages that plays the music itself (built from its folder;
  its APK will come with each release). It also plays the phone's own music (Local mode, [0052](docs/decisions/0052-local-library.md)).
- **Desktop**: [desktop/](desktop), Cratarr's pages in a window of their own, for Linux, built from its folder and
  installed with apt; it carries its own copy of the page. A Windows installer can be built the same way but has not
  been built or tried.
- **Subsonic apps**: point them at Cratarr's address and sign in with your Cratarr account.
- **Kodi**: added in Settings → Players, it becomes one of Cratarr's players over Kodi's own remote control ("Allow
  remote control via HTTP"), with nothing installed on Kodi.

## Make it your own

Cratarr is meant to be changed. Every choice that shapes it is written down with its reasons, so a change can start
from why things are as they are rather than from guessing:

- [docs/decisions](docs/decisions): one decision per file, with dated amendments as it changed. "The owner" in them is
  the person who decides what Cratarr does; quotes are theirs.
- [docs/README.md](docs/README.md): the documentation, by reader: using Cratarr, looking things up, understanding it.
- [docs/explanation/architecture.md](docs/explanation/architecture.md): where things live in the code and how the parts talk.
- [docs/ui-conventions.md](docs/ui-conventions.md): how pages look and behave.
- [docs/plans.md](docs/plans.md): bigger ideas, not decided yet.
- [CONTRIBUTING.md](CONTRIBUTING.md): building it, running it against your own music, and checking a change.

## Design goals

- Lean: one container, one static binary, a small memory budget.
- Your data stays yours: playlists in plain files beside the music, and nothing sent anywhere but your own server.
- Dependable after months untouched: few dependencies, pinned builds, tests around the parts that matter.

## Stack

- Server: Rust ([axum](https://github.com/tokio-rs/axum), SQLite), one static binary in an otherwise empty image.
- Web app: Svelte 5 and Vite, built to static files that the server serves from a folder beside it (`/web` in the image).
- Android app: Kotlin and Media3, grown from Jellyfin's Android app.
- Desktop app: Electron around the web app.

## Credits

Cratarr borrows freely from projects that got things right:

- [Jellyfin](https://jellyfin.org), the media server Cratarr was first built alongside, and whose Android app
  Cratarr's grew from.
- [Navidrome](https://www.navidrome.org), [gonic](https://github.com/sentriz/gonic) and
  [nghe](https://github.com/vnghia/nghe), whose ways of serving OpenSubsonic Cratarr's follow
  ([0030](docs/decisions/0030-cratarr-serves-opensubsonic.md)).
- [Symfonium](https://symfonium.app) and [Finamp](https://github.com/finamp-app/finamp), whose player, menus and
  settings Cratarr's follow ([0019](docs/decisions/0019-remote-features-from-finamps-player.md),
  [0021](docs/decisions/0021-menus-are-finamp-style-sheets.md)).
- [Snapcast](https://github.com/badaix/snapcast), whose protocol and timekeeping playing in step uses
  ([0037](docs/decisions/0037-sync-play.md)).
- [Seerr](https://github.com/seerr-team/seerr), for its layout and its settings that choose from what the servers
  already know ([0009](docs/decisions/0009-library-uses.md)).
- [AudioMuse-AI](https://github.com/NeptuneHub/AudioMuse-AI) for its analysis, [Beat This!](https://github.com/CPJKU/beat_this)
  for the beats, and [ListenBrainz](https://listenbrainz.org) for listening history, imported and scrobbled.
- The photographers of Home's skies and the flows' backgrounds, on Unsplash (named in
  [web/public/skies/CREDITS.txt](web/public/skies/CREDITS.txt) and [web/public/backdrops/CREDITS.txt](web/public/backdrops/CREDITS.txt)).
- [libopus](https://opus-codec.org) (BSD) for the Opus copies, [LAME](https://lame.sourceforge.io) (LGPL) for the MP3
  copies a browser that takes neither FLAC nor Opus plays, [alac-encoder](https://crates.io/crates/alac-encoder) (Apache
  2.0 or MIT) for the ALAC copies, [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL 2.0) to read the files, and
  [rusty-chromaprint](https://github.com/darksv/rusty-chromaprint) (MIT) with [AcoustID](https://acoustid.org) to know a
  recording by its sound.

## License

Cratarr is free software under the GNU Affero General Public License, version 3 or (at your option) any later version:
see [LICENSE](LICENSE). Whoever runs a modified Cratarr for others over a network offers them its source
([0029](docs/decisions/0029-agpl-licence.md)).

The Android app in [android/](android) is [Jellyfin's Android app](https://github.com/jellyfin/jellyfin-android) made
into Cratarr's, and keeps its own licence, the GNU General Public License version 2 ([android/LICENSE.md](android/LICENSE.md)).
