import { route, withQuery, type Query, type Route } from './route';
import type { ExcludedArtist } from '../generated/ExcludedArtist';
import type { Answer } from '../generated/Answer';
import type { Permissions } from '../generated/Permissions';
import type { WorkView } from '../generated/WorkView';
import type { TrackFile } from '../generated/TrackFile';
import type { WordSource } from '../generated/WordSource';
import type { FollowLeader } from '../generated/FollowLeader';
import type { Follower } from '../generated/Follower';
import type { QueueRequest } from '../generated/QueueRequest';
import type { QueueRequestAnswer } from '../generated/QueueRequestAnswer';
import type { Following } from '../generated/Following';
import type { PlayersAnswer } from '../generated/PlayersAnswer';
import type { KeepPreview } from '../generated/KeepPreview';
import type { KeepResult } from '../generated/KeepResult';
import type { DeleteResult } from '../generated/DeleteResult';
import type { MoveTo } from '../generated/MoveTo';
import type { ReplacePreview } from '../generated/ReplacePreview';
import type { ReplaceBody } from '../generated/ReplaceBody';
import type { AlbumCovers } from '../generated/AlbumCovers';
import type { AboutAnswer } from '../generated/AboutAnswer';
import type { AccountDevice } from '../generated/AccountDevice';
import type { ApiKey } from '../generated/ApiKey';
import type { HomeAssistantAnswer } from '../generated/HomeAssistantAnswer';
import type { KeysAnswer } from '../generated/KeysAnswer';
import type { NewKeyAnswer } from '../generated/NewKeyAnswer';
import type { RestartAnswer } from '../generated/RestartAnswer';
import type { SignInRequired } from '../generated/SignInRequired';
import type { SubsonicAccounts } from '../generated/SubsonicAccounts';
import type { UsersAnswer } from '../generated/UsersAnswer';
import type { CatalogueStatus } from '../generated/CatalogueStatus';
import type { LibrarySetting } from '../generated/LibrarySetting';
import type { LidarrConfig } from '../generated/LidarrConfig';
import type { LidarrView } from '../generated/LidarrView';
import type { NamingView } from '../generated/NamingView';
import type { SettingsView } from '../generated/SettingsView';
import type { SourceConfig } from '../generated/SourceConfig';
import type { SourceView } from '../generated/SourceView';
import type { StatusView } from '../generated/StatusView';
import type { TagRules } from '../generated/TagRules';
import type { CatalogueKind } from '../generated/CatalogueKind';
import type { FileFacts } from '../generated/FileFacts';
import type { FolderListing } from '../generated/FolderListing';
import type { FolderStatus } from '../generated/FolderStatus';
import type { LogLevels } from '../generated/LogLevels';
import type { LogQuery } from '../generated/LogQuery';
import type { LogRows } from '../generated/LogRows';
import type { PlayOnSettings } from '../generated/PlayOnSettings';
import type { PlayOnSettingsView } from '../generated/PlayOnSettingsView';
import type { WordAliases } from '../generated/WordAliases';
import type { WordsCatalogue } from '../generated/WordsCatalogue';
import type { WordsOfKind } from '../generated/WordsOfKind';
import type { HealthReport } from '../generated/HealthReport';
import type { ImportNow } from '../generated/ImportNow';
import type { ImportRequest } from '../generated/ImportRequest';
import type { ImportSources } from '../generated/ImportSources';
import type { ImportStarted } from '../generated/ImportStarted';
import type { ImportUndoneAnswer } from '../generated/ImportUndoneAnswer';
import type { LastFmWhat } from '../generated/LastFmWhat';
import type { RecordHealth } from '../generated/RecordHealth';
import type { LibrariesView } from '../generated/LibrariesView';
import type { TrackWords } from '../generated/TrackWords';
import type { Axis } from '../generated/Axis';
import type { CrateDef } from '../generated/CrateDef';
import type { CrateName } from '../generated/CrateName';
import type { Trait } from '../generated/Trait';
import type { CrateArtists } from '../generated/CrateArtists';
import type { CrateEntity } from '../generated/CrateEntity';
import type { CrateFit } from '../generated/CrateFit';
import type { PlaylistRow } from '../generated/PlaylistRow';
import type { FilterList } from '../generated/FilterList';
import type { ListBlocked } from '../generated/ListBlocked';
import type { ListProfileData } from '../generated/ListProfileData';
import type { ListReason } from '../generated/ListReason';
import type { Picked } from '../generated/Picked';
import type { LabelOuted } from '../generated/LabelOuted';
import type { Excluding } from '../generated/Excluding';
import type { FitSummary } from '../generated/FitSummary';
import type { Repair } from '../generated/Repair';
import type { Repairs } from '../generated/Repairs';
import type { ExportRequest } from '../generated/ExportRequest';
import type { ExportPreview } from '../generated/ExportPreview';
import type { Alike } from '../generated/Alike';
import type { FileRecord } from '../generated/FileRecord';
import type { FilePlan } from '../generated/FilePlan';
import type { FileChosen } from '../generated/FileChosen';
import type { FileRun } from '../generated/FileRun';
import type { FileProblem } from '../generated/FileProblem';
import type { DirectorySettings } from '../generated/DirectorySettings';
import type { DiscogsSetting } from '../generated/DiscogsSetting';
import type { SlskdSetting } from '../generated/SlskdSetting';
import type { AcoustidSetting } from '../generated/AcoustidSetting';
import type { MusicBrainzStatus } from '../generated/MusicBrainzStatus';
import type { IntakeCard } from '../generated/IntakeCard';
import type { ReferenceSource } from '../generated/ReferenceSource';
import type { References } from '../generated/References';
import type { AlbumsSource } from '../generated/AlbumsSource';
import type { AlbumsView } from '../generated/AlbumsView';
import type { TrackVersions } from '../generated/TrackVersions';
import type { AlbumUse } from '../generated/AlbumUse';
import type { HeardEvent } from '../generated/HeardEvent';
import type { FoundTrack } from '../generated/FoundTrack';
import type { AlbumDiscogs } from '../generated/AlbumDiscogs';
import type { ArtistDiscogs } from '../generated/ArtistDiscogs';
import type { DiscoverView } from '../generated/DiscoverView';
import type { RequestsView } from '../generated/RequestsView';
import type { Watching } from '../generated/Watching';
import type { RequestStory } from '../generated/RequestStory';
import type { SeveralRecord } from '../generated/SeveralRecord';
import type { ImportedFrom } from '../generated/ImportedFrom';
import type { SearchKind } from '../generated/SearchKind';
import type { SearchAnswer } from '../generated/SearchAnswer';
import type { BeyondFound } from '../generated/BeyondFound';
import type { Job } from '../generated/Job';
import type { Listening } from '../generated/Listening';
import type { TasteProfile } from '../generated/TasteProfile';
import type { Insights } from '../generated/Insights';
import type { GroupVisuals } from '../generated/GroupVisuals';
import type { VisualsSnapshot } from '../generated/VisualsSnapshot';
import type { SpotifyState } from '../generated/SpotifyState';
import type { SpotifyTrack } from '../generated/SpotifyTrack';
import type { SpotifyPlaylist } from '../generated/SpotifyPlaylist';
import { loopHeld } from './loopGuard';
import type { PlaylistRowsAnswer } from '../generated/PlaylistRowsAnswer';
import type { FavoriteTracksAnswer } from '../generated/FavoriteTracksAnswer';
import type { TrackPlayedAnswer } from '../generated/TrackPlayedAnswer';
import type { UndoReply } from '../generated/UndoReply';
import type { DiscoverArtistAlbumsAnswer } from '../generated/DiscoverArtistAlbumsAnswer';
import type { MarkClassicalAnswer } from '../generated/MarkClassicalAnswer';
import type { ClassicalMark } from '../generated/ClassicalMark';
import type { QueueLane } from '../generated/QueueLane';
import { lookAgainAfter } from './pollEvery';
import type { ErrorBody } from '../generated/ErrorBody';
import type { SubjectEntity } from '../generated/SubjectEntity';
import type { TrackProperties } from '../generated/TrackProperties';
import type { TrackShown } from '../generated/TrackShown';
import type { PlaylistProperties } from '../generated/PlaylistProperties';
import { accountKey, signOutOwed } from './account';
import { track } from './progress.svelte';
import { keepAndTry, later as outbox, laterKey } from './later.svelte';
import { heartKey, heartsWaiting, outcomeOf, type Outcome } from './outbox';
import { asksSignIn, notReached, reached, refused, refusedFor, sayHeld, toSignIn, unreached, keptAnswer } from './reach.svelte';
import { deviceCrateRows, deviceCrateTempo, devicePlaylistRows, devicePlaylists } from './deviceAnswers.svelte';
import { cratarrBusy } from './waiting.svelte';
import { deviceArtist, deviceRecord, readsNow } from './deviceIndex.svelte';
import type { Changes } from './changeLog';
import { artistAsk } from './artistIds';
import { serverSaid, shown } from './pageLog';
import { Said } from './said';
import { named } from './letGo';

/** What a page says while Cratarr is out of reach (lib/core/reach.svelte.ts). */
export const UNREACHED = 'Cannot reach the Cratarr server';
/** Out of reach, and none of what was asked for is on this device (lib/away's pick). */
export const NOT_HERE = 'Not on this device';
/** A playlist (the server's PlaylistView): whose it is, whether it is shared and whether it is the account's own (decision
 *  0051) are optional here alone, as a Jellyfin's or a Subsonic server's playlists (lib/serverMode) say none of them and
 *  the device's copy only `mine`; Cratarr always sends all three. */
