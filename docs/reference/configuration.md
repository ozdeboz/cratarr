# Configuration

What Cratarr's container takes: its ports, its mounts, its user and its environment. Almost everything else is set in Settings,
and each setting is explained where it is set.
[How to run Cratarr with Docker Compose](../how-to/run-cratarr-with-docker-compose.md) puts these together.

## Ports

| Port | What answers there |
| --- | --- |
| 8080 | The web app, Cratarr's API and OpenSubsonic (`/rest`). Changed with `CRATARR_BIND`. |
| 1704 | Playing in step, for players on your home network. Changed with `CRATARR_SNAPCAST_BIND`, which can also turn it off. |

## Mounts

| In the container | What it holds |
| --- | --- |
| The music folders (`/music` in the examples) | The folders Cratarr serves: main libraries, Incoming, someone's own music. Writable, as one mount where they can share one. Each is chosen in Settings → Libraries. |
| `/data` | [The data folder](#the-data-folder). Without it, nothing is kept between starts. |

## User

The container's user and group own what Cratarr writes: run it as the user that owns your music files. No `PUID` or `UMASK` is
needed.

## The data folder

The data folder holds `settings.json` (secrets: readable by its owner only) and SQLite databases. `library.sqlite` is built again
when it is missing; the rest is worth [backing up](../how-to/back-up-cratarrs-data.md).

`playlists/` holds a `.m3u` copy of every playlist, written again when the playlist changes, for other software: the first
administrator's at the top, each other account's in a folder of its own. The playlists themselves are in Cratarr's database
([PLS-1](spec/crates-and-playlists.md#pls-1-a-playlist-is-a-list-a-person-keeps)).

## Environment

The environment covers what has to be known before the page opens, and seeds a few settings that Settings can change later: what
Settings saves wins.

| Variable | Default | What it sets |
| --- | --- | --- |
| `CRATARR_BIND` | `0.0.0.0:8080` | The address and port the server listens on. |
| `CRATARR_DATA_DIR` | `/data` in the image | The data folder. Without it nothing is kept between starts. |
| `CRATARR_WEB_DIR` | `/web` in the image | The built web app (`web/dist`). Unset outside the image: `../web/dist` beside the source. |
| `CRATARR_SNAPCAST_BIND` | `0.0.0.0:1704` | The port for playing in step; empty turns it off. |
| `CRATARR_SNAPCAST_HOST` | none | The local address players reach that port on (and a Kodi box reaches Cratarr on), when it is not the one they open Cratarr's pages at. Also: Settings → Devices. |
| `CRATARR_BEAT_THIS` | off | `on`: the server hears new music's beats with the Beat This! model itself; off, they come from another computer ([how to add it](../how-to/add-analysis-from-audiomuse-ai-or-beat-this.md#beat-this)). Also: Settings → Libraries. |
| `CRATARR_ANALYSIS` | `keep` | The server's own analysis of the music (waveforms, tempo, loudness, the visuals' signals): `keep` analyses new music once half the library has an analysis (a first pass elsewhere, or all of it here), `all` analyses everything here, `off` none. Also: Settings → Libraries. |
| `CRATARR_PROXIES` | local addresses | The proxies whose forwarded client address is believed, as addresses or ranges, comma-separated (`172.19.0.0/16, 192.168.1.5`). Unset: a proxy on a local address (loopback, private ranges, link-local, IPv6 unique local); one elsewhere must be named. Also: Settings → Authentication. |
| `CRATARR_PLAYLIST_DIR` | none | The playlists' folder until a music folder is chosen in Settings. |
| `CRATARR_SUBSONIC_USER`, `CRATARR_SUBSONIC_PASSWORD` | none | An account made at the first start with them. Its password is then the account's: changed in Account, it stays. |
| `JELLYFIN_URL`, `JELLYFIN_API_KEY`, `CRATARR_PLAYER_CLIENT` | none | A Jellyfin source on the first start, until one is saved in Settings. |
| `LIDARR_URL`, `LIDARR_API_KEY` | none | Lidarr until it is saved or removed in Settings. |
| `RUST_LOG` | `info` | What the server logs. Settings → Diagnostics can log more for a while. |

Other `CRATARR_` variables in the code are for tests and lab tools: a running server needs none of them.

### Retired

No longer read. When one is set, the server logs at start that it can be removed ([0005](../decisions/0005-pluggable-sources.md)):
`CRATARR_MUSIC_PREFIXES` and `CRATARR_JELLYFIN_PLAYLIST_DIR` (Cratarr finds the folders on its own), and `JELLYFIN_USER_ID` (no
Jellyfin user is involved).
