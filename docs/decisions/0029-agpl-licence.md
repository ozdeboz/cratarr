# 0029: The AGPL licence

- Status: accepted
- Date: 2026-10-15

## Context

The repository said MIT from its first server commit (2026-10-12), but the owner had never chosen a licence, and
Cratarr was not yet published. The owner is considering making Cratarr an OpenSubsonic server itself, in place of
Navidrome. The strongest open projects to learn from and reuse are copyleft: Navidrome, gonic and LMS (GPL-3.0), and
nghe, an OpenSubsonic server in Rust (AGPL-3.0). Under MIT none of their code could be used, translations included.

## Decision

Cratarr is licensed under the **GNU Affero General Public License, version 3 or any later version**
(`AGPL-3.0-or-later`), chosen by the owner on 2026-10-15.

- Code from GPL-3.0 and AGPL-3.0 projects may be used and adapted, with its copyright notices kept.
- Dependencies stay under licences that may be combined with it (MIT, Apache-2.0, MPL-2.0 today).

## Consequences

- Whoever runs a modified Cratarr for others over a network must offer them its source; running it unmodified, or
  for oneself, asks nothing.
- Nobody can make a closed version of Cratarr, nor build it into closed software.
- Changing the licence later needs every contributor's consent once others contribute.
- An iOS version through Apple's App Store would be hard; F-Droid and Google Play accept the AGPL.

## Amendment (2026-10-15): the Android app keeps Jellyfin's licence

The Android app starts as Jellyfin's Android app (jellyfin/jellyfin-android), imported into `android/`. That app is
GPL-2.0 and says nothing of later versions, and its many contributors cannot all be asked, so it cannot become AGPL:
`android/` stays GPL-2.0, with its own `LICENSE.md`, and the rest of the repository stays AGPL-3.0-or-later. One
repository may hold both: they are separate programs that talk over the network, which both licences treat as
mere aggregation.

- No code moves between `android/` and the rest, in either direction (GPL-2.0-only and AGPL-3.0 code cannot be
  combined into one program).
- The app loads Cratarr's pages from the server, as Jellyfin's app does; the web app is not built into the APK.
- Jellyfin's copyright notices stay; Cratarr's own changes to the app are GPL-2.0 as well.

## Amended (2026-10-30, recorded 2026-12-24): the app carries its own copy of the page

"The app loads Cratarr's pages from the server, as Jellyfin's app does; the web app is not built into the APK" no longer
holds: the APK holds the web app's build and opens it at once, anywhere, taking the server's pages where they are newer
([0085](0085-offline-first.md) point 1).

## Amended (2026-12-25): the app is to become AGPL too, and stays in the house until then

Two of the lines above no longer hold, so the argument that rests on them does not either: "No code moves between
`android/` and the rest, in either direction", and "they are separate programs that talk over the network". The app has
Cratarr's rules crate (AGPL-3.0-or-later) compiled in, called from Kotlin (`server/rules-ffi`,
[0101](0101-own-music-one-track-id-library-on-the-device.md)), and carries the web app's build
([0085](0085-offline-first.md)). The Free Software Foundation lists the AGPL as
[not compatible with GPL-2.0](https://www.gnu.org/licenses/license-list.html#AGPLv3.0), and takes modules linked together in
one address space as [almost surely one program](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation).

The owner, 2026-12-25:

- What is left of Jellyfin's code in `android/` is written anew, and the app then becomes AGPL-3.0-or-later like the rest.
  By a comparison of lines that day it is about 60 lines in the four files credited to Jellyfin, most of them Android's own
  method signatures; the build files, the manifest and a few resources are still to be read the same way.
- Until then the app is given to no one outside the house. No release on GitHub has carried it.
- Not taken: offering Cratarr's own code under GPL-2.0 as well. The web app holds AGPL code from others (Hydra's) and an
  outside contribution, which are not Cratarr's to offer so.