import type { PlaylistView } from '../generated/PlaylistView';
export type Playlist = Omit<PlaylistView, 'owner' | 'shared' | 'mine'> & Partial<Pick<PlaylistView, 'owner' | 'shared' | 'mine'>>;

/** A playlist's sync: "shared" (with everyone), or its copy in an account. */
import type { SyncLink } from '../generated/SyncLink';
export type { SyncLink as Link };


/** What plays (the server's state answer, PlayingState): the track playing (NowPlayingView), what comes next (UpcomingView)
 *  and how far it is (Progress). The page's own player builds them too, and adds what only it knows: the copy it streams
 *  (`from`, its queue's Play from) and each next track's lane (`next`: added by hand, ahead of the album or playlist,
 *  decision 0033; `radio`: Radio's inserts; `autoplay`: Autoplay's, after everything, decision 0036). */
import type { PlayingState } from '../generated/PlayingState';
import type { NowPlayingView } from '../generated/NowPlayingView';
import type { UpcomingView } from '../generated/UpcomingView';
import type { Progress } from '../generated/Progress';
export type { Progress };
export type Upcoming = UpcomingView & { lane?: QueueLane };
export type NowPlaying = Omit<NowPlayingView, 'upcoming'> & { from?: string; upcoming: Upcoming[] };
export type State = Omit<PlayingState, 'now_playing' | 'playlists'> & { now_playing: NowPlaying | null; playlists: Playlist[] };

/** The server's answer refused, in its words (lib/core/said). `generic`: no words from the server, only its status; callers say
 *  what failed instead (lib/core/said's errorWords). `status`: the server's answer, where it gave one (a caller that tells a 404
 *  from a 409 reads it). `superseded`: a newer ask from the same place took its place (FB4: the server's `superseded`). */
export class ApiError extends Said {
  readonly status?: number;
  readonly superseded: boolean;
  /** The answer said when to ask again (Retry-After): a step at work there (the outbox's `again`). */
  readonly retryAfter: boolean;
  constructor(message: string, generic = false, status?: number, superseded = false, retryAfter = false) {
    super(message, generic);
    this.status = status;
    this.superseded = superseded;
    this.retryAfter = retryAfter;
  }
}
/** It failed for no other reason than that Cratarr did not answer. */
export const notAnswered = (e: unknown) => e instanceof ApiError && e.message === UNREACHED;
/** A request the user is waiting for: counted for the progress bar (lib/core/progress.svelte.ts). */
export function request<T>(path: Route, init?: RequestInit): Promise<T> {
  return track(fetchJson<T>(path, init));
}

/** A request in the background (polling, checks while typing): no progress bar, and a hard limit (`watch.mostMs`). */
export function quietly<T>(path: Route, init?: RequestInit): Promise<T> {
  // Not while a refusal holds them back (lib/reach): each would be one more knock on a ban. Why, said in the console once a hold
  // (RC01: the desktop shell's log keeps it).
  if (refusedFor() > 0) {
    sayHeld();
    return Promise.reject(new ApiError(UNREACHED));
  }
  return fetchJson<T>(path, init, true);
}

/** A request that has waited `afterMs` for its answer's start asks whether Cratarr answers at all (its health, within `probeMs`):
 *  a network that drops what is sent never fails a request, it only never answers (0.16.0 on the tablet, 2026-11-08: the app
 *  opened with Cratarr out of reach and Home loaded for good; in the app no service worker gives up for it). An answer: Cratarr
 *  is there and busy, and it waits on, asking again each `afterMs`. A refused connection, a network error or the proxy's bare
 *  status: Cratarr is out of reach, the request is let go and the page goes on as away.
 *  RC01 (production, 2026-11-18: Fetch said it could not reach Cratarr while it answered in 1.5 to 5.6 s; 0.16.2's desktop app
 *  after a sleep: "unreachable" for hours, a request on a connection dead since the sleep waiting for ever while the health
 *  check answered on a new one):
 *  - a health check with no answer within `probeMs` proves nothing, as a busy Cratarr's can take that long too: it is asked
 *    again, and only a request that heard nothing for `silentMs` is let go as out of reach (the silent network's wait, bounded);
 *  - a background request (`quietly`: polls, checks) has a hard limit, `mostMs`, even while Cratarr answers: let go then as
 *    busy, not away (`TooLong`), so no poll that waits for it waits for ever. */
export const watch = { afterMs: 5_000, probeMs: 4_000, silentMs: 15_000, mostMs: 60_000 };
/** How a look for Cratarr fared: it answered; it is not there; or no answer within `probeMs`, which says nothing either way. */
type Look = 'there' | 'away' | 'slow';
let probing: Promise<Look> | null = null;
/** Whether Cratarr answers now: one health check at a time, however many requests wait. */
function answers(): Promise<Look> {
  probing ??= fetch(route('/api/health'), { cache: 'no-store', signal: AbortSignal.timeout(watch.probeMs) })
    .then(
      (r): Look => (notReached(r.status) ? 'away' : 'there'),
      (e): Look => ((e as { name?: string } | null)?.name === 'TimeoutError' ? 'slow' : 'away'),
    )
    .finally(() => (probing = null));
  return probing;
}
/** A background request let go at its hard limit with Cratarr there: busy, not away (RC01). */
export class TooLong extends Error {}
/** What such a request fails with: no words of its own (its caller says what failed), and never "out of reach". */
export const TOO_LONG = 'Cratarr took too long to answer';
/** It failed only because Cratarr, there and busy, took longer than a background request waits (RC01). */
export const tookTooLong = (e: unknown) => e instanceof ApiError && e.message === TOO_LONG;
/** `fetch`, let go where Cratarr turns out not to answer while it waits (`watch`); a background one at its hard limit too. */
function watched(path: string, init?: RequestInit, background = false): Promise<Response> {
  const gone = new AbortController();
  const signal = init?.signal ? AbortSignal.any([init.signal, gone.signal]) : gone.signal;
  return new Promise<Response>((resolve, reject) => {
    let done = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let most: ReturnType<typeof setTimeout> | undefined;
    /** Counted among those waiting on a busy Cratarr (lib/waiting), from its first look that found it there till it ends. */
    let busy = false;
    /** When Cratarr was last heard from: the request's start, then each look it answered. */
    let heard = Date.now();
    const settle = () => {
      done = true;
      clearTimeout(timer);
      clearTimeout(most);
      if (busy) cratarrBusy.asks--;
      busy = false;
    };
    const letGo = (why: Error) => {
      if (done) return;
      settle();
      gone.abort();
      reject(why);
    };
    const look = () => {
      timer = setTimeout(() => {
        void answers().then((was) => {
          if (done) return;
          if (was === 'there') {
            heard = Date.now();
            if (!busy) cratarrBusy.asks++;
            busy = true;
            return look();
          }
          if (was === 'away' || Date.now() - heard >= watch.silentMs) return letGo(new TypeError('Cratarr does not answer'));
          look();
        });
      }, watch.afterMs);
    };
    look();
    if (background) most = setTimeout(() => letGo(busy ? new TooLong(path) : new TypeError('Cratarr does not answer')), watch.mostMs);
    fetch(path, named({ ...init, signal })).then(
      (r) => {
        if (done) return;
        settle();
        resolve(r);
      },
      (e) => {
        if (done) return;
        settle();
        reject(e);
      },
    );
  });
}

/** An answer that what it is worked out from is being prepared (SCENARIOS-S3.1: the crate facts not built yet, a fresh server's first
 *  moments): no failure, nothing to show yet. */
const isPreparing = (v: unknown): boolean => {
  if (!v || typeof v !== 'object') return false;
  const o = v as Record<string, unknown>;
  return o.preparing === true && Object.keys(o).length === 1;
};

/** Waits `ms`, or until `signal` aborts (then rejects as the abort, so a view's newer ask never has an older one asking behind it). */
function waitOrAbort(ms: number, signal?: AbortSignal | null): Promise<void> {
  return new Promise((resolve, reject) => {
    const aborted = () => reject(signal?.reason instanceof DOMException ? signal.reason : new DOMException('Aborted', 'AbortError'));
    if (signal?.aborted) return aborted();
    const t = setTimeout(() => {
      signal?.removeEventListener('abort', stop);
      resolve();
    }, ms);
    const stop = () => {
      clearTimeout(t);
      aborted();
    };
    signal?.addEventListener('abort', stop, { once: true });
  });
}

/** `fetchOnce`, asked again while the answer says it is being prepared (SCENARIOS-S3.1), on a record's look-again backoff: the caller's
 *  promise stays pending, so every view keeps its own loader and needs no word of it. Its caller's abort ends the wait at once. */
async function fetchJson<T>(path: string, init?: RequestInit, background = false): Promise<T> {
  for (let n = 0; ; n++) {
    const answer = await fetchOnce<T>(path, init, background);
    if (!isPreparing(answer)) return answer;
    await waitOrAbort(lookAgainAfter(n), init?.signal);
  }
}

/** A background request let go at its hard limit, told to the server's log as the page's other shown errors are (#6, SCENARIOS-LOG
 *  LOG.2): the words shown, the method and the address it waited for (its query left out: what was asked for is no part of a
 *  line), and how long it waited. */
