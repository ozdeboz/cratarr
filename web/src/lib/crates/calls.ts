import { route, withQuery } from '../core/route';
import { quietly, crateQuery, type CrateEntity, type CrateDef, read, type CrateArtists, laterJson, later, type ExcludedArtist, type Answer, type LabelOuted, type Undo, type Condition, post, request, type PlaylistRow, type ListReason, type ListProfileData, type ListBlocked, type CrateName, type CrateLook, type CrateCover, type CrateFavourites, type Trait, type CrateFit, type Excluding, follow } from '../core/api';
import { deviceCrate, deviceCrates } from '../core/deviceAnswers.svelte';
import type { CrateLeftOut } from '../generated/CrateLeftOut';
import type { CrateSaved } from '../generated/CrateSaved';
import type { CrateView as Crate } from '../generated/CrateView';
import type { ExcludedAnswer } from '../generated/ExcludedAnswer';
import type { ExcludedChangeAnswer } from '../generated/ExcludedChangeAnswer';
import type { LeftOutAnswer } from '../generated/LeftOutAnswer';
import type { OfflineCrateAnswer } from '../generated/OfflineCrateAnswer';
import type { SetOverridesAnswer } from '../generated/SetOverridesAnswer';


export const offlineCrate = (id: string, source?: string, without?: readonly string[]) =>
  quietly<OfflineCrateAnswer>(withQuery(route('/api/offline/crates/{id}', id), crateQuery(new URLSearchParams(), source, { without: without ? [...without] : undefined })));
/** A crate's entity (CT1, CrateEntity): its definition and its head (count, word, actions, links); `record`, the record whose chip
 *  opened a word's crate (CT7: its Remove from this record). */
export const crateEntity = (id: string, record?: string | null) =>
  quietly<CrateEntity>(withQuery(route('/api/crates/{id}', id), record ? `?record=${encodeURIComponent(record)}` : ''));
/** A crate's definition as its editor reads it, with the rev Cratarr answered it at (`CrateHead.rev`; none from this device's copy). */
export const getCrate = (id: string, signal?: AbortSignal) =>
  read(
    () => quietly<CrateDef & { rev?: number }>(route('/api/crates/{id}', id), { signal }),
    () => deviceCrate<CrateDef & { rev?: number }>(id),
  );
/** An artist left out of one crate, or taken back: the crate's list after it, and the undo. Through the outbox (lib/later,
 *  decision 0085), as a track's exclusion: out of reach `meanwhile` stands for Cratarr's answer (the list as it will be). */
export const notInCrate = (id: string, name: string, meanwhile: () => CrateArtists) =>
  laterJson<CrateArtists>(route('/api/crates/{id}/not-artist', id), { name }, meanwhile);
export const backInCrate = (id: string, key: string, meanwhile: () => CrateArtists) =>
  later<CrateArtists>(route('/api/crates/{id}/not-artist/{key}', id, key), { method: 'DELETE' }, meanwhile);
/** The artists the account excluded everywhere (every crate, radio, Autoplay, Discover), and the changes, each with its
 *  undo; a change through the outbox, as above. */
export const getExcludedArtists = () => quietly<ExcludedArtist[]>(route('/api/me/excluded-artists'));
export const excludeArtist = (key: string, name: string) =>
  laterJson<Answer<ExcludedArtist>>(route('/api/me/excluded-artists/{key}', key), { name }, () => ({ result: { key, name, at: Date.now() }, rev: 0 }), 'PUT');
export const includeArtist = (key: string) =>
  later<Answer<{ key: string }>>(route('/api/me/excluded-artists/{key}', key), { method: 'DELETE' }, () => ({ result: { key }, rev: 0 }));
/** The labels the account put out everywhere, the newest first, and the two commands, each with its undo (LBL.7, LBL.8). */
export const getExcludedLabels = () => quietly<LabelOuted[]>(route('/api/me/excluded-labels'));
export const excludeLabel = (id: string) =>
  later<Answer<LabelOuted>>(route('/api/me/excluded-labels/{label}', id), { method: 'PUT' }, () => ({ result: { label: id }, rev: 0 }));
export const includeLabel = (id: string) =>
  later<Answer<LabelOuted>>(route('/api/me/excluded-labels/{label}', id), { method: 'DELETE' }, () => ({ result: { label: id }, rev: 0 }));
/** A crate saved with its rows (`off`, SCENARIOS-DC1b CU20.1). */
export const createCrate = (name: string, conditions: Condition[], off: readonly string[]) => post<{ id: string } & Undo>(route('/api/crates'), { name, conditions, off });
/** One's own crate edited, with the rev its editor read (`rev`, the crate's answer's; SCENARIOS-CS CS1): one changed since is refused
 *  (409, in a crate's words; CS2). None (an editor opened on this device's copy): the server refuses it, as it says. */
export const updateCrate = (id: string, name: string, conditions: Condition[], off: readonly string[], rev: number | undefined) =>
  request<CrateSaved>(route('/api/crates/{id}', id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ name, conditions, off, rev }),
  });
