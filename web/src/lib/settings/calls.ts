import { route, withQuery } from '../core/route';
import { post, putJson, quietly, request, type AboutAnswer, type AccountDevice, type AccountView, type AcoustidSetting, type ApiKey, type CatalogueStatus, type DirectorySettings, type DiscogsSetting, type FitSummary, type FolderListing, type FolderStatus, type HomeAssistantAnswer, type ImportNow, type ImportRequest, type ImportSources, type ImportStarted, type ImportUndoneAnswer, type KeysAnswer, type LidarrView, type LidarrConfig, type MusicBrainzStatus, type NamingView, type NewKeyAnswer, type Permissions, type PlayOnSettings, type PlayOnSettingsView, type RestartAnswer, type SettingsView, type SignInRequired, type SlskdSetting, type SubsonicAccounts, type UsersAnswer, type TagRules, type SourceConfig, type SourceView, type LastFmWhat, type ImportedFrom, type DeleteResult, asJson, albumPath, type VisualsSnapshot } from '../core/api';
import type { ConnectSpotifyAnswer } from '../generated/ConnectSpotifyAnswer';
import type { HistoryRemoved } from '../generated/HistoryRemoved';
import type { LastFmAnswer } from '../generated/LastFmAnswer';
import type { LastfmServerKeyAnswer } from '../generated/LastfmServerKeyAnswer';
import type { LastfmUndone } from '../generated/LastfmUndone';
import type { LidarrOptions } from '../generated/LidarrOptions';
import type { ListenBrainzKeptAnswer } from '../generated/ListenBrainzKeptAnswer';
import type { LogLevels } from '../generated/LogLevels';
import type { PlayerDelayAnswer } from '../generated/PlayerDelayAnswer';
import type { PlayerSharedAnswer } from '../generated/PlayerSharedAnswer';
import type { ScrobbleLastFmAnswer } from '../generated/ScrobbleLastFmAnswer';
import type { ScrobbleListenBrainzAnswer } from '../generated/ScrobbleListenBrainzAnswer';
import type { SourcesAnswer } from '../generated/SourcesAnswer';
import type { SpotifySynced } from '../generated/SpotifySynced';
import type { Started } from '../generated/Started';
import type { SuggestedFoldersAnswer } from '../generated/SuggestedFoldersAnswer';
import type { UndoFileImportAnswer } from '../generated/UndoFileImportAnswer';
import type { UndoListenBrainzAnswer } from '../generated/UndoListenBrainzAnswer';
import type { WhatsNewSeenAnswer } from '../generated/WhatsNewSeenAnswer';
import type { ConnectionStates } from './connectionStates';
import type { Floor } from '../requests/room';
import type { BackgroundSetting, BandcampSetting } from './serverSwitches';


/** What is logged by area now: the areas, the levels, each area raised for a while (`now`), until when (epoch ms). */

export const getLogLevels = () => quietly<LogLevels>(route('/api/diagnostics/levels'));
export const setLogLevels = (areas: Record<string, string>, hours: number) =>
  request<LogLevels>(route('/api/diagnostics/levels'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ areas, hours }) });
/** Play On's settings: the webhooks, and the Kodis Cratarr plays on (each password never comes back: whether one is set). */
export const getPlayOnSettings = () => request<PlayOnSettingsView>(route('/api/players/settings'));
export const savePlayOnSettings = (s: PlayOnSettings) =>
  request<PlayOnSettingsView>(route('/api/players/settings'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(s) });
/** A player's speaker delay (sync play, decision 0037), 0 to 500 ms. */
export const setPlayerDelay = (name: string, ms: number) =>
  request<PlayerDelayAnswer>(route('/api/players/{name}/delay', name), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ms }),
  });
/** One's own device shared with everyone on this Cratarr, for Play On, or not (0.9.8). */
export const setPlayerShared = (name: string, shared: boolean) =>
  request<PlayerSharedAnswer>(route('/api/players/{name}/shared', name), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ shared }),
  });
export const getCrateFits = () => quietly<FitSummary[]>(route('/api/crates/fits'));
/** Measure a template as typed; without one, the template in use. */
export const checkNaming = (template?: string) =>
  quietly<NamingView>(withQuery(route('/api/settings/naming'), template === undefined ? '' : `?template=${encodeURIComponent(template)}`));