function gaveUp(path: string, init?: RequestInit) {
  const address = path.split(/[?#]/)[0];
  shown(`${TOO_LONG} (${init?.method ?? 'GET'} ${address}, ${watch.mostMs / 1000} s)`, 'Background request');
}

async function fetchOnce<T>(path: string, init?: RequestInit, background = false): Promise<T> {
  if (loopHeld(path, init)) throw new ApiError('Asked too often', true);
  // A sign-out owed (lib/core/account): nothing is asked under a session that is over, what one taps either.
  if (signOutOwed()) {
    unreached();
    throw new ApiError(UNREACHED);
  }
  let res: Response;
  try {
    res = await watched(path, init, background);
  } catch (e) {
    // Aborted by whoever asked (a view's newer ask, SCENARIOS-0181.10): no failure, and no sign Cratarr is out of reach.
    if (init?.signal?.aborted) throw init.signal.reason instanceof DOMException ? init.signal.reason : new DOMException('Aborted', 'AbortError');
    // Let go at its hard limit with Cratarr there: busy, not away (RC01); its caller says what failed. No answer of the server's
    // says it: told to its log here (#6).
    if (e instanceof TooLong) {
      gaveUp(path, init);
      throw new ApiError(TOO_LONG, true);
    }
    unreached();
    throw new ApiError(UNREACHED);
  }
  if (asksSignIn(res)) {
    toSignIn();
    throw new ApiError(UNREACHED);
  }
  if (!res.ok) {
    let message: string | null = null;
    let newer = false;
    try {
      // A refusal's one body (the server's ErrorBody); partial, as a proxy in between may answer something else.
      const body: Partial<ErrorBody> = await res.json();
      if (typeof body.error === 'string') message = body.error;
      newer = body.superseded === true;
    } catch {
      /* no words from the server */
    }
    if (!message && (res.status === 403 || res.status === 401)) refused();
    if (!message && notReached(res.status)) {
      unreached();
      throw new ApiError(UNREACHED);
    }
    reached();
    // Its words are its log line's (LOG.1): a page showing them sends nothing of its own (lib/core/pageLog). A superseded ask is no
    // failure, and nothing shows it.
    if (message && !newer) serverSaid(message);
    const again = res.headers.has('Retry-After');
    throw message ? new ApiError(message, false, res.status, newer, again) : new ApiError(`Server returned ${res.status}`, true, res.status, false, again);
  }
  // Its last copy, the server out of reach (public/sw.js): shown, and said to be offline. The album list's copy shown at once says
  // nothing either way: taken for an answer, it would undo every look that found Cratarr gone.
  if (res.headers.get('X-Cratarr-Kept')) keptAnswer();
  else if (!res.headers.get('X-Cratarr-Copy')) reached();
  if (res.status === 204) return undefined as T;
  return res.json() as Promise<T>;
}

/** The one door for what a page reads (docs/explanation/architecture.md: Reads): from Cratarr, or from this device once lib/deviceIndex says so,
 *  and no page asks which. `fromDevice` answers null where the device has nothing to say: the read then goes where any other
 *  read goes, to a last copy or the one out of reach line. */
export async function read<T>(fromServer: () => Promise<T>, fromDevice: () => Promise<T | null>): Promise<T> {
  if (readsNow().from === 'device') {
    const here = await fromDevice().catch(() => null);
    if (here !== null) return here;
  }
  return fromServer();
}

/** What a change's failed first try means, by the rule its resend is judged by (lib/core/outbox's `outcomeOf`): not
 *  answered, it waits; an answer is judged by its status, a refusal in Cratarr's words (its message) as Cratarr's own. A
 *  failure with no answer at all (held here, too long) is let go, as before. */
function judged(e: unknown): Outcome {
  if (notAnswered(e)) return 'wait';
  if (!(e instanceof ApiError) || e.status === undefined) return 'refused';
  return outcomeOf(e.status, e.retryAfter, notReached, !e.generic);
}

/** A change through the outbox (lib/later, decision 0085 step 3): kept on this device first, then tried with its op id
 *  and its time; not reached, it waits in order and is sent when Cratarr answers again, `answer` standing for Cratarr's
 *  meanwhile. While others wait, it waits behind them. */
export async function later<T>(path: Route, init: RequestInit, answer: () => T): Promise<T> {
  const type = new Headers(init.headers).get('Content-Type');
  const op = { key: laterKey(), method: init.method ?? 'POST', path, body: typeof init.body === 'string' ? init.body : null, type, at: Date.now() };
  const r = await keepAndTry(
    op,
    (headers) => fetchJson<T>(path, { ...init, headers }),
    judged,
  );
  return r ? r.value : answer();
}
export const laterJson = <T>(path: Route, body: unknown, answer: () => T, method = 'POST') =>
  later<T>(path, { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }, answer);

/** `source`: follow that source; absent: whichever started playing most recently. */
export const follow = (source?: string): Query => (source ? `?source=${encodeURIComponent(source)}` : '');

export const getState = (source?: string) => quietly<State>(withQuery(route('/api/state'), follow(source)));

// Cratarr's players' messages (Play On, decision 0031), as the server's own types say them (0.10: one protocol,
// generated from the Rust by ts-rs into lib/generated): a track as they hold it, a player's view, a device's audio
// output, a queue in its list and its link (decision 0045); what can be asked of one and what one reports.
import type { TrackInfo } from '../generated/TrackInfo';
import type { CrateStats } from '../generated/CrateStats';
import type { NotArtist } from '../generated/NotArtist';
import type { WorkRecording } from '../generated/WorkRecording';
import type { PhotoCredit } from '../generated/PhotoCredit';
import type { RequestMark } from '../generated/RequestMark';
import type { WordKind } from '../generated/WordKind';
import type { WordOf } from '../generated/WordOf';
export type { TrackInfo, CrateStats, ExcludedArtist, NotArtist, Answer, Permissions, WorkRecording, WorkView, TrackFile, PhotoCredit, RequestMark, WordKind, WordSource, WordOf };
import type { LeaderPlayer } from '../generated/LeaderPlayer';
import type { Asker } from '../generated/Asker';
import type { QueueRequestState } from '../generated/QueueRequestState';
export type { FollowLeader, LeaderPlayer, Follower, Asker, QueueRequest, QueueRequestState, QueueRequestAnswer, Following, PlayersAnswer };
import type { KeepRefused } from '../generated/KeepRefused';
import type { ReplaceRefused } from '../generated/ReplaceRefused';
import type { ReplaceCovers } from '../generated/ReplaceCovers';
import type { TagDiff } from '../generated/TagDiff';
import type { CoverCandidate } from '../generated/CoverCandidate';
import type { CoverCurrent } from '../generated/CoverCurrent';
export type { KeepPreview, KeepRefused, KeepResult, DeleteResult, MoveTo, ReplacePreview, ReplaceRefused, ReplaceCovers, TagDiff, ReplaceBody, AlbumCovers, CoverCandidate, CoverCurrent };
export type { QueueTrack } from '../generated/QueueTrack';
export type { PlayOnPlayer } from '../generated/PlayOnPlayer';
export type { AudioOutput } from '../generated/AudioOutput';
export type { QueueItem } from '../generated/QueueItem';
import type { AccountSession } from '../generated/AccountSession';
import type { AccountView } from '../generated/AccountView';
import type { OwnSettingsAnswer } from '../generated/OwnSettingsAnswer';
import type { OwnSettingsSaved } from '../generated/OwnSettingsSaved';
import type { Preference } from '../generated/Preference';
import type { PreferencesView } from '../generated/PreferencesView';
import type { Weather } from '../generated/Weather';
export type { AboutAnswer, AccountDevice, AccountSession, AccountView, ApiKey, HomeAssistantAnswer, KeysAnswer, NewKeyAnswer, OwnSettingsAnswer, OwnSettingsSaved, Preference, PreferencesView, RestartAnswer, SignInRequired, SubsonicAccounts, UsersAnswer, Weather };
import type { CatalogueFolder } from '../generated/CatalogueFolder';
import type { CatalogueProgress } from '../generated/CatalogueProgress';
import type { Choice } from '../generated/Choice';
import type { EffectivePolicy } from '../generated/EffectivePolicy';
import type { Field } from '../generated/Field';
import type { FieldKind } from '../generated/FieldKind';
import type { FixedSettings } from '../generated/FixedSettings';
import type { Issue } from '../generated/Issue';
import type { IssueAbout } from '../generated/IssueAbout';
import type { IssueLevel } from '../generated/IssueLevel';
import type { KindView } from '../generated/KindView';
import type { LibraryKind } from '../generated/LibraryKind';
import type { NamingShare } from '../generated/NamingShare';
import type { PlacedLibrary } from '../generated/PlacedLibrary';
import type { Quality } from '../generated/Quality';
import type { SettingsOrigin } from '../generated/SettingsOrigin';
import type { SourceStatus } from '../generated/SourceStatus';
import type { SourceTab } from '../generated/SourceTab';
import type { TagAlias } from '../generated/TagAlias';
import type { TagEncoding } from '../generated/TagEncoding';
export type { CatalogueFolder, CatalogueProgress, CatalogueStatus, Choice, EffectivePolicy, Field, FieldKind, FixedSettings, Issue, IssueAbout, IssueLevel, KindView, LibraryKind, LibrarySetting, LidarrConfig, LidarrView, NamingShare, NamingView, PlacedLibrary, Quality, SettingsOrigin, SettingsView, SourceConfig, SourceStatus, SourceTab, SourceView, StatusView, TagAlias, TagEncoding, TagRules };
import type { FolderEntry } from '../generated/FolderEntry';
import type { KodiConfig } from '../generated/KodiConfig';
import type { KodiView } from '../generated/KodiView';
import type { LogRow } from '../generated/LogRow';
import type { SourceSwitch } from '../generated/SourceSwitch';
export type { CatalogueKind, FileFacts, FolderEntry, FolderListing, FolderStatus, KodiConfig, KodiView, LogLevels, LogQuery, LogRow, LogRows, PlayOnSettings, PlayOnSettingsView, SourceSwitch, WordAliases, WordsCatalogue, WordsOfKind };
import type { HealthFinding } from '../generated/HealthFinding';
import type { HealthItem } from '../generated/HealthItem';
import type { HealthOpen } from '../generated/HealthOpen';
import type { ImportChoices } from '../generated/ImportChoices';
import type { ImportCounts } from '../generated/ImportCounts';
import type { ImportJob } from '../generated/ImportJob';
import type { ImportSource } from '../generated/ImportSource';
import type { ImportStep } from '../generated/ImportStep';
import type { ImportUndone } from '../generated/ImportUndone';
import type { ImportWhat } from '../generated/ImportWhat';
import type { RecordFinding } from '../generated/RecordFinding';
export type { HealthFinding, HealthItem, HealthOpen, HealthReport, ImportChoices, ImportCounts, ImportJob, ImportNow, ImportRequest, ImportSource, ImportSources, ImportStarted, ImportStep, ImportUndone, ImportUndoneAnswer, ImportWhat, LastFmWhat, RecordFinding, RecordHealth };
import type { LibrariesOf } from '../generated/LibrariesOf';
import type { LibraryListed } from '../generated/LibraryListed';
import type { ServerLibraryListed } from '../generated/ServerLibraryListed';
export type { LibrariesOf, LibrariesView, LibraryListed, ServerLibraryListed };
export type { TrackWords };
import type { AxisKind } from '../generated/AxisKind';
import type { Condition } from '../generated/Condition';
import type { CrateAvoid } from '../generated/CrateAvoid';
import type { CrateDefinition } from '../generated/CrateDefinition';
import type { CrateNameKind } from '../generated/CrateNameKind';
import type { CrateValue } from '../generated/CrateValue';
import type { LikeMode } from '../generated/LikeMode';
import type { MomentTarget } from '../generated/MomentTarget';
import type { Quantifier } from '../generated/Quantifier';
export type { Axis, AxisKind, Condition, CrateAvoid, CrateDef, CrateDefinition, CrateName, CrateNameKind, CrateValue, LikeMode, MomentTarget, Quantifier, Trait };
import type { CrateFavourites } from '../generated/CrateFavourites';
import type { CrateFitTrait } from '../generated/CrateFitTrait';
import type { CrateView } from '../generated/CrateView';
export type { CrateArtists, CrateEntity, CrateFavourites, CrateFit, CrateFitTrait };
export type { CrateView as Crate };
import type { CratePage } from '../generated/CratePage';
export type { PlaylistRow };
import type { ListBlockCause } from '../generated/ListBlockCause';
import type { ListBlockGroup } from '../generated/ListBlockGroup';
import type { ListProfileMood } from '../generated/ListProfileMood';
import type { ListProfileNumber } from '../generated/ListProfileNumber';
import type { ListReasonKind } from '../generated/ListReasonKind';
import type { PlaylistStats } from '../generated/PlaylistStats';
export type { FilterList, ListBlockCause, ListBlockGroup, ListBlocked, ListProfileData, ListProfileMood, ListProfileNumber, ListReason, ListReasonKind, PlaylistStats };
export type { PlayerLink } from '../generated/PlayerLink';
export type { PlayerCommand } from '../generated/PlayerCommand';
export type { PlayerReport } from '../generated/PlayerReport';
import type { ArtistPicture } from '../generated/ArtistPicture';

/** A track's ReplayGain (decision 0035, the server's GainView): gains in dB, peaks linear, what is not known left out; and
 *  the dB the player turns it down by, track- or album-wise (null where its gain is not known: the device's choice). */
import type { GainView } from '../generated/GainView';
export type { GainView as TrackGain };
// Following and queue requests (0.10; the owner, 2026-10-30: "This is a queue matter"): another user's playing,
// listened along to on one's own player, its leader asked for tracks, who accepts or declines each (some people at
// once); and a guest's, on the home network (lib/guest).
export const json = (method: string, body?: unknown): RequestInit => ({ method, headers: { 'Content-Type': 'application/json' }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) });
/** A playlist's Play bar's ways (the server's PlayHow but now): play in file order, shuffle, next after the current track,
 *  last at the end of the queue. */
export type PlayMode = Exclude<PlayHow, 'now'>;


import type { PlayerCommandAnswer } from '../generated/PlayerCommandAnswer';
// What plays is the server's choice (server/src/app/play.rs): any collection, played, shuffled, put next or queued, at
// most 500 of its tracks, picked from all of it (the owner, 2026-10-23: a big crate's Shuffle played the same few, its
// panel's first page). lib/playing/play.svelte.ts plays them where the output is.
/** `without` (a crate's, an artist's): the libraries switched off (the owner, 2026-11-02: "Only what's switched on";
 *  New for you and Grave digging every library whatever it says). */
import type { Collection } from '../generated/Collection';
export type { Collection };
/** How a play is asked (the rules crate's How): play in its order, shuffle, next after the playing track, last at the end of
 *  the queue, or now: one track at once, the rest of the queue kept. */
import type { PlayHow } from '../generated/PlayHow';
export type { PlayHow };
/** A crate with its two toggles as the page shows them (a tap may be on its way); else as saved. `without`: the
 *  libraries switched off (CrateLook). */
export type { Collection as Picking };
export type { Picked };
/** A crate (decision 0024, Crate: the server's CrateView): a permanent one or one's own; `favourites`, its toggle's setting;
 *  `counts`, its size with each setting (null: the favourites are not known). */

/** A crate's definition (the rules crate's): its conditions, each an axis, what it is tested against (CrateValue), negated
 *  or not, muted or not, of any or all of an item's tracks; CrateDef, as its editor reads it, with the artists it leaves out
 *  by hand (decision 0083) and the names of the ids its conditions hold (decision 0088); an Axis, as the builder draws it. */
/** The libraries a crate leaves out (decision 0024, amended 2026-10-23: a crate draws from every library switched
 *  on): `source/library` keys, as the page's library switches keep them (prefs.hiddenLibraries). None, or left out:
 *  every library. */
/** `filter`: the filter on a crate (decision 0061), conditions besides its own (its rows, tempo spread, Play).
 *  `order`, `down`: the order its list shows (decision 0060), applied on the server before the rows are paged (and
 *  by Play); a value a row does not have comes first, last turned round; equals keep the crate's own order. */
export type CrateLook = { without?: string[]; filter?: Condition[]; order?: CrateOrder; down?: boolean; records?: RecordsAsked };
/** A crate asked as records (0.18.5, the owner 2026-12-02: "Server groups records"): in its tracks' order (`crate`) or by a field;
 *  `down` turns the records round, its tracks come in `order` as it is, and a page's offset and limit count records. */
import type { RecordsAsked } from '../generated/RecordsAsked';
export type { RecordsAsked };
/** A crate's list's orders: Best match (by fit to the asking account's taste, decision 0094; what a crate opens on,
 *  asked for or not), its own where it has one (lib/crates/crateRecords ownOrderOf), or by a field. */
export type CrateOrder = 'own' | 'title' | 'artist' | 'albumArtist' | 'album' | 'year' | 'track' | 'length' | 'tempo' | 'plays' | 'lastPlayed' | 'added' | 'bestMatch';
/** `?source=…&without=…&filter=…&order=…&down=true` (each key once; the filter as JSON). */
export function crateQuery(q: URLSearchParams, source?: string, look: CrateLook = {}): Query {
  if (source) q.set('source', source);
  for (const k of look.without ?? []) q.append('without', k);
  if (look.filter?.length) q.set('filter', JSON.stringify(look.filter));
  if (look.order) q.set('order', look.order);
  if (look.down) q.set('down', 'true');
  if (look.records) q.set('records', look.records);
  const t = q.toString();
  return t ? `?${t}` : '';
}
/** A crate's tracks for Download…'s offline listening: the very list Sync keeps (SCENARIOS-DC1b CT2, T-DC1b-24), every one, as
 *  kept's tracks are. */
import type { OfflineTrack } from '../generated/OfflineTrack';
export type { OfflineTrack };
/** A track's entity, from a place (SCENARIOS-DC1b TK2): its sheet's actions and links as the server decides them for the viewer;
 *  a line's the same shape (TK8). Cratarr's own tracks only (DOMAIN-CORE §14). */
export type TrackEntity = SubjectEntity<TrackProperties, TrackShown>;
/** A playlist's entity (PK1): its name, owner and count, and its sheet as the server decides it. */
export type PlaylistEntity = SubjectEntity<PlaylistProperties, TrackShown>;
export type { LabelOuted };
/** Every change answers with its undo token (`undo`, decision 0026), for `withUndo`. */
export type Undo = { undo: string | null };
/** The builder's live preview: how many tracks unsaved conditions select, and the first of them. */
/** A crate's card's covers (0.13): a record's, by its first playable track. */
export type CrateCover = { track: string; album_id?: string | null };
/** What passes: `keys` of the items that do (an album's id, an artist's `source\0name`, a playlist's id, a track row's
 *  `entry`; empty for a crate, whose rows come filtered: CrateLook.filter), how many of how many, and the list's axes
 *  (values with `counts`, most common first; ranges' span) and tempo spread, over all its items. */
import type { Filtered } from '../generated/Filtered';
export type { Filtered };
export const filtering = new Map<string, Promise<Filtered>>();
/** This page's own mark, so a place is never another page's (two tabs, two devices of one account). */
const PAGE = Math.random().toString(36).slice(2, 10);
let places = 0;
/** A place of its own to ask the filter from (`filterList`'s `place`): taken once by what asks again and again (a list). */
export const askPlace = (what: string) => `${PAGE}/${what}/${++places}`;
/** The crate panel's favourites toggle (decision 0024, amended): all its tracks, only the favourites, or none. */
/** `favourites`, `favouriteAlbums`: the toggles' settings as the page shows them (a tap may be on its way); the saved
 *  ones without. */
export const crateRows = (
  id: string,
  offset: number,
  limit: number,
  source?: string,
  favourites?: CrateFavourites,
  favouriteAlbums?: CrateFavourites,
  look: CrateLook = {},
  /** What keeps each track out (decision 0095), the page's search one of the causes: its words, each line one `q`. */
  explain: { q: string[] } | null = null,
  /** A view's one ask (lib/viewAsks): aborted by its next one. */
  signal?: AbortSignal,
) => {
  const q = new URLSearchParams({ offset: String(offset), limit: String(limit) });
  if (favourites) q.set('favourites', favourites);
  if (favouriteAlbums) q.set('favourite_albums', favouriteAlbums);
  if (explain) {
    q.set('explain', '1');
    for (const w of explain.q) q.append('q', w);
  }
  return read(
    () => quietly<CratePage>(withQuery(route('/api/crates/{id}/rows', id), crateQuery(q, source, look)), { signal }),
    () => deviceCrateRows<CratePage>(id, offset, limit, source, favourites, favouriteAlbums, look),
  );
};
/** A crate's tempo spread (decision 0041): its tracks' 5-BPM bands, 60 to 180, counted on the server. */
import type { TempoBands } from '../generated/TempoBands';
export type { TempoBands };
export const crateTempo = (id: string, source?: string, favourites?: CrateFavourites, favouriteAlbums?: CrateFavourites, look: CrateLook = {}) => {
  const q = new URLSearchParams();
  if (favourites) q.set('favourites', favourites);
  if (favouriteAlbums) q.set('favourite_albums', favouriteAlbums);
  return read(
    () => quietly<TempoBands>(withQuery(route('/api/crates/{id}/tempo', id), crateQuery(q, source, look))),
    () => deviceCrateTempo(id, source, favourites, favouriteAlbums, look),
  );
};
export const playlistStats = () => quietly<Record<string, PlaylistStats>>(route('/api/playlists/stats'));
export type { Excluding };
export type { FitSummary };
/** An excluded album, as a crate's list shows it; no title for one the library no longer has. */
import type { ExcludedAlbum } from '../generated/ExcludedAlbum';
export type { ExcludedAlbum };
export const jumpTo = (id: string, source?: string) => post<PlayerCommandAnswer>(withQuery(route('/api/queue/jump'), follow(source)), { id });
/** Put the playing track in the playlist or take it out. Says the state wanted, so a retried request changes nothing more. */
export const setMember = (playlistId: string, member: boolean, source?: string) => {
  const q = new URLSearchParams({ member: String(member) });
  if (source) q.set('source', source);
  return quietly<State>(withQuery(route('/api/playlists/{id}/toggle', playlistId), `?${q}`), { method: 'POST' }); // shown at once
};

export type { Repair };
export type { Repairs };

export const post = <T>(path: Route, body: unknown) =>
  request<T>(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });


