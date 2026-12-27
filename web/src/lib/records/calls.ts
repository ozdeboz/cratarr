import { route, serverRoute, withQuery } from '../core/route';
import { post, follow, type TrackEntity, quietly, type Answer, request, type Alike, type TrackWords, trackPath, json, type References, type ReferenceSource, type TrackVersions, withWaiting, later, type AlbumDiscogs, type ArtistDiscogs, type KeepPreview, copyQuery, albumPath, type MoveTo, type KeepResult, asJson, type DeleteResult, type ReplacePreview, replacePath, type ReplaceBody, type AlbumCovers, ApiError } from '../core/api';
import type { ArtistPicks } from '../generated/ArtistPicks';
import type { ByHand } from '../generated/ByHand';
import type { CreditOffer } from '../generated/CreditOffer';
import type { HandCredited } from '../generated/HandCredited';
import type { PlayerCommandAnswer } from '../generated/PlayerCommandAnswer';
import { cue } from '../playing/queueCue.svelte';
import { type TrackPlace, trackQuery } from '../ui/subjectSheet';
import type { Applied } from '../generated/Applied';
import type { ArtistAboutAnswer } from '../generated/ArtistAboutAnswer';
import type { OpenAlbumAnswer } from '../generated/OpenAlbumAnswer';
import type { OpenRecordAnswer } from '../generated/OpenRecordAnswer';
import type { BandcampFoundBy } from '../generated/BandcampFoundBy';
import { albumIdOf } from '../playing/bandcampPreview';
import { artistAsk } from './artistIds';
import type { ArtistMissing } from '../generated/ArtistMissing';
import type { OpenLabelAnswer } from '../generated/OpenLabelAnswer';
import type { LabelFavoriteAnswer } from '../generated/LabelFavoriteAnswer';
import type { RelatedAnswer } from '../generated/RelatedAnswer';
import type { ArtistFavoriteAnswer } from '../generated/ArtistFavoriteAnswer';
import type { ResumeAnswer } from '../generated/ResumeAnswer';
import type { Started } from '../generated/Started';


// The queue (decision 0019): one track after the current one or at the end, playing on from an upcoming track, and a
// new playlist made of what plays and what comes next (tracks in the library only).
export const queueTrack = (id: string, mode: 'next' | 'last', source?: string) =>
  post<PlayerCommandAnswer>(withQuery(route('/api/queue/add'), follow(source)), { id, mode }).then((r) => (cue(mode), r));
export const trackEntity = (source: string, id: string, place: TrackPlace) => {
  const q = trackQuery(place);
  return quietly<TrackEntity>(withQuery(route('/api/tracks/{source}/{id}', source, id), `?${q}`));
};
/** A playlist's line by its own id (its row's `entry_id`), a line with no track or whose file is gone included (TK8, DC1b.5). */
export const lineEntity = (id: string, entry: string) => quietly<TrackEntity>(route('/api/playlists/{id}/lines/{line}', id, entry));
/** A record's artist by hand (SCENARIOS-DC3 MATCH.11, MATCH.12), an administrator's: the other records credited the same way (as
 *  stored, never a search), the picker's suggestions (alike names first), a split, a change, and a record's Reset; each command
 *  on the one path with its Undo. */
export const artistOffer = (id: string, record: string) =>
  quietly<CreditOffer>(withQuery(route('/api/artists/{id}/offer', id), `?${new URLSearchParams({ record })}`));
export const artistPicker = (id: string, q: string) =>
  quietly<ArtistPicks>(withQuery(route('/api/artists/{id}/picker', id), `?${new URLSearchParams({ q })}`));
export const splitArtist = (id: string, b: ByHand) => post<Answer<HandCredited>>(route('/api/artists/{id}/split', id), b);
export const changeArtist = (id: string, b: ByHand) => post<Answer<HandCredited>>(route('/api/artists/{id}/change', id), b);
export const resetRecordArtists = (record: string) =>
  request<Answer<HandCredited>>(route('/api/records/{id}/artists', record), { method: 'DELETE' });