export const getSettings = () => request<SettingsView>(route('/api/settings'));
export const getCatalogue = () => quietly<CatalogueStatus>(route('/api/catalogue'));
/** Folders, chosen and shown (decision 0044): a folder in the browser, with how much audio is in it (`more`: past the
 *  count) and whether Cratarr can write there; at a place (`path` null: the top, Cratarr's mounts), `parent` null: up is
 *  the top. */
export const browseFolders = (path?: string | null) =>
  request<FolderListing>(withQuery(route('/api/folders'), path ? `?path=${encodeURIComponent(path)}` : ''));
/** A chosen folder's row: whether it is there and writable, its disk's free bytes, and the tracks Cratarr knows in it. */
export const folderStatus = (path: string) => quietly<FolderStatus>(withQuery(route('/api/folders/status'), `?path=${encodeURIComponent(path)}`));
/** Music folders Cratarr found that are not chosen yet. */
export const suggestedFolders = () => quietly<SuggestedFoldersAnswer>(route('/api/folders/suggested'));
export const getSubsonicAccounts = () => quietly<SubsonicAccounts>(route('/api/subsonic/accounts'));
/** The first account; refused once one exists. */

export const createSubsonicAccount = (username: string, password: string) =>
  post<SubsonicAccounts>(route('/api/subsonic/accounts'), { username, password });
export const changeSubsonicPassword = (username: string, current: string, password: string) =>
  post<SubsonicAccounts>(route('/api/subsonic/password'), { username, current, password });
/** Sign-in everywhere (decision 0043): whether every request needs a sign-in, and switching it (the password again). */

export const getSignInRequired = () => quietly<SignInRequired>(route('/api/auth/required'));
export const setSignInRequired = (on: boolean, password: string) =>
  request<SignInRequired>(route('/api/auth/required'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ on, password }) });
/** An API key (decision 0043), for what cannot sign in on a page (Home Assistant): never the key itself. Since
 *  decision 0051 it acts for its owner, and only reads (`read`) or also plays and changes (`control`); kept with what
 *  uses it (`purpose`, the owner, 2026-10-24: under Connections, not Authentication). */
/** A new key: `key` is shown in this answer only, never again. */

export const newApiKey = (name: string, password: string, owner?: string, scope?: ApiKey['scope'], purpose?: NonNullable<ApiKey['purpose']>) =>
  post<NewKeyAnswer>(route('/api/auth/keys'), { name, password, owner, scope, purpose });
/** Every key (an administrator's list); what uses each is its `purpose`. */

export const getApiKeys = () => quietly<KeysAnswer>(route('/api/auth/keys'));
/** Connections' Home Assistant: its keys (their last use is when it last called) and the weather it last told. */

export const getHomeAssistant = () => quietly<HomeAssistantAnswer>(route('/api/connections/home-assistant'));
/** Home Assistant switched on or off: off, its keys are kept but refused. */

export const setHomeAssistantOn = (on: boolean) => putJson(route('/api/connections/home-assistant'), { on });
/** A device that belongs to an account (it plays only on its own, decision 0051): `id` is its player's name. One that is
 *  connected, or a Kodi (removed under Players), is not taken away. */
/** Whether a device can be taken away now. */

export const removable = (d: AccountDevice) => !d.online && d.kind !== 'kodi';
/** Ends one of one's own sign-ins, or takes one of one's own devices away. */
export const endMySession = (id: string) => request<void>(route('/api/me/sessions/{id}', id), { method: 'DELETE' });
export const removeMyDevice = (id: string) => request<void>(route('/api/me/devices/{id}', id), { method: 'DELETE' });
/** About Cratarr: its version, since when it runs, its licence (SPDX) and where its source is. */
export const getAbout = () => quietly<AboutAnswer>(route('/api/about'));
/** What's New (UC02, UC03): what this account has not seen, newest first (lib/settings/whatsNewRule); marked seen up to a version. */
export const getWhatsNew = () => quietly<import('../settings/whatsNewRule').WhatsNew>(route('/api/whats-new'));
export const whatsNewSeen = (version: string) => post<WhatsNewSeenAnswer>(route('/api/whats-new/seen'), { version });
/** Cratarr restarted (0.9.6; its administrators'): it answers, then stops as `docker stop` stops it, and Docker's
 *  restart policy starts it again. */