/** The one undo (decision 0026): an action's tokens, undone newest first; the redo's tokens come back (none for
 *  Incoming's, whose albums' titles come back instead). */
export const undo = (tokens: string[]) => post<UndoReply>(route('/api/undo'), { tokens });


/** What to export (decision 0007): playlists by name, with their tracks or not, the tracks in one folder or the
 *  library's, and the playlists as they are or combined into one of this name. */
import type { ExportChoice } from '../generated/ExportChoice';
export type { ExportChoice };
/** What Download… gives as files (decision 0058, lib/playlists/ExportStep): playlists by id, or a list of tracks with a name (an
 *  album, an artist's, a crate's, a selection, a queue). Never Bandcamp's previews (decision 0071): the server refuses
 *  them. */
import type { ExportWhat } from '../generated/ExportWhat';
export type { ExportWhat };
/** The files as they are; hi-res ones at CD quality (16-bit FLAC, 44.1 kHz); lossless ones as Opus, or as MP3 at 320
 *  kb/s or V0 (0.10; lossy ones always stay as they are). */
import type { ExportFormat } from '../generated/ExportFormat';
export type { ExportFormat };
/** One folder, or Artist/Album folders. */
import type { ExportLayout } from '../generated/ExportLayout';
export type { ExportLayout };
export type { ExportRequest };
export type { ExportPreview };
/** The download itself: a link, so the browser shows its progress and can cancel it. */
export function exportUrl(c: ExportChoice): string {
  const q = new URLSearchParams();
  for (const p of c.playlists) q.append('playlist', p);
  if (c.tracks) q.set('tracks', '1');
  if (c.tracks && c.flat) q.set('flat', '1');
  if (c.combine !== null) q.set('combine', c.combine);
  return withQuery(route('/api/export'), `?${q}`);
}

