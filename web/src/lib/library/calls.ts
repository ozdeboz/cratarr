import { route, valuesOf, withQuery } from '../core/route';
import { ApiError, json, quietly, request, type CatalogueKind, type WordsCatalogue, type WordSource, type WordsOfKind, type WordAliases, type AlbumsSource, type AlbumsView, read, follow, type WorkView, later, type AlbumUse, type TrackFile, trackPath, post, withWaiting } from '../core/api';
import { deviceAlbums } from '../core/deviceIndex.svelte';
import type { Applied } from '../generated/Applied';
import type { AlbumFavoriteAnswer } from '../generated/AlbumFavoriteAnswer';
import type { ClassicalComposerAnswer } from '../generated/ClassicalComposerAnswer';
import type { FileFacts } from '../generated/FileFacts';
import type { AlbumRatingAnswer } from '../generated/AlbumRatingAnswer';
import type { OpenRecordAnswer } from '../generated/OpenRecordAnswer';
import type { OpenArtistAnswer } from '../generated/OpenArtistAnswer';
import type { AlbumsTracksAnswer } from '../generated/AlbumsTracksAnswer';


/** Types and years into the files (0.13; the owner, 2026-10-31; administrators'): whether Cratarr offers to write a
 *  record's release types, its year and Classical into its files' tags, and how many records' files differ now. */
export const getFileFacts = () => quietly<FileFacts>(route('/api/settings/file-facts'));
export const setFileFacts = (on: boolean) =>
  request<FileFacts>(route('/api/settings/file-facts'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ on }) });
// The Catalogue's words (decision 0097, the controls; administrators'): per kind whether Cratarr's are written into the
// files, its sources on or off, and its spellings that are one word. Type and year share one write (0.13's switch): set
// either, both come back changed. Their sources and spellings are none; `hand` is always on.
export const getWordsCatalogue = () => request<WordsCatalogue>(route('/api/words/catalogue'));
export const setWordsKind = (kind: CatalogueKind, part: { write?: boolean; sources?: Partial<Record<WordSource, boolean>> }) =>
  request<WordsOfKind>(route('/api/words/catalogue/{kind}', kind), json('PUT', part));
/** A word's other spellings (none: its entry goes), back as the kind's list. */
export const setWordAliases = (kind: CatalogueKind, word: string, aliases: string[]) =>
  request<WordAliases[]>(route('/api/words/aliases/{kind}', kind), json('PUT', { word, aliases }));
/** `from` read as `into` everywhere (Merge into…; Rename everywhere with a new spelling), back as the kind's list. */
export const mergeWord = (kind: CatalogueKind, from: string, into: string) => request<WordAliases[]>(route('/api/words/{kind}/merge', kind), json('POST', { from, into }));
/** One server's album list as the shelf shows it, said in core beside AlbumsSource (lib/core/api). */
import type { ShelfSource } from '../core/api';
export type { ShelfSource };
/** Every album of each server's used libraries (the Library page). `fresh` asks past the service worker's copy (which
 *  answers at once, see sw.js) for the server's latest. */

export const getAlbums = (source?: string, fresh = false) =>
  read(
    () => quietly<AlbumsView>(withQuery(route('/api/albums'), follow(source)), fresh ? { cache: 'no-cache' } : undefined),
    () => deviceAlbums(source),
  );
// Classical (0.10): its composers, each one's records, a record's mark, and a track's other versions (the library's
// recordings of the same work, by MusicBrainz's work links).
/** `without`: the libraries switched off (their counts; a composer with none there left out). */

export const getClassicalComposers = (without?: string[]) => {
  const u = new URLSearchParams();
  for (const w of without ?? []) u.append('without', w);
  return quietly<import('../library/composers').Composer[]>(withQuery(route('/api/classical/composers'), without?.length ? `?${u}` : ''));
};
export const getClassicalComposer = (key: string) => quietly<ClassicalComposerAnswer>(route('/api/classical/composers/{key}', key));
// Works and movements (0.12, decision 0086, when the server says `works`): a composer's works, and a work with its
// movements and the library's recordings of it (Cratarr's own library).

