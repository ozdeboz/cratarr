# Interface text

The text Cratarr shows people, in the page, the desktop app and the Android app: where it lives, how the server's messages reach
it, and how a language is added. One rule at a time, each with its id (see [rule ids](README.md#rule-ids)) and the decision it
comes from.

## Rules

### TX-1 Every text lives in a catalog

Planned: later (Interface text).

Every text the page shows is a message in a catalog, under a key, never written into a component. The default catalog is English,
in American spelling. A language is one catalog file: adding one changes no code. The page uses Paraglide JS, which compiles each
message into a typed function, so a message missing from the default catalog fails the build. The desktop app shows the page and
so the same catalog; the Android app's own few texts are Android string resources, in English.

- **Given:** the page's components, and a message `record.copies` with a form for one ("1 copy") and for more ("# copies").
- **When:** the page is built and shows a record with one copy, then one with three.
- **Then:** it reads "1 copy", then "3 copies"; a component that names a key the catalog lacks fails the build.
- **Never:** a text written into a component; two catalogs holding one message.

From: the owner, 2026-12-02 (by question: Paraglide JS, the catalog plus its guard).

### TX-2 The server sends keys, the page words them

Planned: later (Interface text).

What the server tells a person (an error, a notice, a job's state) it sends as a message key and its values, part of the server's
typed contract with the page. The page words it from its catalog, in the person's language. The server's own log stays plain
English, for the administrator.

- **Given:** a copy that fails to move.
- **When:** the server tells the page.
- **Then:** it sends `copy.failed` with the record's id and title; the page shows the catalog's text for it; the server's log says
  in English what failed and why.
- **Never:** finished text in a message to the page; a key the page's catalog does not hold (the contract's types catch it).

From: the owner, 2026-12-02 (by question: the page renders the server's keys).

### TX-3 No new hard-coded text

Planned: later (Interface text).

A check fails on any text a component shows that is not a catalog message. A text that is no language's (a symbol, a number, a
name from the library) is marked as such where it is written.

- **Given:** a component that shows the literal "Saved".
- **When:** the checks run.
- **Then:** the check fails, naming the file and line.
- **Never:** a hard-coded text passing; a library name (an artist's, a record's) taken for interface text.

From: the owner, 2026-12-02 (by question: the catalog plus its guard).

### TX-4 Dates and numbers in the person's way

Planned: later (Interface text).

Dates, times, numbers and durations are formatted by the browser's standard formatting (`Intl`, from Unicode's CLDR data) for the
person's language, never by hand.

- **Given:** a play at 2026-12-02 14:30 and a library of 12,345 tracks.
- **When:** the page shows them in English (United States).
- **Then:** "Dec 2, 2026, 2:30 PM" and "12,345", as the standard formatting gives them.
- **Never:** a date or a number put together by hand.

From: the owner, 2026-12-02 (the catalog's foundation).

### TX-5 The docs' reference is made from the catalog

Planned: later (Interface text).

What the page explains beside a control (a setting's (i), a visuals setting's help, a Health finding's detail) is a catalog
message, and the documentation never writes it again: the reference pages for the settings, the visuals and Health's findings are
generated from the default catalog when the documentation is built. A rule in this specification names the catalog key that shows
it, and a check fails on a key the catalog lacks. Until the catalog exists, those pages are not written by hand: each setting is
explained where it is set.

- **Given:** the message `settings.proxies.more`, the (i) text of Trusted proxies.
- **When:** the documentation is built.
- **Then:** the settings' reference shows that text under Trusted proxies; a change to the message changes both.
- **Never:** a documentation page holding its own copy of a catalog message; a rule naming a key the catalog lacks.

From: the owner, 2026-12-24 (by question: the catalog is the one source and the documentation is generated from it; until then
those pages wait, their empty pages out of the documentation's contents).

### TX-6 An (i) leads to the page that says more

Planned: later (Interface text).

Where a documentation page goes further than an (i) sheet (a how-to guide, a rule), the sheet ends with one "Learn more" to that
page, and only there: most sheets have none. Every such link is built by one helper from the page's path and heading, never
written out by hand, and a check fails on a link whose page or heading is missing. "Learn more" is a catalog message itself.

- **Given:** Trusted proxies' (i), and the guide "How to reach Cratarr from outside your home".
- **When:** the sheet opens.
- **Then:** it shows its text, then "Learn more", which opens that guide.
- **Never:** a link written out by hand; a link to a page or heading that does not exist; a "Learn more" where no page says more
  than the sheet.

From: the owner, 2026-12-24 (by question: one "Learn more" at the end of MoreInfo's sheet, cleared as an extension of it).

### TX-7 The server serves its own version's documentation

Planned: later (Interface text).

The image carries the documentation built for its version (mdBook's static pages), and the server serves it at `/docs`, so a
"Learn more" opens the page written for the version running, on the home network too, with no internet.

- **Given:** an install running a release whose settings differ from the newest release's.
- **When:** a "Learn more" is followed.
- **Then:** `/docs` shows the page as it was written for the running release.
- **Never:** a "Learn more" that leaves the server; another version's documentation.

From: the owner, 2026-12-24 (by question: the documentation the server serves, as a self-hosted GitLab serves `/help`).

## History

- The owner, 2026-12-02: asked for American spelling everywhere, chose to start with this foundation, so that American English is
  the default catalog's content and other languages come as files.
- The owner, 2026-12-24 (by question, after the documentation's in-app overlap was mapped: 113 (i) texts in 37 components, the
  visuals' help, Health's details, and the trusted proxies' rule already written in four places): TX-5 to TX-7, and Interface
  text first after 0.22.