/** `signal`: a view's one ask (lib/viewAsks): aborted by its next one. */
export const playlistRows = (id: string, source?: string, signal?: AbortSignal) =>
  read(
    () => quietly<PlaylistRowsAnswer>(withQuery(route('/api/playlists/{id}/rows', id), source ? `?source=${encodeURIComponent(source)}` : ''), { signal }),
    () => devicePlaylistRows(id, source),
  );
/** The playlists as `/api/state` lists them, through the door (0.17): from this device while reads come from it. */
export const readPlaylists = (source?: string) => read(() => getState(source).then((s) => s.playlists), () => devicePlaylists(source));

/** What changed since `since` (decision 0087, lib/changes), of these kinds. */
/** `index`: where this device's index stands, for the log's word on the library (lib/deviceSync): a device with none asks none. */
export const getChanges = (since: number, kinds: readonly string[], index?: number | null) =>
  quietly<Changes>(
    withQuery(route('/api/changes'), `?${new URLSearchParams({ since: String(since), ...(typeof index === 'number' ? { kinds: [...kinds, 'index'].join(','), index: String(index) } : { kinds: kinds.join(',') }) })}`),
  );

export type { Alike };
import type { DeletePlaylistAnswer } from '../generated/DeletePlaylistAnswer';
export const deletePlaylist = (id: string) =>
  request<DeletePlaylistAnswer>(route('/api/playlists/{id}', id), { method: 'DELETE' });
export const linkPath = (id: string, target: string, extra: Record<string, string> = {}) =>
  withQuery(route('/api/playlists/{id}/link', id), `?${new URLSearchParams({ target, ...extra })}`);
// One way to change files (decision 0092; administrators'): a plan reviewed (what each record's files hold, what
// Cratarr holds, and from where), applied as a run; every run in one shape, also told live (`file_run`).
/** A field's change: its values as the files hold them and as Cratarr does ([] none); `track` where it differs by
 *  track (else the same in every file of the record). */
import type { FileField } from '../generated/FileField';
export type { FileField };
export type { FileRecord };
export type { FilePlan };
export type { FileChosen };
export type { FileRun };
/** A record's files against Cratarr (`done` of `of` files while writing; `written` for a day): the server's. */
import type { FilesState } from '../generated/FilesState';
export type { FilesState };
export const posting = (body: unknown): RequestInit => ({ method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
export type { FileProblem };

/** Whoever is signed in (decision 0051): their name (from the directory), whether they administer this server, what they
 *  may do, whether they have set a password for OpenSubsonic apps, their devices and sign-ins. */
export const getMe = () => quietly<AccountView>(route('/api/me'));
/** A preference kept on the account (decision 0101 point 14, lib/accountPrefs): its value, and when it was changed
 *  (epoch ms). */
/** The account's preferences, those the server holds. */
export const getPreferences = () => quietly<PreferencesView>(route('/api/me/preferences')).then((r) => r.values);
/** A preference as changed on this device at `changed`: the server keeps it if that is later than what it holds (per
 *  preference the latest change wins, the whole value; one ahead of its clock counts as now), and answers what it
 *  holds then. */
export const putPreference = (key: string, value: unknown, changed: number) =>
  quietly<Preference>(route('/api/me/preferences/{key}', key), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ value, changed }) });
/** What this server can do (0.11, lib/capabilities): the names of what it has configured and what its code supports. */
export const getCapabilities = () => quietly<import('../generated/Capabilities').Capabilities>(route('/api/capabilities'));
/** One's own settings (decision 0051), one object per account, as the pages and the app name its parts; `version`
 *  counts its saves (0: none kept yet). A save names the version it changed, and is refused (409) if another came first. */