export const restartServer = () => post<RestartAnswer>(route('/api/server/restart'), {});
/** Whether the server answers at all (its health), as a restart waits for it to be back. */
export async function serverAnswers(): Promise<boolean> {
  try {
    return (await fetch(route('/api/health'), { cache: 'no-store' })).ok;
  } catch {
    return false;
  }
}
/** Their own password for OpenSubsonic apps, whose sign-in needs the password itself (a directory never gives it): set with
 *  the password they sign in with (`current`), a lasting way in being more than a page left open may make. */
export const setAppPassword = (current: string, password: string) =>
  request<void>(route('/api/me/subsonic-password'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ current, password }) });
/** Every user, for the administrators' Users panel: their profile, permissions, devices, sign-ins. `directory`: an
 *  account from the directory (its name and role set there); else Cratarr's own (decision 0051, amended 2026-10-19). */
export const getUsers = () => request<UsersAnswer>(route('/api/users')).then((r) => r.users);
/** A Cratarr account of its own (the first one there is administers, whatever is asked). */
export const createUser = (name: string, password: string, admin: boolean) => post<AccountView>(route('/api/users'), { name, password, admin });
/** A Cratarr account's role (never one's own, never the last active administrator's). */
export const setUserRole = (name: string, admin: boolean) => putJson(route('/api/users/{name}/role', name), { admin });
/** A Cratarr account's new password, set by an administrator; its other sign-ins end. */
export const setUserPassword = (name: string, password: string) => putJson(route('/api/users/{name}/password', name), { password });
/** A user's room in GB (AL01, OQ-R5: decimals taken, kept in bytes), set by an administrator. */
export const setUserRoom = (name: string, gb: number) => putJson(route('/api/users/{name}/room', name), { gb });
/** A Cratarr account switched off (its data kept, its sign-ins ended) or on again. */
export const setUserActive = (name: string, active: boolean) => putJson(route('/api/users/{name}/active', name), { active });
/** One's own password, for a Cratarr account (it is its OpenSubsonic one too). */
export const changeOwnPassword = (current: string, password: string) => putJson(route('/api/me/password'), { current, password });
export const setPermissions = (name: string, p: Permissions) =>
  request<void>(route('/api/users/{name}/permissions', name), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(p) });
/** Ends a user's sign-in (an administrator, or the user themselves). */
export const endSession = (name: string, id: string) =>
  request<void>(route('/api/users/{name}/sessions/{id}', name, id), { method: 'DELETE' });
/** Takes a device from a user: it plays for nobody until it signs in again. */
export const removeDevice = (name: string, id: string) =>
  request<void>(route('/api/users/{name}/devices/{id}', name, id), { method: 'DELETE' });
export const revokeApiKey = (id: string) => request<void>(route('/api/auth/keys/{id}', id), { method: 'DELETE' });
export const getDirectory = () => quietly<DirectorySettings>(route('/api/auth/ldap'));
/** Importing an account's plays, favourites, ratings and added dates from a server into a Subsonic account. */
export const getImportSources = () => quietly<ImportSources>(route('/api/subsonic/import/sources'));
/** The import running now, or the last one. */
export const getImport = () => quietly<ImportNow>(route('/api/subsonic/import'));
export const startImport = (r: ImportRequest) => post<ImportStarted>(route('/api/subsonic/import'), r);
/** An import from a server undone as a whole (decision 0067): what it took back. */
export const undoImport = (source: string, user: string, account: string) =>
  request<ImportUndoneAnswer>(route('/api/subsonic/import'), { method: 'DELETE', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ source, user, account }) });
/** The saved Lidarr's quality and metadata profiles ([id, name]) and root folders: Want's choices on its page. */
export const getLidarrOptions = () => quietly<LidarrOptions>(route('/api/settings/lidarr/options'));
/** The server's own Last.fm key for Discover (artists like each account's own most played, decision 0069 amended): in
 *  use, and saved here (else the container's LASTFM_API_KEY gives it). The key itself is never sent. */
