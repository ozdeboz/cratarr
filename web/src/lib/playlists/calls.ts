import { route, withQuery } from '../core/route';
import { post, type Undo, follow, type Repairs, request, type Repair, type ExportRequest, type ExportPreview, type ExportChoice, quietly, laterJson, type Alike, linkPath, later } from '../core/api';
import type { Applied } from '../generated/Applied';
import type { BatchFavorited } from '../generated/BatchFavorited';
import type { PlaylistFavoriteAnswer } from '../generated/PlaylistFavoriteAnswer';
import type { AppendTracksAnswer } from '../generated/AppendTracksAnswer';
import type { ArtistPicksAnswer } from '../generated/ArtistPicksAnswer';
import type { BatchDeleted } from '../generated/BatchDeleted';
import type { BatchLinked } from '../generated/BatchLinked';
import type { CopyPlaylistAnswer } from '../generated/CopyPlaylistAnswer';
import type { CoverRef } from '../generated/CoverRef';
import type { EditPlaylistAnswer } from '../generated/EditPlaylistAnswer';
import type { ManyRows } from '../generated/ManyRows';
import type { OpenRecordAnswer } from '../generated/OpenRecordAnswer';
import type { OpsAnswer } from '../generated/OpsAnswer';
import type { PlaylistChanged } from '../generated/PlaylistChanged';
import type { PrepareExportAnswer } from '../generated/PrepareExportAnswer';
import type { Repaired } from '../generated/Repaired';
import type { SpokenSetAnswer } from '../generated/SpokenSetAnswer';
import { editBody } from './playlistEdit';
import type { PlaylistOp } from './playlistOps';


/** Make playlist: the crate's tracks now, as its favourites toggle is set, as a new ordinary playlist (a snapshot). */
export const crateToPlaylist = (id: string, name: string, source?: string, without?: string[]) =>
  post<{ playlist: string; added: number } & Undo>(withQuery(route('/api/crates/{id}/playlist', id), follow(source)), {
    name,
    ...(without?.length ? { without } : {}),
  });
export const getRepairs = () => request<Repairs>(route('/api/repairs'));
/** Apply every safe repair, or only those of these playlists (the panel's Repair tab, decision 0025). */


export const applySafe = (playlists?: string[]) =>
  post<Repaired>(route('/api/repairs/apply'), playlists ? { kind: 'safe', playlists } : { kind: 'safe' });
/** Apply one offered repair (used for the ones that need a look). */


export const applyOne = (r: Repair) => post<Repaired>(route('/api/repairs/apply'), { kind: 'one', ...r });
export const createPlaylist = (name: string) => post<PlaylistChanged>(route('/api/playlists'), { name });
export const exportPreview = (c: ExportChoice | ExportRequest) =>
  quietly<ExportPreview>(route('/api/export/preview'), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(c) });
/** Readies an export on the server for a few minutes; its download is then a plain link (`exportDownloadUrl`): one
 *  file as itself, several as one zip (0.10; the owner, 2026-10-30: "Multiple files should always be a zip. A single
 *  file, always a single file, not a zip"), `name` its name either way. */
export const prepareExport = (r: ExportRequest) =>
  request<PrepareExportAnswer>(route('/api/export'), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(r) });
export const exportDownloadUrl = (token: string) => route('/api/export/{token}', token);
/** A playlist's first albums (up to four, in playlist order), for the mosaic in its menu (decision 0021). */
/** Take a playlist's repeats out, the first copy of each track staying (decision 0025, amended 2026-10-16). */

export const removeRepeats = (id: string) =>
  request<PlaylistChanged>(route('/api/playlists/{id}/repeats', id), { method: 'DELETE' });
/** Add tracks (ids on `source`, in order) at a playlist's end, whether or not it holds them already: Add again. */
export const appendTracks = (id: string, source: string, ids: string[]) =>
  laterJson<AppendTracksAnswer>(route('/api/playlists/{id}/append', id), { source, ids }, () => ({
    playlist: id,
    added: ids.length,
    undo: null,
  }));
/** Saves a playlist edited in its view (decision 0023): its lines reordered or some left out (`entries`), replacing
 *  `expected` (the lines as the view showed them); refused when it changed since. `without`: the switch its rows were drawn
 *  with, as they said it (LC11): a hidden line keeps its place. */
export const editPlaylist = (id: string, expected: string[], entries: string[], without: readonly string[]) =>
  request<EditPlaylistAnswer>(route('/api/playlists/{id}/entries', id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(editBody(expected, entries, without)),
  });
/** A playlist's edits as operations (decision 0087, lib/playlists/playlistOps): through the outbox, so they are made with no
 *  network too; Cratarr merges them and answers with the entries as they now stand and what it refused (`OpsAnswer`;
 *  meanwhile none of either, nothing refused: SCENARIOS-RO RO2). */