export const getMySettings = () => quietly<OwnSettingsAnswer>(route('/api/me/settings'));
export const putMySettings = (base: number, settings: Record<string, unknown>) =>
  request<OwnSettingsSaved>(route('/api/me/settings'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ base, settings }) });
export const putJson = (url: Route, body: unknown) => request<void>(url, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
/** A directory (LDAP) asked first at sign-in (decision 0040): set by the operator in `ldap.json`, shown read-only. */
import type { DirectoryConfig } from '../generated/DirectoryConfig';
export type { DirectoryConfig };
export type { DirectorySettings };
export type { DiscogsSetting };
export type { SlskdSetting };
export type { AcoustidSetting };
export type { MusicBrainzStatus };
/** An album held twice or more (the server's duplicates): each copy's folder, its tracks with their plays and favourites, how
 *  each later copy compares with the first, and which to keep. */
import type { DuplicateAlbum } from '../generated/DuplicateAlbum';
import type { DuplicateTrack } from '../generated/DuplicateTrack';
import type { DuplicateComparison } from '../generated/DuplicateComparison';
import type { DuplicateGroup } from '../generated/DuplicateGroup';
export type { DuplicateAlbum as Album, DuplicateTrack as AlbumTrack, DuplicateComparison as Comparison, DuplicateGroup as AlbumGroup };

import type { AlbumDuplicatesAnswer } from '../generated/AlbumDuplicatesAnswer';
export const getAlbumDuplicates = () => request<AlbumDuplicatesAnswer>(route('/api/albums/duplicates'));
/** The intake card (0.14; the owner, 2026-11-02: Health's "Records waiting for you", checks on top, tracks under): a
 *  record waiting in an Incoming library of Cratarr's own, where it came from, its format, its checks (`waiting` while
 *  its tracks are still heard: asked again), its tracks (length beside the reference's, 48 peaks 0–255, three snippets'
 *  starts in ms), and Keep suggested where every check agrees. */
import type { IntakeCheckKey } from '../generated/IntakeCheckKey';
export type { IntakeCheckKey };
import type { CardCheck } from '../generated/CardCheck';
export type { CardCheck };
import type { IntakeTrack } from '../generated/IntakeTrack';
export type { IntakeTrack };
export type { IntakeCard };
export type { ReferenceSource };
import type { Reference } from '../generated/Reference';
export type { Reference };
export type { References };
/** One copy of a record: one folder's files of it (docs/explanation/records-and-copies.md). `format` and `kbps` are as `ListedAlbum`'s,
 *  `bits` and `rate` a lossless copy's, null where one of its files is not read. `deletable`, `keepable`, `keep_to` and
 *  `lacks` are what the viewer may do with this copy and what it lacks: said on the copy alone (C36; another server's album
 *  comes with its one copy). `plays`: the
 *  one the server would play them. `size`: its files' bytes, null where not known. `tracks`: how many of the record's it
 *  holds. `job`: the conversion at work on this copy, `Job.id`. */
import type { AlbumCopy } from '../generated/AlbumCopy';
export type { AlbumCopy };

/** A copy against another of its record (C37a): `better` where it ranks above it, `replaces` where that copy lies in a main
 *  library (Replace's), that copy's `library` and folder there (`dir`), and `why` in words. An Incoming copy's is against the
 *  copy that plays its record for most; someone's own copy's against each main library's copy it beats (RY01). */
import type { Against } from '../generated/Against';
export type { Against };

/** An album in a server's library list (Incoming, Collection): the server's (store `source::Album`). */
import type { ListedAlbum } from '../generated/ListedAlbum';
export type { ListedAlbum };

/** A used library of a server, as the page shows it (decision 0101 point 1: no roles; the list's order is the default,
 *  the first main library taking every fallback): a main library, an Incoming (its fetcher's), or someone's own music
 *  (`owner`; `mine`: the viewer's). `colour`: the dot on its albums (decision 0034); `quality`: its limit on the way in.
 *  `seen`: whether Cratarr sees its files (`seen_why` when not). `naming`: a main library's template, Keep and Move
 *  renaming by the target's. */
import type { LibraryInfo } from '../generated/LibraryInfo';
export type { LibraryInfo };

export type { AlbumsSource, AlbumsView };
/** One server's album list as the shelf shows it: the server's AlbumsSource, whose libraries a device's own list (LocalAlbums,
 *  decision 0052) says none of. */
export type ShelfSource = Omit<AlbumsSource, 'libraries' | 'library_info'> & Partial<Pick<AlbumsSource, 'libraries' | 'library_info'>>;

/** Marks a record classical or not, library-wide (administrators'); null: as Cratarr finds it. */
export const markClassical = (source: string, id: string, mark: ClassicalMark | null) =>
  request<MarkClassicalAnswer>(route('/api/albums/{source}/{album}/classical', source, id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mark }),
  });
import type { TrackVersion } from '../generated/TrackVersion';
export type { TrackVersion };
export type { TrackVersions };
/** Play an album of a connected server on the followed player; answers with the player's label. */
export const playAlbum = (source: string, album: string) =>
  request<PlayerCommandAnswer>(route('/api/albums/{source}/{album}/play', source, album), { method: 'POST' });
/** The album's cover as the server has it (no picture chosen on this device, no reading again). */
export const serverCoverUrl = (source: string, album: string) =>
  source === 'device'
    ? `/__device/cover/${encodeURIComponent(album)}`
    : // A Bandcamp album's: its page's, relayed (an album's id there is its track 0's, decision 0071).
      source === 'bandcamp'
      ? route('/api/cover/{source}/{id}', 'bandcamp', album)
      : route('/api/albums/{source}/{album}/cover', source, album);
export type { AlbumUse };
/** A player control, as the now-playing header sends it (the server's Transport). */
import type { Transport } from '../generated/Transport';
export type { Transport };

export const trackPath = (source: string, id: string) => route('/api/track/{source}/{id}', source, id);

/** A given track's playlists and favourite: for the local player's track (decision 0022), what `State` is for the
 *  server's player's. `favorite` null: not known. */
import type { TrackStateView } from '../generated/TrackStateView';
export type { TrackStateView };

/** Each track's state as last told, for a change kept for later to answer with (lib/later). */
const trackStates = new Map<string, TrackStateView>();
export const knownState = (source: string, id: string, s: TrackStateView) => (trackStates.set(`${source}/${id}`, s), s);
export const stateOf = (source: string, id: string): TrackStateView =>
  trackStates.get(`${source}/${id}`) ?? { addable: false, album_id: null, favorite: null, playlists: [], info: null };

/** A list of hearts as read, with those whose change waits in the outbox as they will be: `of` names an item's heart path. */
export function withWaiting(list: string[], of: (item: string) => string, waitingOf: (key: string) => string | null): string[] {
  const out = new Set(list);
  for (const [key, on] of heartsWaiting(outbox.list, accountKey())) {
    const item = waitingOf(key);
    if (item === null || heartKey(of(item)) !== key) continue;
    if (on) out.add(item);
    else out.delete(item);
  }
  return [...out];
}

/** Cratarr's own favourite tracks as rows (Home's Favourite tracks), at most 100. */
export const getFavoriteTracks = (signal?: AbortSignal) => quietly<FavoriteTracksAnswer>(route('/api/favorites/{source}/tracks', 'cratarr'), { signal });

export type { HeardEvent };
/** Home's looks back (the owner, 2026-10-23): Blast from the past, the favourite tracks unplayed longest; Grave digging,
 *  the albums most like the taste and furthest from the listening (`last_played` null: never). Times epoch seconds. */
import type { Digging } from '../generated/Digging';
export type { Digging };
import type { HomeHeardAnswer } from '../generated/HomeHeardAnswer';
/** Of these albums (Cratarr's), those the account heard 5% or more of: not new to it (Home's New for you). */
export const heardAlbums = (ids: string[]) => post<HomeHeardAnswer>(route('/api/home/heard'), { ids });
import type { HomeNewAnswer } from '../generated/HomeNewAnswer';
/** Home's sections the server puts together (app::home, the owner 2026-10-24): New for you, Jump back in (the asking
 *  player's queues among it), Sounds like your week. */
export const getHomeNew = (signal?: AbortSignal) => quietly<HomeNewAnswer>(route('/api/home/new'), { signal });
import type { HomeBackAnswer } from '../generated/HomeBackAnswer';
import type { HomeBack } from '../generated/HomeBack';
export type { HomeBack };
export const getHomeBack = (player: string | null, signal?: AbortSignal) =>
  quietly<HomeBackAnswer>(withQuery(route('/api/home/back'), player ? `?${new URLSearchParams({ player })}` : ''), { signal });
import type { HomeWeekAnswer } from '../generated/HomeWeekAnswer';
import type { HomeWeek } from '../generated/HomeWeek';
export type { HomeWeek };
export const getHomeWeek = (source: string | undefined, without: string[] | undefined, signal?: AbortSignal) =>
  quietly<HomeWeekAnswer>(withQuery(route('/api/home/week'), `?${new URLSearchParams({ ...(source ? { source } : {}), without: (without ?? []).join(',') })}`), { signal });
/** Home's Artists to explore: artists in a random order, the first open (its TheAudioDB description and photo, the
 *  server's artist store), each with its biggest albums (Cratarr's ids). */