export const getComposerWorks = (key: string) => quietly<import('../library/works').WorkListed[]>(route('/api/classical/composers/{key}/works', key));
export const getWork = (mbid: string) => quietly<WorkView>(route('/api/works/{mbid}', mbid));
/** Make an album a favourite or not (the album panel's heart). */
export const setAlbumFavorite = (source: string, album: string, on: boolean) =>
  later<Applied<AlbumFavoriteAnswer>>(withQuery(route('/api/albums/{source}/{album}/favorite', source, album), `?on=${on}`), { method: 'POST' }, () => ({ favorite: on }));
/** Every album of a server played or rated, by id; read fresh each time (plays change). */
export const getAlbumUses = (source: string) => quietly<Record<string, AlbumUse>>(route('/api/album-uses/{source}', source));
/** An album's rating, 0 to 5; null when its server keeps none. */
export const getAlbumRating = (source: string, album: string) =>
  quietly<AlbumRatingAnswer>(route('/api/albums/{source}/{album}/rating', source, album));
export const setAlbumRating = (source: string, album: string, stars: number) =>
  later<Applied<AlbumRatingAnswer>>(withQuery(route('/api/albums/{source}/{album}/rating', source, album), `?stars=${stars}`), { method: 'POST' }, () => ({ rating: stars }));
/** `from`: the copy that streams, a queue's Play from (lib/localPlayer's `from`), as the stream is asked. */

export const trackFile = (source: string, id: string, from?: string) =>
  quietly<TrackFile>(withQuery(route('/api/track/{source}/{id}/details', source, id), from ? `?from=${encodeURIComponent(from)}` : ''));
/** A row no record holds yet opened (C56, C57; Q33: kept at open): the record made of what its sources know it by, or the one
 *  that already holds it (lib/library/openRecord): its id. A Discogs link's nothing here holds is asked of Discogs in a job, whose
 *  end names the record; `asked` is told so. */
export async function openRecord(b: import('./openRecord').RecordOpenBody, asked?: () => void): Promise<string> {
  const { record, task } = await post<OpenRecordAnswer>(route('/api/records/open'), b);
  if (record) return record;
  if (task && task.finished === null) asked?.();
  const { tasks } = await import('../core/tasks.svelte');
  const ended = task && (await tasks.ended(task));
  const made = (ended?.result as { record?: unknown } | null)?.record;
  if (typeof made !== 'string') throw new ApiError(ended?.error ?? "It couldn't be opened");
  return made;
}
/** An artist Beyond listed opened (C57, Z8): Cratarr's artist who holds their MusicBrainz id, made now where none does. Refused
 *  (403) to one who is no administrator for an artist Beyond did not list within the day. */
/** The open (W10; SCENARIOS-LOOKUPS LK.P1): the name's one artist at once, and, where MusicBrainz' question is still to ask,
 *  its job's task, whose result names the artist it decided on. */
export const openArtist = (mbid: string, name: string) => post<OpenArtistAnswer>(route('/api/artists/open'), { mbid, name });
/** An artist here opened by their id (SCENARIOS-DC3 REL.8; LK.D3, LK.D4): their reads begun as one job an artist (`artist:reads`)
 *  where due, its task; in the background, so quietly. */
export const openArtistById = (artist: string) =>
  quietly<OpenArtistAnswer>(route('/api/artists/open'), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ artist }) });
/** Several albums' tracks in one call (0.9.4): in the albums' order, each album's in its play order; one that can't
 *  be read left out. Counted for the progress bar. */
export const albumsTracks = (albums: { source: string; id: string }[]) =>
  request<AlbumsTracksAnswer>(
    route('/api/albums/tracks'),
    { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ albums }) },
  );
/** The favourite albums of a server (their ids): the Library's Favourites only and the albums' hearts. */
export const getFavoriteAlbums = (source: string, signal?: AbortSignal) => {
  const path = (id: string) => route('/api/albums/{source}/{album}/favorite', source, id);
  // A heart waiting for one of this server's albums: its album.
  const albumOf = (key: string) => {
    const values = valuesOf('/api/albums/{source}/{album}/favorite', key);
    return values?.[0] === source ? values[1] : null;
  };
  return quietly<string[]>(route('/api/favorites/{source}/albums', source), { signal }).then((list) => withWaiting(list, path, albumOf));
};
