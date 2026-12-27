// The global search's state (decision 0072; the owner, 2026-10-25, mockup 3): what the words find everywhere, asked
// while any search is on, so its count shows beside the page's before it is looked at; and which the page or panel
// shows, its own results or everywhere's (the globe beside the search, lib/shell/ContentControls). The library's kinds and what is not in it from the
// server, the pages and Settings' parts from the browser (lib/everywhere).
import { hiddenLibraries } from '../lists/listFilter.svelte';
import { ownMode } from '../core/serverMode.svelte';
import { type BeyondAlbum, type BeyondArtist, type SearchKind, type SearchAnswer } from '../core/api';
import { searchBeyond } from './calls';
import { search } from '../lists/calls';
import { previewCrate } from '../crates/calls';
import { quickOn } from '../crates/quickCrates.svelte';
import { whenReadsMove } from '../core/deviceIndex.svelte';
import { pageStep } from '../core/panel.svelte';
import { pageView } from '../lists/pageView.svelte';
import { searchScope } from '../lists/searchScope.svelte';
import { prefs } from '../core/prefs.svelte';
import { byRelevance, provided, relevance, words, type SearchResult } from '../core/search';
import { keep } from './searchKept';
import { beyondFound, beyondKey, beyondSubject, knownOf } from './beyondRows';
import { untrack } from 'svelte';
import { TERM_KINDS, answerOfTerms, conditionsOf, crateOfLine, modesFrom, readLine, type Chip, type Found as Finds, type Modes } from '../lists/quickCrate';
import { errorWords } from '../core/said';
import { names, sourceName, why } from '../records/recordPage';
import { when } from '../ui/when';
import type { BeyondFound } from '../generated/BeyondFound';
import type { NoList } from '../generated/NoList';

/** A result: a track's own id in `track`; an artist's id for life in `id` (W10: their page), their number where the server gives it. */
export type Found = SearchResult & { track?: string; id?: string; number?: number };
/** A group of results; `whole`, Beyond shown whole in place (its heading opened, or nothing else found). */
export type FoundGroup = { kind: string; label: string; items: Found[]; total: number; whole?: boolean };

/** The server's kinds, the library's first, then what is not in it (decision 0072, 7). */
const LIBRARY: { kind: SearchKind; label: string }[] = [
  { kind: 'artist', label: 'Artists' },
  { kind: 'album', label: 'Records' },
  { kind: 'track', label: 'Tracks' },
  // Classical's works (0.12, decision 0086; the owner, 2026-10-30: works reachable), each opening its sheet (lib/library/WorkSheet).
  { kind: 'work', label: 'Works' },
  { kind: 'playlist', label: 'Playlists' },
  { kind: 'crate', label: 'Crates' },
  { kind: 'genre', label: 'Genres' },
  // The harvest's words (0.9.7; the owner, 2026-10-26: a group per kind), each opening its crate.
  { kind: 'style', label: 'Styles' },
  { kind: 'mood', label: 'Moods' },
  { kind: 'tag', label: 'Tags' },
  // The labels (0.11, the owner, 2026-10-30), each opening its crate as a word's; a server before 0.11 finds none.
  { kind: 'label', label: 'Labels' },
];
/** Known elsewhere (decision 0076): what Cratarr keeps of music not in the library (0.9.13's server adds the last
 *  three; one before it leaves them out). */
const ELSEWHERE: { kind: SearchKind; label: string }[] = [
  { kind: 'missing', label: 'Missing from your artists' },
  { kind: 'spotify', label: 'On your Spotify' },
  { kind: 'suggested', label: 'Suggested' },
  { kind: 'requested', label: 'Requested' },
  { kind: 'excluded', label: 'Left out by Discover' },
];
/** A few of each kind. */
const EACH = 5;
/** All the server's kinds, as everywhere asks them. */
const KINDS = [...LIBRARY, ...ELSEWHERE].map((k) => k.kind);