/** `set`: in use (false while switched off); `saved`: a key kept; `enabled`: switched on (0.9.6). */
export const getLastfmServerKey = () => quietly<LastfmServerKeyAnswer>(route('/api/settings/lastfm'));
/** Switched on or off, the key kept (0.9.6: off, no Discover artists from it). */
export const setLastfmEnabled = (enabled: boolean) => putJson(route('/api/settings/lastfm'), { enabled });
/** The server's own Last.fm key saved at once; an empty one takes it away. */
export const setLastfmServerKey = (key: string) => putJson(route('/api/settings/lastfm'), { key });
export const getDiscogs = () => quietly<DiscogsSetting>(route('/api/settings/discogs'));
export const setDiscogs = (key: string, secret: string) =>
  request<DiscogsSetting>(route('/api/settings/discogs'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key, secret }) });
/** Switched on or off, the keys kept (0.9.6: off, Discogs is asked nothing). */
export const setDiscogsEnabled = (enabled: boolean) =>
  request<DiscogsSetting>(route('/api/settings/discogs'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ enabled }) });
export const getSlskd = () => quietly<SlskdSetting>(route('/api/settings/slskd'));
/** Saved at once; without a key the kept one stays, an empty address takes it away. */
export const setSlskd = (s: { url: string; key?: string; folder: string }) =>
  request<SlskdSetting>(route('/api/settings/slskd'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(s) });
/** Switched on or off, the key kept (0.9.8: off, slskd is asked nothing). */
export const setSlskdEnabled = (enabled: boolean) =>
  request<SlskdSetting>(route('/api/settings/slskd'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ enabled }) });
/** The disk floor (AL03; administrators'), as just read against the disks users' music lands on. */
export const getFloor = () => request<Floor>(route('/api/settings/floor'));
/** The floor set, in GB from 0: the answer is the floor read again. */
export const setFloor = (gb: number) =>
  request<Floor>(route('/api/settings/floor'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ gb }) });
export const getAcoustid = () => quietly<AcoustidSetting>(route('/api/settings/acoustid'));
export const setAcoustid = (key: string) =>
  request<AcoustidSetting>(route('/api/settings/acoustid'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
export const getMusicBrainz = () => quietly<MusicBrainzStatus>(route('/api/settings/musicbrainz'));
/** Settings › Connections' state words: each service with Health's own word for its row (T-HS01-10, lib/settings/connectionStates). */
export const getConnectionStates = () => request<ConnectionStates>(route('/api/settings/connections/state'));
/** Every source the server asks (EQ1, lib/settings/sources): its switch and its pace now. */
export const getSources = () => quietly<SourcesAnswer>(route('/api/settings/sources'));
/** A source switched on or off, whichever it is (EQ1): every source as it is now. */
export const setSourceOn = (name: string, on: boolean) =>
  request<SourcesAnswer>(route('/api/settings/sources/{name}', name), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ enabled: on }),
  });
/** Switched on or off (off: no background passes, and Find more music, Renumber and artist lookups say so). */
export const setMusicBrainzEnabled = (enabled: boolean) =>
  request<MusicBrainzStatus>(route('/api/settings/musicbrainz'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ enabled }) });
/** Bandcamp switched on or off, and until when it is left alone after its browser check (O4; on again lifts that, V8): an
 *  administrator's (lib/settings/serverSwitches). */
export const getBandcamp = () => quietly<BandcampSetting>(route('/api/settings/bandcamp'));
export const setBandcampEnabled = (enabled: boolean) =>
  request<import('../settings/serverSwitches').BandcampSetting>(route('/api/settings/bandcamp'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ enabled }) });
/** Whether Cratarr reads outside services in the background (O5): off is "Pause background reading". An administrator's. */
export const getBackground = () => quietly<BackgroundSetting>(route('/api/settings/background'));
export const setBackground = (s: import('../settings/serverSwitches').BackgroundSetting) =>
  request<import('../settings/serverSwitches').BackgroundSetting>(route('/api/settings/background'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(s) });
/** Check a Lidarr as filled in; nothing is saved. Null for a blank address. */
export const previewLidarr = (draft: LidarrConfig) => post<LidarrView | null>(route('/api/settings/lidarr'), draft);
/** `lidarr` left out: keep the saved one. */
export const saveSettings = (
  sources: SourceConfig[],
  extra: { tag_rules: TagRules; lidarr?: LidarrConfig; trash_days: number; naming?: string },
) =>
  request<SettingsView>(route('/api/settings'), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ sources, ...extra }),
  });