export const similarAlbums = (source: string, album: string) =>
  quietly<Alike[]>(route('/api/albums/{source}/{album}/similar', source, album));
/** A track's own words where they differ from its record's: a list sets them, null goes back to the record's. */
export const setTrackWords = (source: string, id: string, words: TrackWords) =>
  request<TrackWords>(route('/api/track/{source}/{id}/words', source, id), json('PUT', words));
export const getReferences = (album: string) => request<References>(route('/api/albums/{source}/{album}/references', 'cratarr', album));
/** Use this (`counting`), Confirm (`confirm`: a guessed one is this record), Paste a link (`link`: its source then
 *  counts), Checked by hand (`by_hand`; the first time also the record's type and year, as set): the references then. */
export const setReferences = (album: string, choice: { counting?: ReferenceSource | null; confirm?: ReferenceSource; link?: string; by_hand?: boolean }) =>
  request<References>(route('/api/albums/{source}/{album}/references', 'cratarr', album), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(choice),
  });
/** A track's work and the library's other recordings of it; 404 where it has no work link. */
export const getTrackVersions = (source: string, id: string) => quietly<TrackVersions>(route('/api/tracks/{source}/{id}/versions', source, id));
/** A server's favourite artists, by name (the Library's Artists, Favourites only). */

export const getFavoriteArtists = (source: string) => {
  const at = route('/api/artists/{source}/favorite', source);
  const path = (name: string) => `${at}?name=${encodeURIComponent(name)}`;
  return quietly<string[]>(route('/api/favorites/{source}/artists', source)).then((list) =>
    withWaiting(list, path, (key) => (key.startsWith(`${at}?`) ? new URLSearchParams(key.slice(at.length + 1)).get('name') : null)),
  );
};
/** About an artist (their page): TheAudioDB's description and their one picture (PIC.2: `picture`); nulls when unknown. By their
 *  id for life where it is one (`ar-<n>`, W10), else by name. */
export const getArtistAbout = (nameOrId: string) =>
  quietly<ArtistAboutAnswer>(withQuery(route('/api/artists/about'), `?${new URLSearchParams(artistAsk(nameOrId))}`));
export const getAlbumDiscogs = (source: string, album: string) =>
  quietly<AlbumDiscogs>(route('/api/albums/{source}/{album}/discogs', source, album));
export const getArtistDiscogs = (name: string, mbid?: string | null, id?: string | null) =>
  quietly<ArtistDiscogs>(withQuery(route('/api/artists/discogs'), `?${new URLSearchParams({ name, ...(id ? { id } : {}), ...(mbid ? { mbid } : {}) })}`));
/** Stops one of the account's tasks (0.9.6: Change cover's look, once a cover is chosen). */
export const stopTask = (id: number) => request<unknown>(route('/api/tasks/{id}', id), { method: 'DELETE' });
/** One artist's missing albums (their page), by their id for life where it is one (W10), else by name (the first of it). */
export const getArtistMissing = (nameOrId: string) =>
  quietly<ArtistMissing>(withQuery(route('/api/artists/missing'), `?${new URLSearchParams(artistAsk(nameOrId))}`));
/** A label's row found or made by its reference (F9): its id, opened then as any label's page. */
export const openLabelByRef = (b: import('../records/labelPage').LabelOpenBody) => post<OpenLabelAnswer>(route('/api/labels/open'), b);
/** A label's open (RLB.4, LK.D6): its lists' read begun as a job where due, at most once a day; `more`, that source's next hundred.
 *  What it reads reaches the page as the label told changed (LVA.1). */
export const openLabel = (label: string, more?: import('../records/labelPage').LabelSource) =>
  post<OpenLabelAnswer>(route('/api/labels/open'), more ? { label, more } : { label });