export const globalSearch = $state({
  /** The server's last answer: kept while new words are asked, so the results stay until the new ones are in (the
   *  owner, 2026-10-25); none without words. */
  found: null as { q: string; r: SearchAnswer } | null,
  /** The words the server failed for, and why: said with Try again, never the wait for ever (the owner, 2026-11-02:
   *  errors are never shown as nothing). */
  failed: null as { q: string; error: string } | null,
  /** Asked again after something changed what it finds (an exclusion taken back). */
  again: 0,
  /** Beyond (decision 0076): what MusicBrainz (and Discogs, 0.9.13's server) find for the settled words, its artists and its
   *  records as far as its pages have come (`done`: no more), the sources it still asks (`asking`) and those that failed
   *  (`missing`), and where each source's next page begins (`next`). Find more music's own since 0.19's fold: no page of its own. */
  beyond: null as { q: string; albums: BeyondAlbum[]; artists: BeyondArtist[]; done: boolean; asking: string[]; missing: NoList[]; next: number } | null,
  /** Beyond's heading opened: shown whole in place, its artists and all its records, more as it scrolls (0.19's fold). New words
   *  close it. */
  beyondOpen: false,
  /** Beyond's next page failed for these words, or its search whole: said with Try again, the list not ended there (SB29). */
  beyondFailed: null as string | null,
  /** Show all (decision 0076): the one kind shown whole, as far as it has come. */
  all: null as string | null,
  allFound: null as { q: string; kind: string; items: Found[]; total: number; done: boolean } | null,
  /** The words read as a crate (0.13; the owner, 2026-10-31), once for the crate card (lib/search/SearchCrateCard), the
   *  field's dimmed joining words (lib/shell/ContentControls) and the results: its terms, their joins, and what its terms find
   *  (`r`), which the results show instead of what the whole line finds. Null where the words are no crate; the last
   *  one kept while new words are read (its `q` says whose). */
  crate: null as { q: string; chips: Chip[]; modes: Modes; r: SearchAnswer; preview?: CardPreview | null } | null,
  /** The words whose reading as a crate has landed, a crate or none, or failed (a page's list holds what it showed
   *  until then: lib/lists/quickCrate listQueries). */
  readFor: null as string | null,
});

/** A crate card's count and its first records' covers (the server's: the first six records, a crate's own order coming
 *  a record at a time; a first page of 24 tracks was two albums, fewer than the strip's four, and the card showed no
 *  covers, the owner 2026-10-31). One track: the card lists none (the server asks one at least). */
const COVERS = 6;
export const cardPreview = (chips: readonly Chip[], modes: Modes) =>
  previewCrate(conditionsOf(chips, undefined, modes), 1, prefs.source || undefined, { without: hiddenLibraries(), covers: COVERS });
export type CardPreview = Awaited<ReturnType<typeof cardPreview>>;

/** Whether the words' reading as a crate is still on its way: two words or more, not read yet. */
export const readingPending = (q: string) => words(q).length >= 2 && globalSearch.readFor !== q;

/** How many of each kind a phrase's readings offer (lib/lists/quickCrate's crate search asks as many). */
const READINGS = 3;

/** Beyond is asked once the words settle (decision 0076: about half a second, three letters at least), each query's
 *  answer kept, so typing back and forth asks nothing again. */
const BEYOND_MS = 500;
const beyondKept = new Map<string, NonNullable<typeof globalSearch.beyond>>();
/** How many records a page of Beyond brings. */
const BEYOND_PAGE = 20;
/** Beyond asked for the words, each source's rows as it answers (LK.D8: the search is a job), the whole answer at its end: kept for
 *  the words only where no source failed. `wanted`: whether they are still the words. */
async function askBeyond(q: string, wanted: () => boolean) {
  const shown = (r: BeyondFound, done: boolean) => ({
    q,
    albums: r.albums,
    artists: r.artists,
    done,
    asking: r.asking ?? [],
    // One switched off is a choice, not a failure.
    missing: (r.no_list ?? []).filter((x) => x.said !== 'off'),
    next: BEYOND_PAGE,
  });
  try {
    const r = await searchBeyond(q, BEYOND_PAGE, 0, (so) => void (wanted() && (globalSearch.beyond = shown(so, false))));
    const found = shown(r, r.albums.length < BEYOND_PAGE);
    if (!found.missing.length) beyondKept.set(q.toLowerCase(), found);
    if (wanted()) globalSearch.beyond = found;
  } catch (e) {
    if (wanted()) globalSearch.beyondFailed = errorWords(e, 'The search could not be asked');
  }
}
/** Beyond asked again for the words as they are (Try again). */
export function beyondTry() {
  const q = pageView.query.trim();
  globalSearch.beyondFailed = null;
  void askBeyond(q, () => pageView.query.trim() === q);
}
/** What Beyond says of its sources for the words, beside its rows: whom it still asks, or what failed, with Try again. */
export function beyondSaid(): { asking: string } | { missing: string } | null {
  const b = globalSearch.beyond?.q === pageView.query.trim() ? globalSearch.beyond : null;
  if (!b) return globalSearch.beyondFailed ? { missing: globalSearch.beyondFailed } : null;
  if (b.asking.length) return { asking: `Still asking ${names(b.asking.map(sourceName))}` };
  return b.missing.length ? { missing: `${why(b.missing, when)}: what ${b.missing.length > 1 ? 'they have' : 'it has'} is missing here` } : null;
}
/** The server's answers kept by their words, and Show all's as far as it came (0.10; the owner, 2026-10-30: back to
 *  a search, everywhere's results came back only after a while): back shows them at once, asked again behind them. */