/** One source as it is being filled in: status, choices and libraries, nothing saved. */
export const previewSource = (source: SourceConfig) => post<SourceView>(route('/api/settings/preview'), { source });
/** A ListenBrainz user's listens into the asking account's history (decisions 0064 and 0067), as a task. */
/** The ListenBrainz user the account imported from last (kept on the server). */
export const getListenBrainzKept = () => quietly<ListenBrainzKeptAnswer>(route('/api/history/listenbrainz'));
export const importListenBrainz = (user: string) => post<Started>(route('/api/history/listenbrainz'), { user });
/** What importing them would bring, nothing written. */
export const previewListenBrainz = (user: string) => post<Started>(route('/api/history/listenbrainz/preview'), { user });
export const getLastFm = () => quietly<LastFmAnswer>(route('/api/history/lastfm'));
/** What a Last.fm import brings (0.9.2, LastFmWhat): its scrobbles, its loved tracks; un-loved ones stop being favourites
 *  only when asked. */
export const importLastFm = (user: string, key?: string, what?: LastFmWhat) => post<Started>(route('/api/history/lastfm'), { user, key, what });
export const previewLastFm = (user: string, key?: string, what?: LastFmWhat) => post<Started>(route('/api/history/lastfm/preview'), { user, key, what });
export const undoLastFm = (user: string) =>
  request<LastfmUndone>(route('/api/history/lastfm'), { method: 'DELETE', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ user }) });
export const importFile = (file: File, preview: boolean) =>
  request<Started>(withQuery(route('/api/import/file'), `?${new URLSearchParams({ name: file.name, preview: String(preview) })}`), { method: 'POST', body: file });
export const undoFileImport = (from: ImportedFrom) => request<UndoFileImportAnswer>(withQuery(route('/api/import/file'), `?${new URLSearchParams({ from })}`), { method: 'DELETE' });
/** ListenBrainz connected with the user token from its settings page (checked there first). */
export const scrobbleListenBrainz = (token: string) => post<ScrobbleListenBrainzAnswer>(route('/api/scrobble/listenbrainz'), { token });
/** Last.fm's API key and shared secret kept; the answer is Last.fm's sign-in page, which comes back to `callback`. */
export const scrobbleLastFm = (api_key: string, api_secret: string, callback: string, app: boolean) =>
  post<ScrobbleLastFmAnswer>(route('/api/scrobble/lastfm'), { api_key, api_secret, callback, app });
/** A listening service switched on or off, its sign-in kept. */
export const setScrobbleOn = (target: string, on: boolean) =>
  putJson(route('/api/scrobble/{target}', target), { on });
export const forgetScrobble = (target: string) => request<void>(route('/api/scrobble/{target}', target), { method: 'DELETE' });
/** Every listen imported from ListenBrainz out of the asking account's history again: how many. */
export const undoListenBrainz = () => request<UndoListenBrainzAnswer>(route('/api/history/listenbrainz'), { method: 'DELETE' });
/** Delete a record's copy in someone's own music from the Users panel: an administrator's, only there. */
export const deleteOwnAlbum = (source: string, album: string, from: string) => request<DeleteResult>(route('/api/albums/{source}/{album}/delete-own', source, album), asJson({ from }));
export const getVisualsSnapshots = () => quietly<VisualsSnapshot[]>(route('/api/visuals/snapshots'));
/** The account's play history deleted, and what was learned from it (0.9.5): how many plays went. */

export const deleteHistory = () => request<HistoryRemoved>(route('/api/me/history'), { method: 'DELETE' });
/** The account's own Spotify app (its Client ID); empty forgets it, and disconnects. */
export const setSpotifyClient = (client_id: string) =>
  request<void>(route('/api/spotify/client'), { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ client_id }) });
/** Spotify's consent page, which comes back to `callback` (in the app, on to the app). */
export const connectSpotify = (callback: string, app: boolean) => post<ConnectSpotifyAnswer>(route('/api/spotify/connect'), { callback, app });
/** The live connection forgotten; an uploaded export's lists show again. */
export const disconnectSpotify = () => request<void>(route('/api/spotify'), { method: 'DELETE' });
export const syncSpotify = () => post<SpotifySynced>(route('/api/spotify/sync'), {});
/** The uploaded export's lists forgotten (its listens stay, undone in Import). */
export const forgetSpotifyImport = () => request<void>(route('/api/spotify/import'), { method: 'DELETE' });