/** A label's heart (LBL.6), the account's own, by its id; the device's time decides where two meet (decision 0087). */
export const favoriteLabel = (id: string, on: boolean) =>
  later<Applied<LabelFavoriteAnswer>>(withQuery(route('/api/labels/{id}/favorite', id), `?on=${on}`), { method: 'POST' }, () => ({ favorite: on }));
export const discoverArtistPhotoUrl = (name: string) => withQuery(route('/api/discover/artist/photo'), `?name=${encodeURIComponent(name)}`);
/** An artist's related artists to explore (0.9.2) as last looked up; `looking`: a look runs now. */
export const getRelatedArtists = (nameOrId: string) =>
  quietly<RelatedAnswer>(withQuery(route('/api/artists/related'), `?${new URLSearchParams(artistAsk(nameOrId))}`));
/** A record's action as the server addresses it (RV10): its method, its address and its body, answered as its handler answers. */
export const actOn = (a: import('../generated/ActionView').ActionView) =>
  request<unknown>(serverRoute(a.href), a.method === 'GET' ? undefined : { method: a.method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(a.fields ?? {}) });
export const setArtistFavorite = (source: string, nameOrId: string, on: boolean) =>
  later<Applied<ArtistFavoriteAnswer>>(withQuery(route('/api/artists/{source}/favorite', source), `?${new URLSearchParams({ ...artistAsk(nameOrId), on: String(on) })}`), { method: 'POST' }, () => ({ favorite: on }));
/** Where an album of Cratarr's own library was left (Resume): a track and a position, from the bookmarks apps keep
 *  (decision 0030); `track` null when there is none. */
export const albumResume = (album: string) =>
  quietly<ResumeAnswer>(route('/api/library/albums/{album}/resume', album));
/** The album's resume point gone. */
export const forgetAlbumResume = (album: string) => request<void>(route('/api/library/albums/{album}/resume', album), { method: 'DELETE' });
/** What moving a record's copy in library `from` into library `to` would do (decision 0034): its folder there, or why it
 *  can't. `from`, here and below: which copy, a library's id; one copy needs none, and with several the server refuses. */
export const movePreview = (source: string, album: string, from: string | undefined, to: string, year?: string) =>
  request<KeepPreview>(withQuery(route('/api/albums/{source}/{album}/move', source, album), `?${copyQuery({ from, to, year })}`));
/** Move a copy into another used library of its server, named and converted that library's way (Undo brings it back);
 *  with lossless files above that library's quality limit it is queued. */
export const moveAlbum = (source: string, album: string, from: string | undefined, to: string, year?: string, sheet?: Pick<MoveTo, 'folder' | 'files' | 'from_dir'>) =>
  request<KeepResult>(route('/api/albums/{source}/{album}/move', source, album), asJson({ from, to, year, ...sheet } satisfies MoveTo));
/** Delete a copy, into its library's trash (Undo brings it back). The record stays while another copy does. */
export const deleteAlbum = (source: string, album: string, from: string | undefined) => request<DeleteResult>(route('/api/albums/{source}/{album}/delete', source, album), asJson({ from }));
/** `to`: the main library whose copy it takes the place of. */
export const replacePreview = (source: string, album: string, from: string | undefined, to: string, year?: string) =>
  request<ReplacePreview>(withQuery(route('/api/incoming/replace/{source}/{album}', source, album), `?${copyQuery({ from, to, year })}`));
/** Replace a main library's copy with an upgrade: the old files go to the trash (Undo brings them back). From someone's own
 *  music (RY01) the copy is copied in and stays, and `sheet` says what its sheet showed. */
export const replaceIncoming = (source: string, album: string, from: string | undefined, to: string, year?: string, cover?: 'keep' | 'new', sheet?: Pick<ReplaceBody, 'folder' | 'tracks' | 'added' | 'files' | 'from_dir'>) =>
  request<KeepResult>(replacePath(source, album), asJson({ from, to, year, cover, ...sheet } satisfies ReplaceBody));