const foundKept = new Map<string, SearchAnswer>();
const allKept = new Map<string, NonNullable<typeof globalSearch.allFound>>();
/** What an answer is kept under: its words (Show all's, with its kind) and the libraries switched off it was asked without,
 *  so a library switched shows none asked with it (the repository audit of 2026-12-10, item 5). */
const keptKey = (without: string[] | undefined, ...parts: string[]) => JSON.stringify([...parts, without ?? []]);

// What was found came from the other place, or failed on the way: asked of this one. Show all's is its kind's, kept under its words.
whenReadsMove.add(() => {
  foundKept.clear();
  allKept.clear();
  globalSearch.again++;
});

$effect.root(() => {
  // Asked a moment after the words stop changing; nothing for no words. No words: back to the page's own.
  $effect(() => {
    const q = pageView.query.trim();
    void globalSearch.again;
    if (!words(q).length) {
      globalSearch.found = null;
      searchScope.scope = 'page';
      return;
    }
    // The libraries switched off read here: a switch asks again (lib/listFilter).
    const without = hiddenLibraries();
    const kept = foundKept.get(keptKey(without, q));
    if (kept) globalSearch.found = { q, r: kept };
    let gone = false;
    const t = setTimeout(() => {
      search(q, KINDS, EACH, 0, without).then(
        (r) => {
          keep(foundKept, keptKey(without, q), r);
          if (gone) return;
          globalSearch.found = { q, r };
          globalSearch.failed = null;
        },
        // Unanswered: nothing to read the words by, so they are read as no crate.
        (e) => {
          if (gone) return;
          globalSearch.readFor = q;
          globalSearch.failed = { q, error: errorWords(e, 'The search could not be asked') };
        },
      );
    }, 300);
    return () => {
      gone = true;
      clearTimeout(t);
    };
  });
  // The words read as a crate, once the server's answer for them is in: the whole line from that answer, its phrases
  // asked as the results ask (each answer kept, so the terms' finds need no second asking).
  $effect(() => {
    const f = globalSearch.found;
    const q = pageView.query.trim();
    if (words(q).length < 2) return void ((globalSearch.crate = null), (globalSearch.readFor = q));
    if (!f || f.q !== q) return;
    let gone = false;
    const whole = words(q).join(' ');
    const answers = new Map<string, SearchAnswer>();
    const finds = (r: SearchAnswer): Finds => TERM_KINDS.flatMap((k) => r.groups[k]?.items.slice(0, READINGS) ?? []);
    const ask = (phrase: string): Promise<Finds> => {
      const key = words(phrase).join(' ');
      const got = key === whole ? Promise.resolve(f.r) : search(phrase, KINDS, EACH, 0, hiddenLibraries());
      return got.then((r) => (answers.set(key, r), finds(r)));
    };
    untrack(() =>
      readLine(q, ask).then(
        async (reads) => {
          if (gone) return;
          const chips = crateOfLine(reads);
          const modes = modesFrom(reads);
          // The card's count asked before the words count as read, so the card comes with the results, not after them
          // pushing them down (the owner, testing 0.16.0: "Trance 90s" came in three steps). Not asked, no card.
          const preview = chips && quickOn() ? await cardPreview(chips, modes).catch(() => null) : null;
          if (gone) return;
          globalSearch.crate = chips ? { q, chips, modes, r: answerOfTerms(q, chips.map((c) => c.term), answers) as SearchAnswer, preview } : null;
          globalSearch.readFor = q;
        },
        () => !gone && (globalSearch.readFor = q),
      ),
    );
    return () => (gone = true);
  });
  $effect(() => {
    const q = pageView.query.trim();
    // New words: Beyond closed again, its failure forgotten.
    untrack(() => {
      globalSearch.beyondOpen = false;
      globalSearch.beyondFailed = null;
    });
    // Beyond the library is Cratarr's (decision 0076): not in a mode of the device's own player (decision 0098).
    if (q.replace(/\s/g, '').length < 3 || ownMode()) return void (globalSearch.beyond = null);
    const kept = beyondKept.get(q.toLowerCase());
    if (kept) return void (globalSearch.beyond = kept);
    let gone = false;
    const t = setTimeout(() => void askBeyond(q, () => !gone), BEYOND_MS);
    return () => {
      gone = true;
      clearTimeout(t);
    };
  });
  // Show all: the kind's first page, again for new words or a library switched.
  $effect(() => {
    const kind = globalSearch.all;
    const q = pageView.query.trim();
    if (!kind || !q) return void (globalSearch.allFound = null);
    const kept = allKept.get(keptKey(hiddenLibraries(), q, kind));
    if (kept) return void (globalSearch.allFound = kept);
    void loadAll(q, kind, true);
  });
});

