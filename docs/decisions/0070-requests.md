# 0070: Requests: Want for everyone, in a queue Cratarr keeps

- Status: accepted (the owner, 2026-10-24: for someone not an administrator Want "shouldn't automatically monitor in
  Lidarr. It should use a queue the way Seerr works"; "the request queue would come in 0.9"; the queue on a page of its
  own, "Requests, left of Downloads"; every account may request; no limits for now)
- Date: 2026-10-24
- Release: 0.9
- Builds on: 0013 (Incoming), 0051 (accounts and administrators), 0067 (one import, its matcher), 0069 (Discover)
- Superseded in part by: 0.17's AL02 (the owner, 2026-11-18: "No approval per request"; *Request albums* is the gate,
  room a brake): a Want is approved at once, with no one's yes, and goes ahead; over its asker's room it waits, saying so,
  and goes by itself once under. *Auto-approve* is gone, and 0.16's pending requests went ahead at the upgrade.

## Context

Discover's Want (0069) sends an album to Lidarr: the artist added where Lidarr has not got it (its other albums
unmonitored), the album monitored and searched for, so it arrives in Incoming. Since 0.8.9 Want is an administrator's
only: anyone else's is refused ("Want is an administrator's: ask one"), and the page shows it unavailable. Everyone else
can see what they would like, but not ask for it.

Seerr (the 2025 merger of Overseerr and Jellyseerr, MIT, github.com/seerr-team/seerr) solves this for films and series
in front of Radarr and Sonarr: a request is asked for, an administrator approves or declines it, and only an approved
one reaches Radarr. Its model is taken here, its code is not (TypeScript, for films and series); it is credited.

Lidarr is, for Cratarr, an acquisition engine: a want list by MusicBrainz plus a search-and-import pipeline that drops
albums into Incoming. Music also comes from elsewhere than Soulseek, so Lidarr stays; but the want list is Cratarr's
(the owner liked the intermediate step): Lidarr is one way of carrying a request out.

## Decision

**Cratarr keeps the requests, each with its own status, and hands an approved one to a fetcher.**

- **A request:** an album (MusicBrainz release group where known, title, artist, year, its cover), who asked, when,
  and its status: *pending*, *approved*, *declined* (with the reason, if one was given) or *cancelled* (by the one who
  asked, while pending). Kept in Cratarr's data folder, the account's by name (0051).
- **Who may do what**, per account (the administrators' Accounts, 0051):
  - *Request*: on for every account out of the box; an administrator can take it away.
  - *Auto-approve*: off out of the box; an administrator's own Wants are always approved at once (Want as in 0069).
  - *Manage requests*: the administrators; can be given to an account.
- **Approved, it is fetched:** by a *fetcher*, behind one interface (`want`, `status`, `cancel`), so another (slskd
  directly, say) could take Lidarr's place without the requests, their queue or their statuses changing. Lidarr is the
  first: 0069's Want, with the quality and metadata profiles and root folder chosen on Lidarr's page (0.8.9), searched
  again only when the album is out and not there yet (Seerr's rule).
- **Two statuses side by side:** the request's (pending, approved, declined) and the album's: *requested*, *being
  fetched* (Lidarr's queue, with how far), *in Incoming*, *in the library* (0067's matcher), *partly there*. The one who
  asked sees both on the album in Discover and on the Requests page.
- **A page of its own, Requests, left of Downloads:**
  - everyone: their own requests, newest first, with both statuses; a pending one can be cancelled;
  - those who manage requests: everyone's pending requests too, approved or declined one at a time or many at once (the
    select mode every list has), a reason optional;
  - and **"Lidarr is looking for these"** (the owner: "surface the monitor of Lidarr in Cratarr"): what Lidarr has
    monitored and not found yet (its Wanted, `/api/v1/wanted/missing`) and what it is fetching now (`/api/v1/queue`),
    each with how far it is, so the requests and Lidarr's own watch read as one.
- **Health:** "3 requests waiting", for those who manage requests, opening the Requests page.
- **Discover:** Want for everyone who may request: "Requested" on the card once asked, then the album's status;
  declined shows the reason. An administrator's Want goes straight through, as in 0069. An album asked for stays on
  Discover, its status on its card, until the library has it (0069's Want took it off the list at once).
- **Taken back:** a pending request by the one who asked (or by those who manage requests); an approved one only by
  those who manage requests, the fetcher then told to stop looking for it (`cancel`; what is there already stays).
- **The rights are the account's permissions** (0051's `Permissions`, the Users panel): *Request albums*, *Requests
  approved at once*, *Answer requests*, beside the others.
- **No limits** in 0.9 (Seerr's per-week limits can come later).

## Consequences

- Want reaches Lidarr only through an approved request; an administrator's approval (or their own Want, or an account
  with Auto-approve) is the one way in.
- The requests outlive Lidarr: another fetcher can carry them out later, and a Lidarr that is gone leaves the requests
  and their history as they were.
- The page reads Lidarr's Wanted and queue while it is open (Lidarr is asked, not watched), so a Lidarr that is slow or
  down shows as such and nothing else waits on it.
- A new store in the data folder (requests, with their statuses and history), and three permissions on each account.

## Amended (recorded 2026-12-24): two more ways a request closes; every fetcher connected

- **Rejected and delivered** (2026-11-16 and 2026-11-17). Beside "*pending*, *approved*, *declined* … or *cancelled*":
  a request whose arrival is rejected closes as *rejected*, and a copy in the trash never counts as had (the owner,
  2026-11-16, by question); one whose record is done in a library closes as *delivered*, kept in the history and pulling
  no copy, room or search any more (the owner, 2026-11-17, by question: "Closes when done"). Wanted again, either is a
  new request.
- **Every fetcher connected** (2026-11-03). No longer: Lidarr as the one fetcher, another one that "could take Lidarr's
  place". A request goes to every fetcher connected, Lidarr and Soulseek as siblings, and Requests lists one list per
  fetcher ([0099](0099-soulseek-in-cratarr.md)'s amendment of 2026-11-03).

## Amended (2026-11-18, recorded 2026-12-25): taken back while it runs

"An approved one only by those who manage requests" no longer holds. With every Want approved at once (AL02, the owner,
2026-11-18: "No approval per request"), no request is left pending for the one who asked to cancel. So an open request is
taken back by the one who asked, or by those who manage requests.
