import { route, withQuery } from '../core/route';
import { post, quietly, request, type Answer, type FileProblem, type FoundTrack, type HealthReport, type RecordHealth, type Repair } from '../core/api';
import type { ArtistJoined } from '../generated/ArtistJoined';
import type { ArtistsKeptApart } from '../generated/ArtistsKeptApart';
import type { FreshIds } from '../generated/FreshIds';
import type { LogQuery } from '../generated/LogQuery';
import type { LogRows } from '../generated/LogRows';
import type { MissingAcceptAnswer } from '../generated/MissingAcceptAnswer';
import type { MissingGoneAnswer } from '../generated/MissingGoneAnswer';
import type { ReconnectAnswer } from '../generated/ReconnectAnswer';
import type { Repaired } from '../generated/Repaired';
import type { Started } from '../generated/Started';


/** Cratarr's diagnostics log (decision 0045), newest first: the rows a query asks for. */

export const getLog = (q: LogQuery) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(q)) if (v !== undefined && v !== null && v !== '') p.set(k, String(v));
  return quietly<LogRows>(withQuery(route('/api/diagnostics'), `?${p}`));
};
/** `POST /api/artists/{id}/join` (MATCH.8): the artist joined into another by hand, an administrator's, with its Undo. */
export const joinArtist = (id: string, into: string) => post<Answer<ArtistJoined>>(route('/api/artists/{id}/join', id), { into });
/** `POST /api/artists/apart` (class 1): artists whose names fold alike said to be two, listed no more; an administrator's, with its Undo. */
export const keepApart = (artists: string[]) => post<Answer<ArtistsKeptApart>>(route('/api/artists/apart'), { artists });
/** A missing line pointed at a track found for it (Health's missing tracks): no repair need offer it; the server
 *  checks the line is dead in the playlist and the track is a file in Music. Journaled as a repair. */


export const relinkLine = (r: Repair) => post<Repaired>(route('/api/repairs/relink'), r);
/** The track ids started afresh, the catalogue lost (decision 0101): the first new id, and the rows of each table that
 *  still name old tracks (shown missing from now on). An administrator's. */
export const freshTrackIds = () => post<FreshIds>(route('/api/catalogue/fresh-ids'), {});
export const getFileProblems = () => request<FileProblem[]>(route('/api/catalogue/problems'));
/** Every domain's findings, worst first, the most recent first among equals; when each domain was checked. */
export const getHealthReport = (signal?: AbortSignal) => request<HealthReport>(route('/api/health/report'), { signal });
/** A track on Health's Missing music is `to` (A5): for good, so what names it follows it. */
export const reconnectTrack = (track: string, to: string) => post<ReconnectAnswer>(route('/api/missing/reconnect'), { track, to });
/** Tracks of Missing music let go (LS02, administrators'): each with no file left retires as a reconnect retires one, its plays
 *  kept should its file come back; a record left with no tracks retires too. */
export const missingGone = (tracks: string[]) => post<MissingGoneAnswer>(route('/api/missing/gone'), { tracks });
/** A held library's walk let through (LS03, administrators'): what was not found there leaves the library, its moves found. */
export const missingAccept = (folder: string) => post<MissingAcceptAnswer>(route('/api/missing/accept'), { folder });
/** A stuck change's step tried again now (SE1b, administrators'): failing again, its cause. */
export const changeRetry = (token: string) => post<unknown>(route('/api/changes/{token}/retry', token), {});
/** A stuck change dropped (SE1b, administrators'): its steps not run never will be, its done ones undone where they can be. */
export const changeDrop = (token: string) => post<unknown>(route('/api/changes/{token}/drop', token), {});
/** A record's own Health problems (0.14, `/api/albums/{source}/{id}/health`): each finding that names it, worst first, by
 *  its kind (the report's key) and row, with only the record's items; its tracks' file problems as `files:{kind}`
 *  findings, an item for each track (`track`, `files`, the problem in `line`). */
export const getRecordHealth = (source: string, id: string) =>
  quietly<RecordHealth>(route('/api/albums/{source}/{album}/health', source, id));
/** The library searched by words (`q`), or found again for a missing playlist line (`line`, lib/health/HealthMissing). */
export const findTracks = (q: string, line?: string) =>
  request<FoundTrack[]>(withQuery(route('/api/library/find'), `?${new URLSearchParams(line ? { line } : { q })}`));
export const lookRenumber = (album: string) => post<Started>(route('/api/albums/{source}/{album}/renumber/look', 'cratarr', album), {});