/** How many a Show all asks for at a time. */
const PAGE = 50;
/** Show all's next page (the first, `fresh`): the server's kinds by offset, the browser's whole at once. */
export async function loadAll(q: string, kind: string, fresh = false) {
  const was = globalSearch.allFound;
  if (!fresh && (!was || was.q !== q || was.kind !== kind || was.done)) return;
  const have = fresh ? [] : was!.items;
  const without = hiddenLibraries();
  const provider = provided().find((p) => p.kind === kind);
  if (provider) {
    const items = provider.find(words(q)).sort((a, b) => b.score - a.score) as Found[];
    globalSearch.allFound = { q, kind, items, total: items.length, done: true };
    keep(allKept, keptKey(without, q, kind), globalSearch.allFound);
    return;
  }
  try {
    const r = await search(q, [kind as SearchKind], PAGE, have.length, without);
    const g = r.groups[kind as SearchKind];
    const page = (g?.items ?? []) as Found[];
    const now = globalSearch.allFound;
    // A next page onto the list it was asked for only: one asked again since (other words, a library switched) is another.
    if (!fresh && now !== was) return;
    // A server that pages not (before 0.9.13) answers the first page again: nothing more then.
    const repeat = !!have.length && !!page.length && have.some((x) => x.subject === page[0].subject && x.track === page[0].track);
    const items = repeat ? have : [...have, ...page];
    const total = g?.total ?? items.length;
    globalSearch.allFound = { q, kind, items, total, done: repeat || !page.length || items.length >= total };
    keep(allKept, keptKey(without, q, kind), globalSearch.allFound);
  } catch {
    if (globalSearch.allFound) globalSearch.allFound.done = true;
  }
}
/** Beyond's heading opened: shown whole in place (0.19's fold of Find more music). */
export const openBeyond = () => void (globalSearch.beyondOpen = true);
let beyondAsking = false;
/** Beyond's next page, as its end comes into sight: each record once (by its record or group, lib/search/beyondRows). */
export async function moreBeyond() {
  const b = globalSearch.beyond;
  // Its first page whole first: a source still asked adds rows to it.
  if (!b || b.done || b.asking.length || beyondAsking || globalSearch.beyondFailed) return;
  beyondAsking = true;
  const { q } = b;
  const have = b.albums.length;
  try {
    // From where each source's last page ended: the rows shown are both sources' together, and would skip a page of each.
    const r = await searchBeyond(q, BEYOND_PAGE, b.next);
    const now = globalSearch.beyond;
    if (!now || now.q !== q || now.albums.length !== have) return;
    const seen = new Set(now.albums.map(beyondKey));
    const fresh = r.albums.filter((a) => !seen.has(beyondKey(a)));
    const found = { ...now, albums: [...now.albums, ...fresh], done: !fresh.length || r.albums.length < BEYOND_PAGE, next: b.next + BEYOND_PAGE };
    if (!found.missing.length) beyondKept.set(q.toLowerCase(), found);
    globalSearch.beyond = found;
  } catch (e) {
    if (globalSearch.beyond?.q === q) globalSearch.beyondFailed = errorWords(e, 'The search could not be asked');
  } finally {
    beyondAsking = false;
  }
}
/** Beyond's next page asked again after it failed (Try again). */
export function beyondAgain() {
  globalSearch.beyondFailed = null;
  void moreBeyond();
}
/** Opens a group whole (Show all), a step of the history so back returns to every group. */
export function showAll(kind: string) {
  pageStep({ searchAll: kind });
  globalSearch.all = kind;
}
if (typeof window !== 'undefined') addEventListener('popstate', () => (globalSearch.all = (history.state?.searchAll as string | undefined) ?? null));

/** Everywhere's groups, every kind wherever it opens (0.19.1, the owner, 2026-12-08: not coupled to the page; the page's own
 *  search is its filter): the server's library kinds, the browser's (pages, Settings), then what is not in the library.
 *  Read reactively. */