import type { ExploredArtist } from '../generated/ExploredArtist';
export type { ExploredArtist };
export type { FoundTrack };
export const getDigging = (source?: string, without?: string[], signal?: AbortSignal) =>
  quietly<Digging>(withQuery(route('/api/home/digging'), `?${new URLSearchParams({ ...(source ? { source } : {}), ...(without?.length ? { without: without.join(',') } : {}) })}`), { signal });
/** Home's moment (the owner, 2026-10-23): named after the weather Home Assistant tells and the time of day ("Music for a Rainy
 *  Evening"), a few albums near it (Cratarr's ids); its radio plays inside the crate `like:now`. */
/** `sky`: the canvas Home paints (sunny, clear, fewclouds, cloudy, foggy, rainy, stormy, snowy, windy, hot, plain); `dark`
 *  after sunset. `timeOnly`: worked out on this device with no weather (lib/momentHere). */
import type { HomeMoment } from '../generated/HomeMoment';
export type Moment = HomeMoment & { timeOnly?: boolean };
/** What an import would bring (a preview) or brought (decision 0067): the source's items, those found in the library,
 *  those new; and what was not found, the most first (at most 100 of `missing_tracks`). */
import type { ImportTally } from '../generated/ImportTally';
export type { ImportTally };
/** Long work on the server (`app::tasks`): where it is (`step`: what it does, how many done, of how many where known),
 *  and once finished its `result` or `error`. Followed on the live channel (`task`), or by `getTasks`. */
import type { Task } from '../generated/Task';
export type { Task };
import type { TasksAnswer } from '../generated/TasksAnswer';
/** The account's tasks, asked while the live channel is down (lib/core/tasks). */
export const getTasks = () => quietly<TasksAnswer>(route('/api/tasks'));
import type { Started } from '../generated/Started';
/** An album's numbers as a release has them (0.9.6; Health's track numbers): where from, whether its discs stay
 *  (a CD's, a CD-sized digital release's) or run on as one (vinyl, cassette), each track now and after. */
import type { Renumbering } from '../generated/Renumbering';
export type { Renumbering };
export type { AlbumDiscogs };
export type { ArtistDiscogs };
/** A track as the server describes it (decision 0033, amended: the queue holds identities, Cratarr describes them;
 *  0.9.6): `found` false for one it does not know (its name empty); `favorite` the signed-in account's, null for none. */
import type { Described } from '../generated/Described';
import type { DescribeAnswer } from '../generated/DescribeAnswer';
export type { Described as DescribedTrack };
/** At most 500 at a time, in the order asked. */
export const describeTracks = (tracks: { source: string; id: string }[]) => post<DescribeAnswer>(route('/api/tracks/describe'), { tracks });
/** An album Discover suggests (decision 0069): outside the library, with why (one reason a source), and any account's open
 *  request's mark: the server's (records `discover::Suggestion`). */
import type { DiscoverAlbum } from '../generated/DiscoverAlbum';
export type { DiscoverAlbum };
/** An artist the library does not have (Discover's New artists): why, how well they fit, their records that fit best
 *  (keys of `found.albums`, the best first). */
import type { DiscoverArtist } from '../generated/DiscoverArtist';
export type { DiscoverArtist };
import type { DiscoverOpened } from '../generated/DiscoverOpened';
export type { DiscoverView };
export const refreshDiscover = () => post<Started>(route('/api/discover/refresh'), {});
/** Discover's open (SCENARIOS-LOOKUPS LK.D5), sent as its page opens: what is kept, at once, and the look's task where it began one
 *  (the last over a day old, none running); Around's group made where none is. Its re-reads are the GET. */
export const openDiscover = () => post<DiscoverOpened>(route('/api/discover/open'), {});
/** Around artists you play (0.9.7, the server's app::around; the owner, 2026-10-26: a refresh brings other artists,
 *  from all those played): the three artists shown, their related artists' albums (Discover's cards, "Like <artist>"),
 *  and whether the group is still being made (ask again). */
import type { AroundView } from '../generated/AroundView';
export type { AroundView };
export const getAround = () => request<AroundView>(route('/api/discover/around'));
/** Around's Refresh: on to the three most played artists not shown yet (from the top again once all have been). */
export const nextAround = () => post<AroundView>(route('/api/discover/around/next'), {});
/** An album asked for (decision 0070) as every view shows it: who asked, its status and who answered, where it stands (W5,
 *  lib/requests/requestState) and its album's state: the server's (requests_base `View`). */
import type { AlbumRequest } from '../generated/AlbumRequest';
import type { RequestedAlbum } from '../generated/RequestedAlbum';
export type { AlbumRequest, RequestedAlbum };
export type { RequestsView };
/** An album Lidarr is looking for, or fetching (`done`, 0 to 1, and what it says of it). */
import type { WatchedAlbum } from '../generated/WatchedAlbum';
export type { WatchedAlbum };
export type { Watching };
/** Lidarr's part of a request's story (RQ01): where it is with it (`done`, 0 to 1, while grabbed), and its own words
 *  (`said`: the queue's message, the hand-over's), administrators' only (W6). Not handed to it yet, what it waits for: its
 *  asker's room, space, or its release (`day`, as its release date reads); told to stop: its album arrived (PB4). */
import type { StoryLidarr } from '../generated/StoryLidarr';
export type { StoryLidarr };
/** A folder Soulseek found of a story's record: whose, its last part, and how good and how soon (as the Soulseek list's). */
import type { StorySource } from '../generated/StorySource';
export type { StorySource };
/** Soulseek's part of a request's story (RQ01): its record's item whole, as the asker may read it (never a path on the server),
 *  by its id (what an administrator's tick and Search now name); `off`: slskd switched off, so nothing moves. Times in seconds. */
import type { StorySoulseek } from '../generated/StorySoulseek';
export type { StorySoulseek };
export type { RequestStory };
import type { DiscoverMarkAnswer } from '../generated/DiscoverMarkAnswer';
/** Not interested in an artist (the owner, 2026-10-29): they and their records leave every mode of Discover for good. */
export const notDiscoverArtist = (name: string) => post<DiscoverMarkAnswer>(route('/api/discover/artist/{name}/not', name), {});
/** Hidden: gone from the list, its artist not held against it (unlike Not interested). Its undo token. */
export const hideDiscover = (key: string) => post<DiscoverMarkAnswer>(route('/api/discover/hide'), { key });
import type { DiscoverArtistAnswer } from '../generated/DiscoverArtistAnswer';
/** A Bandcamp album's tracks to play as a preview (decision 0071), as players hold them; never a play. */
/** An artist new to the library (Discover's New to you): TheAudioDB's description, and whether there is a photo. */
export const getDiscoverArtist = (name: string) =>
  quietly<DiscoverArtistAnswer>(withQuery(route('/api/discover/artist'), `?name=${encodeURIComponent(name)}`));
import type { DiscoverArtistAlbumsReadAnswer } from '../generated/DiscoverArtistAlbumsReadAnswer';
/** How many studio albums an artist from Discover has made (MusicBrainz: albums, no secondary type; 0.9.3), as kept (LK.D5): the
 *  tap's read sent first (`POST /api/discover/artist/albums { mbid, name }`, one job an artist), which answers the count kept at
 *  once, else its job's task; that followed to its end, the count read (the GET, asking nothing). */
export async function discoverArtistAlbums(mbid: string, name: string): Promise<DiscoverArtistAlbumsAnswer> {
  const sent = await post<DiscoverArtistAlbumsReadAnswer>(route('/api/discover/artist/albums'), { mbid, name });
  if (!sent.task) return { albums: sent.albums };
  const { tasks } = await import('./tasks.svelte');
  await tasks.ended(sent.task);
  return quietly<DiscoverArtistAlbumsAnswer>(withQuery(route('/api/discover/artist/albums'), `?${new URLSearchParams({ mbid, name })}`));
}
/** A record of an artist's the library has none of (0.9.3; a record not had, C53a: MusicBrainz's, Discogs' or Bandcamp's list). */
import type { MissingAlbum } from '../generated/MissingAlbum';
export type { MissingAlbum };
/** What Discover leaves out for the account: its answers (Not interested: `no`, Hide: `hidden`), the artists left out. */
import type { DiscoverExcluded } from '../generated/DiscoverExcluded';
export type { DiscoverExcluded };
import type { FindOnBandcampAnswer } from '../generated/FindOnBandcampAnswer';
/** An album's page on Bandcamp (ENT.15, ENT.16, LK.D1 (f)): the page a record of its release group holds by a link, asking nothing;
 *  never a search by its names. */
export const findOnBandcamp = (release_group: string) =>
  request<FindOnBandcampAnswer>(withQuery(route('/api/bandcamp/find'), `?${new URLSearchParams({ release_group })}`));
/** A label's one entity (D1, LBL.1): read under its place's set (`from`), asking no source (lib/core/labelCache keeps it). */
export const getLabel = (id: string, place: { from: string }) =>
  quietly<import('../generated/LabelEntity').LabelEntity>(withQuery(route('/api/labels/{id}', id), `?${new URLSearchParams({ from: place.from })}`));
export type { SeveralRecord };
/** The most ids one ask carries (RS15: more is refused). */
export const SEVERAL_AT_ONCE = 500;
/** An artist related to another (the server's app/related.rs): why, their id in the library, or an album of theirs on
 *  Bandcamp. */
