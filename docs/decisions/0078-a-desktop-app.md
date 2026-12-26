# 0078: A desktop app: Cratarr's pages in a window of their own, Linux first

- Status: accepted (the owner, 2026-10-29: "Could we easily create a Linux app first for Linux Mint / Ubuntu?"; of
  the installed page, a thin shell and a full app, the thin shell)
- Date: 2026-10-29
- Builds on: 0031 (the Android app, thin at first), 0033 (a page is a player while it is open), 0.9.8 (Downloads in
  the installed page)
- Amended 2026-11-04 (the owner): the app carries its own copy of the page (0085, step 1), and it is built and installed
  locally, never published ("not GitHub pages, local only").
  See the two amendments below.

## Context

On a Linux computer the web app already installs as an app from Chrome or Chromium: a window and a launcher of its
own, Downloads, the desktop's media controls (the page's media session), and Play On while it is open. A browser
holds it back where a computer is meant to be one of Cratarr's players:

- It installs only over https: a server reached at a home-network address over plain http gets no service worker, so
  no install and no Downloads.
- It plays only after the page was clicked once (the browser's autoplay rule): a play sent from another player shows
  "Tap to play".
- Closed, it is no player; it does not start with the computer; a covered window's timers are slowed.
- One install holds one server.

A full app, playing natively as the Android app does since 0031 (its own engine, the tape, the local library), means
porting the Android app's player: a big job.

## Decision

**A thin desktop app (Electron), as the Android app began: it shows the server's own pages in a window of its own,
and the page plays as in a browser. Linux first, as a .deb from an APT repository; Windows as an installer that
updates itself.**

- Nothing of the web app is built in. The pages come from the server, so the app follows each server's version.
  *Amended 2026-11-04: the app carries its own copy of the page, as the Android app does (0085, step 1;
  `desktop/page.js`), answered on the server's address in place of the server's page files, so cookies, the session
  and the secure context stay the server's. Which copy, as Android's BundledPage: the server's release newer, or the
  same release built again, the server's; older, or the same build, or the server not heard from, the app's. Beyond
  Android's: Vite's fingerprinted files are the app's wherever it has them, and with the server's copy chosen but
  out of reach (no answer, an error page), the app's opens: a blank window never. What the page stores is kept for
  good (the shell asks `navigator.storage.persist()` and grants it).*
  *Amended 2026-11-08 (the owner's offline test on a laptop): out of reach has a bound. A network gone silent
  answers nothing and refuses nothing, and the window stayed blank 2 min 14 s, until the connection gave up. Now the
  server gets 3 s to begin its answer for its page, and a proxy's refusal in front of it (403, 502 to 504) counts as
  no answer; after that it counts as out of reach for a minute, or until it answers anything, and the page's files are
  the app's at once. The service worker's script is the one exception: the server's or none, so the browser keeps the
  worker it has.*
- The server's address is asked once, on the app's one page of its own; the health check (`/api/health`, open to
  all) tells a Cratarr server from anything else. **Change server…** (the window's menu, shown with Alt, and the
  tray's) asks again; the app then starts afresh with it.
- What the app adds to the installed page:
  - The autoplay rule is off: a play sent from another player sounds at once.
  - A hidden or covered window keeps its timers (its reports to Cratarr, the next track).
  - Closing the window leaves it running in the tray, playing and a player; **Quit** ends it. **Start at login**
    (tray and menu) starts it with its window hidden: on Linux an XDG autostart entry, elsewhere the system's login
    item.
  - A plain-http server is treated as a secure origin (Chromium's `unsafely-treat-insecure-origin-as-secure`, for that
    one origin), so the service worker and Downloads work there as on https.
- The page knows the app by `window.CratarrDesktop` (its version, the computer's name): there it counts as installed
  (Downloads), and the computer's name is the player's first name. Otherwise it is the browser's page: Settings →
  This browser, no `CratarrApp` bridge, the page's own player.
- The window is the server's alone: another site's link opens in the computer's browser. The page may copy, go
  fullscreen, keep the screen on and choose a speaker; nothing else (no camera, microphone or location).

## Distribution

*Amended 2026-11-04 (the owner: "not GitHub pages, local only"): the desktop app is not published. It is built where it
is used, from the repository at a release's version, and installed with apt from its `.deb`; no APT repository, no
GitHub Pages, no updater, and the release workflow builds no desktop app. What follows was the plan of 2026-10-29,
never run (no tag was pushed).*

The owner, 2026-10-29: conventional open-source workflows only, nothing of the house's
own.

- One GitHub Release per version tag, built by GitHub Actions for every platform: the `.deb`, the Windows installer,
  the Android app, and `SHA256SUMS` of them all.
- Linux: a signed APT repository on GitHub Pages, so Mint and Ubuntu update through apt and the Update Manager. It holds
  the latest release's `.deb`, the Release file signed with a key kept as an Actions secret, and the key's public half
  beside it.
- Windows: electron-updater, from the GitHub releases; unsigned for now.
- Keys are Actions secrets; the owner keeps their backups in a password manager. The APT key is made by the owner
  (`desktop/make-apt-key.sh`), so no one else sees it.
- Every build carries the release's version, so apt and the updater see each release as newer. A hotfix's tag
  (v0.9.15-1) is built at its base version with the hotfix's number as the build number. That number is the `.deb`'s
  revision (0.9.15-1, above 0.9.15), where semver's prerelease would have made it 0.9.15~1, below.
- No hard-coded IP address or other house-specific endpoint in a build: the check before each build refuses private
  IPv4 addresses and home-network host names; a house's own names come from a secret, never this repository.

## Consequences

- The app's own code is small (`desktop/`: the window, the tray, the menus, the address page); the page stays one.
- The same shell builds for Windows and macOS when wanted (electron-builder), unsigned for now.
- Not in it, as in a browser: leading a sync group (0037), the app's tape engine, the local library (0052). They stay
  the Android app's.

## Amended (recorded 2026-12-24): a hidden window is throttled; closing hides it only where a tray shows

- **A hidden window** (2026-12-10). No longer: "A hidden or covered window keeps its timers". Hidden to the tray or
  minimized, the page is hidden and Chromium throttles it again (`backgroundThrottling` back on), so it draws nothing;
  the player's own fix keeps a start from rest and a handover on time (the owner, 2026-12-10, by question;
  [plans](../plans.md), 0.19.2; shipped in 0.19.2).
- **Closing the window** (2026-12-16). No longer, everywhere: "Closing the window leaves it running in the tray". It
  hides to the tray only where a tray shows; else the app ends, never hidden with no way back (the owner, 2026-12-16,
  by question; [plans](../plans.md), 0.19.6).