export const getAlbumCovers = (source: string, album: string) =>
  request<AlbumCovers>(route('/api/albums/{source}/{album}/covers', source, album));
/** One of them as the album's cover, inside every file and beside them; its undo token. */
/** Change cover's look as a task (0.9.6; kind `covers:<album>`), its steps per source (MusicBrainz, the Cover Art
 *  Archive, Discogs), its result the same as getAlbumCovers'. One already running for the album is given back. */

export const lookAlbumCovers = (source: string, album: string) =>
  post<Started>(route('/api/albums/{source}/{album}/covers/look', source, album), {});
/** A run on the one path (0.14): the choice is the yes, its Undo the run's (lib/fileRuns whenWritten). */
/** Change cover (COU.11): the picture kept as the record's chosen cover in Cratarr's store, a command on the one path; no file is
 *  written. Its answer's `undo` gives back the cover shown before. */
/** Change cover from an address, a candidate's or any https picture's (COU.21): a job (`cover:al-N`). The POST answers 202 with its
 *  task, followed by its id until it ends: its `result` is the Answer (its `undo` Undo's), its `error` the refusal's words, as sent.
 *  A refusal that needs no fetch (http, an address by number, not an administrator) is a 4xx at once. */

export async function setAlbumCover(source: string, album: string, url: string): Promise<Answer<string | null>> {
  const { task } = await post<Started>(route('/api/albums/{source}/{album}/covers', source, album), { url });
  const { tasks } = await import('../core/tasks.svelte');
  const ended = await tasks.ended(task);
  if (ended.error) throw new ApiError(ended.error);
  return ended.result as Answer<string | null>;
}
/** Reset (COU.11): the record's chosen cover dropped, so the files' picture shows again; its answer's `undo` gives the choice back. */

export const resetAlbumCover = (source: string, album: string) =>
  request<Answer<string | null>>(route('/api/albums/{source}/{album}/covers', source, album), { method: 'DELETE' });
/** A picture of one's own as the album's cover, for everyone (its administrators', the owner 2026-10-25): written as a
 *  chosen cover is, inside the files and beside them; Undo puts the old one back. JPEG, PNG or WebP, kept as sent, at
 *  most COVER_MAX (a FLAC's picture holds 16 MiB, and every track carries it). */

export const COVER_MAX = 12 * 1024 * 1024;
export const uploadAlbumCover = (source: string, album: string, file: Blob) =>
  request<Answer<string | null>>(route('/api/albums/{source}/{album}/covers', source, album), {
    method: 'PUT',
    headers: { 'Content-Type': file.type || 'application/octet-stream' },
    body: file,
  });
/** How Bandcamp albums' lookups found an artist, by their MusicBrainz id (BCA.5, BCA.8). */
export const bandcampFound = (mbid: string) => quietly<BandcampFoundBy[]>(withQuery(route('/api/artists/bandcamp-found'), `?mbid=${encodeURIComponent(mbid)}`));
/** One of a Bandcamp album's candidates picked for its credit, for every account (BCA.8). */
export const pickCredit = (page: string, mbid: string) => post<void>(route('/api/albums/{source}/{album}/credit', 'bandcamp', albumIdOf(page)), { mbid });
/** A record's page viewed is its open (0.18.4, RV12): what is due of it begins as jobs; its read's task where one runs. */
export const openRecordById = (record: string) =>
  post<OpenRecordAnswer>(route('/api/records/open'), { record });
/** A Bandcamp album view's open, beside its GET (BCA.6): its artist's lookup begun where needed, given the artists the card that
 *  opened it named by id (BCA.9); the job it follows, if any. */
export const openAlbumView = (source: string, album: string, artists: ({ id: string } | { mbid: string })[]) =>
  post<OpenAlbumAnswer>(route('/api/albums/{source}/{album}/open', source, album), { artists });