import type { Related } from '../generated/Related';
export type { Related };
/** Last.fm into the asking account (decision 0067): its scrobbles into the history, its loved tracks as favourites;
 *  `key` the API key made at Last.fm, else the one kept from last time. */
import type { LastFmImported } from '../generated/LastFmImported';
export type { LastFmImported };
/** What a file brought or would bring (decision 0067, step 4): listens into the history (`from` the kind of export), or
 *  a playlist made of the tracks found (its name, and its undo token once made); or Spotify's account data (0073): its
 *  listens, where it has them, and its library's snapshot, with how much of it is here. */
import type { FileBrought } from '../generated/FileBrought';
export type { FileBrought };
export type { ImportedFrom };
/** A listening service the asking account scrobbles to (decision 0068): its account there, why it stopped (until
 *  connected again), and how many plays wait. Never its secret. */
import type { ScrobbleTarget } from '../generated/ScrobbleTarget';
export type { ScrobbleTarget };
/** What a ListenBrainz import brings (SCENARIOS-LF LF.8): its listens, and its loved tracks as favourites. */
import type { ListenBrainzBrought } from '../generated/ListenBrainzBrought';
export type { ListenBrainzBrought };
export const trackPlayed = (source: string, id: string) => quietly<TrackPlayedAnswer>(route('/api/track/{source}/{id}/played', source, id), { method: 'POST' });
/** An album as its view in the panel shows it: its tracks in play order, as a playlist's rows (decision 0023). */
/** `id`: the album's, another than asked for when it moved (Keep, Replace) and the server followed it. */
/** A kind's words, strongest first; `hand`: set by hand (exactly the hand's list): the server's (base words store). */
import type { KindWords } from '../generated/KindWords';
export type { KindWords };
/** A record's words (the album view's `words`, the server's one store): its kinds that have any, in the order genre,
 *  style, mood, tag; its tracks whose words differ, each with its differing kinds whole (shared/words.json). */
import type { RecordWords } from '../generated/RecordWords';
export type { RecordWords };
/** What a source said of a list (F1): switched off; held back (Bandcamp's bot check, `until` its end, epoch seconds); no answer;
 *  no list there; an artist's list not read yet: the server's (records `references::Said`). */
import type { NoList } from '../generated/NoList';
export type { NoList };
/** What a list read in the background says of itself (an artist's sections, F8; a label's, F10): `looking` while it is read,
 *  `reading` the source asked now; once read, `no_list`: the sources whose read could not be had, in the order read, in F1's
 *  words (`source` also `listenbrainz`, `lastfm` or another list source by its id). */
import type { ListRead } from '../generated/ListRead';
export type { ListRead };
import type { AlbumView } from '../generated/AlbumView';
/** A record's label as its page names it (C54, F9): its name, its catalogue number there, its id for life (`la-<n>`) where it
 *  has a row, else its reference: the server's (records `labels::LabelOf`). */
import type { LabelOf } from '../generated/LabelOf';
export type { AlbumView, LabelOf };
import type { SearchItem } from '../generated/SearchItem';
export type { SearchKind, SearchAnswer, SearchItem };
/** An album found beyond what Cratarr knows (decision 0076): MusicBrainz's and Discogs' live search, merged; where. */
import type { BeyondAlbum } from '../generated/BeyondAlbum';
export type { BeyondAlbum };
/** Beyond's albums for the words (decision 0076): the server's own merged search where it has it (0.9.13), else
 *  MusicBrainz's alone, as Find more music asks it. */
/** An artist Beyond lists (C57): by their MusicBrainz id; `artist`, Cratarr's who holds it (`ar-<n>`), none until opened. */
import type { BeyondArtist } from '../generated/BeyondArtist';
export type { BeyondArtist };
export type { BeyondFound };
export const albumView = (source: string, album: string) =>
  read(
    () => quietly<AlbumView>(route('/api/albums/{source}/{album}', source, album)),
    () => deviceRecord(source, album),
  );
/** A record as one entity (SCENARIOS-DC1 RV1): for this viewer, from the place it is shown from (`from`, the libraries its opener
 *  has switched off, the record's own page's `opener`); a merged one answers as the one it went into, one gone 404 in the
 *  server's words. Read through the one page cache (lib/core/cache.svelte). */
export function getRecord(id: string, place: { from: string; without?: readonly string[]; opener?: string }) {
  const q = new URLSearchParams({ from: place.from });
  for (const w of place.without ?? []) q.append('without', w);
  if (place.opener) q.set('opener', place.opener);
  return quietly<import('../generated/Entity').Entity<import('../generated/RecordProperties').RecordProperties>>(withQuery(route('/api/records/{id}', id), `?${q}`));
}
/** An artist here by their id as one entity (ENT.1): their title, picture and state; one forgotten answers their tombstone, one
 *  joined into another names it (ENT.4); 404 for an id never given. Read through the one page cache (lib/core/cache.svelte, LVA.2). */
// Under the switch (`without`, as the lists' and the record's requests carry it): its counts leave the libraries switched off out (0.18.12).
export function getArtistEntity(id: string, place: { without?: readonly string[] }) {
  const q = new URLSearchParams();
  for (const w of place.without ?? []) q.append('without', w);
  return quietly<import('../generated/ArtistEntity').ArtistEntity>(withQuery(route('/api/artists/{source}', id), q.size ? `?${q}` : ''));
}
/** An artist as their panel shows them (decided 2026-10-16, as Symfonium's), by name as the albums credit them: their
 *  albums and the albums they appear on, newest first, and their tracks album by album with the plays. */
import type { ArtistView } from '../generated/ArtistView';
export type { ArtistView };
/** `without`: the libraries switched off; theirs left out of its records, appearances and tracks. By their id for life where it is
 *  one (W10), else by name. */
export const artistView = (source: string, nameOrId: string, without?: string[]) => {
  const u = new URLSearchParams(artistAsk(nameOrId));
  for (const w of without ?? []) u.append('without', w);
  return read(
    () => quietly<ArtistView>(withQuery(route('/api/artists/{source}', source), `?${u}`)),
    () => deviceArtist(source, nameOrId, without),
  );
};
export const handover = (ids: string[], index: number, positionSecs: number, source?: string) =>
  post<PlayerCommandAnswer>(withQuery(route('/api/player/handover'), follow(source)), { ids, index, position_secs: positionSecs });
/** Previous / play-pause / next on the player that plays now. */
export const transport = (command: Transport, source?: string) =>
  quietly<PlayerCommandAnswer>(withQuery(route('/api/player/{command}', command), follow(source)), { method: 'POST' }); // shown at once

export const albumPath = (source: string, album: string) => route('/api/albums/{source}/{album}', source, album);
/** What a preview's address says of a copy: a library's id holds `/`, so each value is encoded. */
export const copyQuery = (asked: Record<string, string | undefined>) =>
  Object.entries(asked)
    .flatMap(([k, v]) => (v ? `${k}=${encodeURIComponent(v)}` : []))
    .join('&');
export const asJson = (body: unknown) => ({ method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
export const replacePath = (source: string, album: string) =>
  route('/api/incoming/replace/{source}/{album}', source, album);
export type { Job };
/** A name with a count: "Downtempo", 120 albums. */
import type { Count } from '../generated/Count';
export type { Count };
/** Collection's overview beyond the files: Incoming, growth, and what the account heard (decision 0065). */
import type { InsightsOverview } from '../generated/InsightsOverview';
export type { InsightsOverview };
/** A genre's or an artist's tracks (`n`) and those of them in a playlist (`listed`). */
import type { Layered } from '../generated/Layered';
export type { Layered };

/** A top artist, album or track of a period (Insights' Listening, decision 0065). */
import type { ListeningTop } from '../generated/ListeningTop';
export type { ListeningTop };
export type { Listening };
/** The listener's taste and what they avoid, from the one similarity (app/taste.rs): Listening's Profile. */
import type { ProfileWord } from '../generated/ProfileWord';
export type { ProfileWord };
/** `lo` and `hi`: the library's own range (its 2nd and 98th percentiles), the axis. */
import type { ProfileNumber } from '../generated/ProfileNumber';
export type { ProfileNumber };
/** `lift`: how far above the library's middle, in the library's spreads (what makes a mood stand out). */
import type { ProfileMood } from '../generated/ProfileMood';
export type { ProfileMood };
import type { ProfileSide } from '../generated/ProfileSide';
export type { ProfileSide };
export type { TasteProfile };
export type { Insights };

/** Playlists as points and how close each two are, by three signals (0..1 each). */
import type { Proximity } from '../generated/Proximity';
export type { Proximity };

export type { GroupVisuals };
export type { VisualsSnapshot };
/** A call the server does not have (one before 0.9.4): the caller goes one by one instead. */
export const missingCall = (e: unknown) => e instanceof ApiError && (e.status === 404 || e.status === 405);

// --- Spotify (decision 0073): the signed-in account's Spotify library, from its export or its own live connection ---
/** Where an item of it stands here: in the library, some of it, none, or asked for (0070). */
import type { SpotifyStatus } from '../generated/SpotifyStatus';
export type { SpotifyStatus };
export type { SpotifyState };
import type { SpotifyAlbum } from '../generated/SpotifyAlbum';
export type { SpotifyAlbum };
export type { SpotifyTrack };
export type { SpotifyPlaylist };
import type { SpotifyArtist } from '../generated/SpotifyArtist';
export type { SpotifyArtist };