export function globalGroups(): FoundGroup[] {
  const q = pageView.query.trim();
  const query = words(q);
  if (!query.length) return [];
  // The last answer, the words' own once it is in; where they read as a crate, what its terms find (the owner,
  // 2026-10-31: a typed sentence still lists its artists, genres and their tracks). Failed for these words: not the last
  // answer, which was for others (2026-11-02).
  const failed = globalSearch.failed?.q === q;
  const f = (globalSearch.crate?.q === q ? globalSearch.crate.r : null) ?? (failed ? null : globalSearch.found?.r) ?? null;
  const server = (kinds: typeof LIBRARY): FoundGroup[] =>
    f
      ? kinds
          .map((k) => ({ ...k, items: (f.groups[k.kind]?.items ?? []) as Found[], total: f.groups[k.kind]?.total ?? 0 }))
          .filter((g) => g.items.length)
      : [];
  const here: FoundGroup[] = provided()
    .map((p) => {
      const all = p.find(query).sort((a, b) => b.score - a.score);
      return { kind: p.kind, label: p.label, items: all.slice(0, EACH) as Found[], total: all.length };
    })
    .filter((g) => g.items.length);
  // Ordered by relevance (the owner, 2026-10-26): within a group, direct hits first; the groups by their best, so the
  // one with the hit leads (an album found by its title above its artist found by it). What is not in the library
  // stays after the rest. Sorting keeps the order given for equals.
  const ranked = (gs: FoundGroup[]) =>
    gs
      .map((g) => {
        const items = g.items.map((it) => ({ it, r: relevance(query, it) })).sort((a, b) => byRelevance(a.r, b.r));
        return { g: { ...g, items: items.map((x) => x.it) }, best: items[0].r };
      })
      .sort((a, b) => byRelevance(a.best, b.best))
      .map((x) => x.g);
  // Beyond (decision 0076): last, each album once, none the library or what Cratarr knows already has, by record or release
  // group, never by name (C57, lib/search/beyondRows).
  const known = knownOf([...server(LIBRARY), ...server(ELSEWHERE)].flatMap((g) => g.items.map((it) => it.subject)));
  const b = globalSearch.beyond?.q === q ? globalSearch.beyond.albums : [];
  const artists = globalSearch.beyond?.q === q ? globalSearch.beyond.artists : [];
  const beyond: Found[] = beyondFound(b, known)
    .map((a) => ({
      kind: 'beyond',
      subject: beyondSubject(a),
      title: a.title,
      artist: a.artist,
      sub: [a.artist, a.year, a.sources.map((x) => (x === 'discogs' ? 'Discogs' : 'MusicBrainz')).join(' · ')].filter(Boolean).join(' · '),
      cover: a.cover,
      // A record beyond the library names no Bandcamp page (the server's BeyondAlbum has none).
      bandcamp: null,
      request: a.request ?? null,
      score: 0,
      // Found by a track on it (DSC-3): its line names the track.
      matched: a.track ? [{ on: 'track', text: a.track }] : [],
    }));
  const rest = [...ranked([...server(LIBRARY), ...here]), ...ranked(server(ELSEWHERE))];
  // Whole where its heading was opened, or where nothing else was found (0.19's fold: Find more music's rows at once, no button).
  const whole = globalSearch.beyondOpen || !rest.length;
  const beyondGroup: FoundGroup[] =
    beyond.length || (whole && artists.length)
      ? [{ kind: 'beyond', label: 'Beyond', items: whole ? beyond : beyond.slice(0, EACH), total: beyond.length, whole }]
      : [];
  return [...rest, ...beyondGroup];
}
/** Beyond's albums as asked (to open one: its record, else its references). */
export const beyondAlbum = (subject: string) => globalSearch.beyond?.albums.find((a) => beyondSubject(a) === subject) ?? null;

/** Whether the server has answered these words (else everywhere's count and its "nothing" wait). */
export const globalAsked = () => {
  const q = pageView.query.trim();
  // Words that may read as a crate: answered once read, so what the whole line alone finds (often nothing: "Trance 90s")
  // is never said first (the one loading rule).
  return globalSearch.found?.q === q && !readingPending(q);
};
/** Why the server failed for these words, if it did. */
export const globalFailed = () => (globalSearch.failed?.q === pageView.query.trim() ? globalSearch.failed.error : null);
/** The words asked again after a failure: the wait till the answer, not the failure. */
export const searchAgain = () => ((globalSearch.failed = null), globalSearch.again++);