export const playlistOps = (id: string, ops: PlaylistOp[]) =>
  laterJson<OpsAnswer | { rev: null; entries: null; refused: [] }>(route('/api/playlists/{id}/ops', id), { ops }, () => ({
    rev: null,
    entries: null,
    refused: [],
  }));
export const similarPlaylists = (id: string) => quietly<Alike[]>(route('/api/playlists/{id}/similar', id));
export const similarCrates = (id: string) => quietly<Alike[]>(route('/api/crates/{id}/similar', id));
export const playlistCovers = (id: string) =>
  quietly<CoverRef[]>(route('/api/playlists/{id}/covers', id));
export const renamePlaylist = (id: string, to: string) =>
  laterJson<PlaylistChanged>(route('/api/playlists/{id}/rename', id), { to }, () => ({ playlist: id, undo: null }));
/** Shares one's own playlist with the other users, or stops (decision 0051): they see it, play it and copy it. */
export const setPlaylistShared = (id: string, shared: boolean) =>
  request<void>(route('/api/playlists/{id}/shared', id), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ shared }) });
/** Another user's shared playlist (its id "owner/name"), copied into one's own under a free name: that name. */
/** A copy of another's shared playlist into one's own: its id and the free name the server gave it (PK3). */
export const copyPlaylist = (id: string) => post<CopyPlaylistAnswer>(route('/api/playlists/{id}/copy', id), {});
/** The other names a playlist is spoken as, exactly these. */
/** The names a playlist is also spoken as, from what was typed (comma-separated). */
export const spokenNames = (text: string) =>
  text
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
export const setSpoken = (id: string, names: string[]) =>
  request<SpokenSetAnswer>(route('/api/playlists/{id}/spoken', id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ names }),
  });
/** Link a playlist to a target, or change how it is kept (the state wanted: safe to repeat). */
export const linkPlaylist = (id: string, target: string) => request<null>(linkPath(id, target), { method: 'PUT' });
/** Take a link off; its copy on the target is deleted. */
export const unlinkPlaylist = (id: string, target: string) => request<null>(linkPath(id, target), { method: 'DELETE' });
/** How well these tracks (song ids) fit the account's taste (decision 0094: Best match on the lists the page orders
 *  itself, a playlist's, a record's, an artist's): `{id: fit}` for those whose fit is known, the higher the better. */
export const tasteFits = (ids: string[]) =>
  quietly<Record<string, number>>(route('/api/me/taste/fits'), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ ids }) });
/** An artist's Top recommendations (the owner, 2026-10-23: "a list of tracks which follows taste"): their tracks
 *  that fit the account's taste best, best first (Cratarr's song ids). */
export const artistPicks = (name: string, without?: string[], id?: string | null) =>
  quietly<ArtistPicksAnswer>(withQuery(route('/api/artists/picks'), `?${new URLSearchParams({ name, ...(id ? { id } : {}), ...(without?.length ? { without: without.join(',') } : {}) })}`));
/** A record's page viewed is its open (0.18.4, RV12): what is due of it begins as jobs; its read's task where one runs. */
export const openRecordById = (record: string) =>
  post<OpenRecordAnswer>(route('/api/records/open'), { record });
/** Those of `ids` a playlist does not hold yet, added in one call (0.9.4). */
export const appendNew = (id: string, source: string, ids: string[]) =>
  post<AppendTracksAnswer>(route('/api/playlists/{id}/append', id), { source, ids, only_new: true });
/** Several playlists at once (0.9.4): favourites, deleted (their undo tokens), shared or not, their rows. */
export const batchFavorite = (ids: string[], on: boolean, source?: string) => post<BatchFavorited>(route('/api/batch/playlists/favorite'), { ids, on, source });
export const batchDelete = (ids: string[]) => post<BatchDeleted>(route('/api/batch/playlists/delete'), { ids });
export const batchLink = (ids: string[], on: boolean, target?: string) => post<BatchLinked>(route('/api/batch/playlists/link'), { ids, on, target });
export const batchRows = (ids: string[], source?: string) =>
  post<ManyRows>(route('/api/batch/playlists/rows'), { ids, source });
/** Which playlists (by name) are favourites, as Finamp's playlist hearts (decision 0023). */
export const getPlaylistFavorites = (source?: string) => quietly<Record<string, boolean>>(withQuery(route('/api/playlists/favorites'), follow(source)));
export const setPlaylistFavorite = (id: string, on: boolean, source?: string) => {
  const q = new URLSearchParams({ on: String(on) });
  if (source) q.set('source', source);
  return later<Applied<PlaylistFavoriteAnswer>>(withQuery(route('/api/playlists/{id}/favorite', id), `?${q}`), { method: 'POST' }, () => ({ playlist: id, favorite: on }));
};