export const deleteCrate = (id: string) => request<{ deleted: string } & Undo>(route('/api/crates/{id}', id), { method: 'DELETE' });
/** `look.covers`: its first records' covers asked too, as many (at most 6; the search crate card's strip). */
/** `look.off`: the crate's own rows being edited (CU20.1), the libraries it leaves out before the switch (`look.without`). */
export const previewCrate = (conditions: Condition[], limit: number, source?: string, look: Omit<CrateLook, 'filter'> & { covers?: number; profile?: boolean; off?: readonly string[] } = {}, offset = 0) => {
  const q = new URLSearchParams({ limit: String(limit) });
  if (offset) q.set('offset', String(offset));
  if (source) q.set('source', source);
  if (look.order) q.set('order', look.order);
  if (look.down) q.set('down', 'true');
  return quietly<{ source: string; total: number; rows: PlaylistRow[]; reasons: ListReason[]; all_back: number; blocked?: ListBlocked; names?: Record<string, CrateName>; covers?: CrateCover[]; profile?: ListProfileData }>(withQuery(route('/api/crates/preview'), `?${q}`), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ conditions, without: look.without ?? [], off: look.off ?? [], ...(look.covers ? { covers: look.covers } : {}), ...(look.profile ? { profile: true } : {}) }),
  });
};
export const getCrates = (source?: string, without?: string[]) =>
  read(
    () => quietly<Crate[]>(withQuery(route('/api/crates'), crateQuery(new URLSearchParams(), source, { without }))),
    () => deviceCrates(source, without),
  );
/** A page of a crate's rows (newest first) and the crate's size. */
/** A crate's own picture (kept as JPEG within 800 px); `round` reads it again after a change. */
export const crateImageUrl = (id: string, round = 0) => withQuery(route('/api/crates/{id}/image', id), round ? `?v=${round}` : '');
/** Sets it: any JPEG, PNG, GIF or WebP, up to 32 MB. */
export const setCrateImage = (id: string, file: Blob) =>
  request<void>(route('/api/crates/{id}/image', id), { method: 'PUT', headers: { 'Content-Type': file.type || 'application/octet-stream' }, body: file });
export const removeCrateImage = (id: string) => request<void>(route('/api/crates/{id}/image', id), { method: 'DELETE' });
/** A crate's favourites toggle, kept on the server for every device. */
/** An own crate's toggle is its Favourite condition (the owner, 2026-11-02: one truth): saved as the crate is, `undo`
 *  its Undo; a built-in's is a setting apart, no Undo (a tap again). */
export const setCrateFavourites = (id: string, favourites: CrateFavourites) =>
  request<{ crate: string; favourites: CrateFavourites; undo?: string | null }>(route('/api/crates/{id}/favourites', id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ favourites }),
  });
/** A crate's favourite albums toggle (decision 0024, amended 2026-10-19), kept on the server for every device. */
export const setCrateFavouriteAlbums = (id: string, favourite_albums: CrateFavourites) =>
  request<{ crate: string; favourite_albums: CrateFavourites; undo?: string | null }>(route('/api/crates/{id}/favourite-albums', id), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ favourite_albums }),
  });
/** What a ranked crate learned not to suggest from what was turned down for it (the owner, 2026-10-23: playlist fit
 *  models), a Trait: AudioMuse styles, artists, CLAP's moods, a tempo band, an energy band (0 to 100). */
export function traitLabel(t: Trait): string {
  if ('name' in t) return t.kind === 'mood' ? t.name.charAt(0).toUpperCase() + t.name.slice(1) : t.name;
  if (t.kind === 'tempo') return `${Math.round(t.lo)}–${Math.round(t.hi)} BPM`;
  return t.hi >= 100 ? 'Energetic' : 'Calm';
}
/** Its fit, as its Not for sheet shows it: every trait learned (whether dismissed), one's own rules (strict), and how
 *  many were turned down. */
export const getCrateFit = (id: string) => quietly<CrateFit>(route('/api/crates/{id}/fit', id));
export const setCrateFit = (id: string, fit: { rules: Condition[]; dismissed: string[] }) =>
  request<void>(route('/api/crates/{id}/fit', id), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(fit) });
/** A crate's exclusions: it leaves them out whatever its conditions and toggles say. Out and back in again are
 *  journaled (Undo); ids the library does not know are passed over. */
export const leaveOutOfCrate = (id: string, source: string, what: Excluding) =>
  post<LeftOutAnswer>(route('/api/crates/{id}/left-out', id), { source, ...what });
export const putBackInCrate = (id: string, source: string, what: Excluding) =>
  request<LeftOutAnswer>(route('/api/crates/{id}/left-out', id), {
    method: 'DELETE',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ source, ...what }),
  });
export const crateLeftOut = (id: string, source?: string) =>
  quietly<CrateLeftOut>(withQuery(route('/api/crates/{id}/left-out', id), follow(source)));
/** Global exclusions (the owner: "every automatic pick"): out of every crate, and never picked by Radio, Autoplay or a
 *  shuffle of the library or the favourites; still played when chosen. Journaled as a crate's are. */
export const excludeTracks = (source: string, ids: string[]) =>
  laterJson<ExcludedChangeAnswer>(route('/api/excluded'), { source, ids }, () => ({ excluded: ids.length, undo: null }));
export const includeTracks = (source: string, ids: string[]) =>
  laterJson<ExcludedChangeAnswer>(route('/api/excluded'), { source, ids }, () => ({ excluded: 0, undo: null }), 'DELETE');
export const excludedRows = (source?: string) => quietly<ExcludedAnswer>(withQuery(route('/api/excluded'), follow(source)));
/** Sets records' own values by hand, for every account (0.13, administrators'; lib/records/recordEdit): a field present sets it,
 *  null puts it back to what Cratarr finds, one absent is left alone. One call for one record or a selection. */
export const setAlbumOverrides = (albums: string[], set: import('../generated/OverrideSet').OverrideSet) =>
  request<SetOverridesAnswer>(route('/api/albums/overrides'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ albums, set }) });
