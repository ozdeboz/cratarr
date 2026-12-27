// The menus and sheets an owner opens that a higher owner draws (APP-5; the owner, 2026-12-15, A1: "One ui/slots.ts"): each a
// component slot with its props' type beside it, which App.svelte fills as it starts, before anything is drawn. A view draws one
// through a local of the component's own name (`const TrackMenu = slot('TrackMenu')`). Plain: no runes; filled once.
import type { Component, Snippet } from 'svelte';
import type { IconName } from './Icon.svelte';
import type { TrackPlace } from './subjectSheet';
import type { LocalTrack } from '../core/localTrack';
import type { ExportWhat, Link, ListedAlbum, Playlist, ShelfSource, TrackStateView } from '../core/api';
import type { Downloadable } from '../core/app.svelte';
import type { PanelKind } from '../core/prefs.svelte';
import type { PlaceWord } from '../core/recordPlaces';

/** A track the menu is for, when it is not the playing one (a queue row, a playlist row; decision 0023). */
/** `has_versions`: the library holds other recordings of its work (0.10); absent where the list does not say. */
export type MenuTrack = {
  source: string;
  id: string;
  name: string;
  artist: string | null;
  album: string | null;
  album_id: string | null;
  has_versions?: boolean;
  duration_secs?: number | null;
  /** Its record's type, as the answer it was built from sends it (GOTO.2): its Go to names it. */
  album_type?: string | null;
  album_secondary?: string[];
};
/** Where a queue row's track is: `upcoming` (what comes next, 0 = the next) or `previous` (this device's played ones). */
export type QueuePlace = { list: 'upcoming' | 'previous'; at: number };

/** The one track sheet's props (lib/records/TrackMenu). */
export type TrackMenuProps = {
  onclose: () => void;
  track?: MenuTrack | null;
  /** `versions`: its Other versions at once (an album's row's mark, lib/playlists/PlaylistView). */
  start?: 'menu' | 'lists' | 'versions' | 'feel';
  queue?: QueuePlace | null;
  /** Opened from a component over the whole page (the full player): its playlists' step offers the Playlists page. */
  onplaylists?: (() => void) | null;
  /** Opened on a list one can take it out of: Remove from a playlist, Exclude from a crate (the track, its album), as
   *  a swipe left does there (the owner, 2026-10-19). */
  outs?: { label: string; icon: IconName; run: () => void }[];
  /** A track asked for of one's own player (0.10): the user who asked, whose tracks may be accepted at once. */
  asker?: string | null;
  /** Opened in a crate (its id): its artists Not in this crate (0.10, decision 0083). */
  crate?: string | null;
  /** Where it opens from, as its opener says it (SCENARIOS-DC1b TK2's `from` and `in`). None: what plays and a queue row from the
   *  player, a crate's row from its crate, else as a search's. */
  opened?: TrackPlace | null;
  /** A playlist's line with no playable file (TK8): its sheet is its line's, by the line's own id. */
  line?: { playlist: string; entry: string } | null;
  /** A heart's sheet (TK1): the Excludes of the place it was pressed in, its Feel step's only. */
  feelOuts?: { label: string; icon: IconName; run: () => void }[];
  /** Opened from a list: that list played from this track, its Play from here (SCENARIOS-HP HP12; a row's tap plays the
   *  track alone). None elsewhere. */
  startHere?: (() => void) | null;
};

/** Its props (lib/records/RowHeart: a track row's heart; `outs`, the Excludes of the place it shows in, for the Feel
 *  step its long-press opens). */
export type RowHeartProps = {
  source: string;
  id: string;
  name: string;
  artist?: string | null;
  /** Its record (its sheet's cover). */
  album?: string | null;
  outs?: TrackMenuProps['feelOuts'];
  onopen: () => void;
};

/** Its props (lib/shell/SubjectMenu). */
export type SubjectMenuProps = { subject: string; onclose: () => void; /** A word's record (lib/crates/CrateMenu). */ from?: { album: string; words: string[] } | null };

/** Its props (lib/visuals/VisualsAutoSheet). */
export type VisualsAutoSheetProps = { onclose: () => void };
/** Its props (lib/visuals/BandSheet: the bands' settings, from the full player's band meter). */
export type BandSheetProps = { onclose: () => void };

/** Its props (lib/shell/SelectionMenu). */
export type SelectionMenuProps = {
  title: string;
  tracks: LocalTrack[];
  chips?: string[] | null;
  /** Go to album: a record's tracks in a list. */
  album?: (() => void) | null;
  /** The record's type, as its rows have it (GOTO.3): its Go to names it. */
  albumType?: string | null;
  albumSecondary?: string[];
  /** Out of the list it is opened in (a crate's Exclude from, Exclude album from), beside Exclude everywhere. */
  outs?: { label: string; icon: IconName; run: () => void }[];
  extra?: Snippet<[() => void]>;
  /** Closed without an action (back, a tap outside, its ✕). */
  onclose: () => void;
  /** Closed by an action done to them (SCENARIOS-SR SR3: what ends a selection); where none is given, as `onclose`. */
  ondone?: () => void;
};

/** Its props (lib/playlists/DownloadStep). */
export type DownloadStepProps = {
  /** As files; null: none (nothing the server can export). */
  what: ExportWhat | null;
  /** To this device: its tracks as the app keeps them; null while not known, or where it cannot (the browser). */
  tracks?: Downloadable[] | null;
  onclose: () => void;
};

/** Its props (lib/records/AlbumMenu). */
export type AlbumMenuProps = {
  source: string;
  album: Pick<ListedAlbum, 'id' | 'title' | 'artist'> & Partial<ListedAlbum>;
  /** Its cover; the server's cover of the album when not given. */
  cover?: string | null;
  /** Its tracks in play order and its genres, when the opener has them (the panel); else read as the menu opens. */
  tracks?: LocalTrack[] | null;
  genres?: string[] | null;
  /** View in the panel (not from the panel showing it). */
  viewable?: boolean;
  /** A record not had (W9, lib/recordNotHad): only what needs no copy of it; no heart, no large actions. */
  /** The step it opens on: the entries, or straight at the playlists. */
  start?: 'menu' | 'lists';
  /** Its resume point was removed here (the panel's Resume goes too). */
  onresumegone?: () => void;
  onclose: () => void;
};

/** Its props (lib/records/BandcampAlbumMenu). */
export type BandcampAlbumMenuProps = {
  album: { id: string; title: string; artist: string | null };
  /** Its previews as the panel lists them: what plays and queues. */
  tracks?: LocalTrack[];
  onclose: () => void;
};

/** Its props (lib/records/RecordEdit). */
export type RecordEditProps = {
  source: string;
  albums: ListedAlbum[];
  /** The year's versions while none is chosen (VR39): offered as choices in Year. */
  yearVersions?: readonly { value: number | null; by: readonly string[] }[];
  onclose: () => void;
};

/** A question the list asks once the menu has closed (lib/ui/ConfirmSheet): Delete's, Move's. */
export type Ask = { title: string; text?: string | null; label: string; icon: IconName; go: () => void };
/** An album ticked on the shelf, with its server's list (lib/library/AlbumShelf). */
export type TickedAlbum = { s: ShelfSource; a: ListedAlbum };
/** Its props (lib/files/SeveralAlbums). */
export type SeveralAlbumsProps = { list: TickedAlbum[]; tracks: LocalTrack[]; close: () => void; onask: (ask: Ask) => void; onedit: (albums: ListedAlbum[]) => void };

/** One stop of a Work through: an album, its missing tracks one after another (`missing`: how many the report names);
 *  or one track of it to replace (`replace`: its song id, a damaged file). */
export type ThroughStop = { source: string; album: string; title: string; missing: number; replace: string | null };
/** Its props (lib/health/ReplaceTrackSheet). */
export type ReplaceTrackSheetProps = {
  source: string;
  album: { id: string; title: string };
  replace?: { source: string; id: string } | null;
  start?: string | null;
  through?: { stops: ThroughStop[]; total: number } | null;
  onclose: () => void;
};

/** A playlist as its menu takes it. */
export type PlaylistItem = { id: string; name: string; count: number; dead: number; links?: Link[]; spoken?: string[]; owner?: string; shared?: boolean; mine?: boolean };
/** Its props (lib/playlists/PlaylistMenu). */
export type PlaylistMenuProps = {
  /** One or more (in the order ticked). */
  playlists: PlaylistItem[];
  /** Straight to Delete's confirmation (the edit bar's trash). */
  start?: 'menu' | 'delete';
  onclose: () => void;
  onrenamed?: (from: string, to: string) => void;
  ondeleted?: (id: string) => void;
  /** Its panel's Edit (the owner, 2026-11-03: in the menu too), where the panel shows the playlist. */
  onedit?: (() => void) | null;
  /** Its tracks, for Download… to this device (in the app, by an opener that has its rows: one playlist viewed); else
   *  asked for. */
  downloadable?: Downloadable[] | null;
  /** The server its tracks are kept from (Sync to this device, decision 0038), given with `downloadable`; else as the
   *  rows asked for say. */
  keepFrom?: string | null;
};

/** Where a list shows as a table (decision 0042), the key the owner's own order of its columns is kept under (the table's
 *  `saved_as`). */
export type ColumnKind = 'tracks' | 'albums' | 'playlists' | 'composers';
/** A list's order shown in View when it is not a page's (the panel's track list); `columns`: its columns where it is
 *  wide enough for any (decision 0042), the ones shown now and the ones it has values for. */
export type ListOrder = {
  fields: { value: string; label: string }[];
  value: string;
  down: boolean;
  set: (value: string, down: boolean) => void;
  columns?: { kind: ColumnKind; shown: readonly string[]; offered: readonly string[] };
  /** A crate's: as records or as tracks (0.10, lib/crates/crateRecords), its own choice. */
  view?: { value: 'records' | 'tracks'; set: (v: 'records' | 'tracks') => void };
};
/** The page's own button at the pill's end: a + where it makes something, or with things ticked their menu (⋮). */
/** `progress`: a ring around the icon, 0 to 1, while work goes on (the Downloads page's sync, decision 0038). */
/** The page's own button in its pill. `progress` (0 to 1; null while nothing runs): work it starts and shows, ringed on
 *  the button and unfolded in the pill after a tap (lib/shell/ContentControls); `line`: what that work is at, said there,
 *  also once it ended; `level`: its bar then (0 to 1; full where none). */
export type PageAction = {
  icon: IconName;
  label: string;
  run: () => void;
  progress?: number | null;
  line?: string | null;
  level?: number | null;
  /** Something new behind it, a dot on its corner (Settings' About: What's New not seen, UC03). */
  dot?: boolean;
};
/** A page's mode, a button that stays lit while on, left of its own button (Playlists' Quick add, 0.9.18). */
export type PageMode = { icon: IconName; label: string; on: boolean; toggle: () => void };
/** Its props (lib/shell/ContentControls). */
export type ContentControlsProps = {
  /** The page it is on (its search, its own filters and View), or null in the panel. */
  page?: string | null;
  /** The page is not shown yet (lib/ui/Hold): its tools wait for it, all but the search, which opens at once (APP-7). */
  waits?: boolean;
  /** The page's own button, where App says whose (lib/ui/Hold, 0.9.8: the shown page's while the next one is held);
   *  absent, the page that set it last (pageView.action). */
  action?: PageAction | null;
  view?: boolean;
  /** The panel list's order, for its View. */
  order?: ListOrder | null;
  /** The panel list's tempos, for its filter's tempo selector (decision 0041). */
  tempos?: readonly (number | null | undefined)[] | null;
  /** The filter's button; not on local mode's pages (decision 0052), which have only their search. */
  filter?: boolean;
  /** In the panel: the kind of list it shows, whose filter is remembered (decision 0060). */
  kind?: PanelKind | null;
  /** In the panel: how many of its list the filter lets through, of how many. */
  counted?: { shown: number; total: number; pending?: boolean } | null;
  /** A panel's own filter and View (Insights' sheets): the buttons open these instead of the lists' sheets; `filterLit`:
   *  whether its filter leaves something out. */
  onfilter?: (() => void) | null;
  /** In a panel over its page (a phone): the page whose search it carries, so the search is there with the page
   *  hidden; beside the page (the page's pill shows it) none, so it is never there twice (the owner, 2026-10-25). */
  search?: string | null;
  onview?: (() => void) | null;
  filterLit?: boolean | null;
  /** Buttons of the list's own on the pill's glass, after its tools (a panel's heart and menu once its action row has
   *  scrolled away, the owner 2026-11-02; a panel's own buttons, Select and Reset among them: the top bar's glass, one
   *  rule on every page, plans.md 0.19). */
  extra?: Snippet | null;
  /** A panel's mode in the pill's mode slot, after its own buttons and before its action (Settings' Basic or Advanced);
   *  absent, the page's (pageView.mode). */
  mode?: PageMode | null;
};

/** Its props (lib/records/sheet/Record). */
export type RecordSheetProps = {
  /** The record, by its id (`al-<n>`). */
  id: string;
  /** The place it opens from (the when-table's `from`), and the record's own page's opener. */
  from: PlaceWord;
  opener?: PlaceWord;
  /** What its opener shows of it, for the Head until the entity comes (LV7). */
  title?: string;
  credit?: string | null;
  /** 'cover': straight on Change cover (Health's records without one). 'save': straight on Save to a main library (Approve on a
   *  request that waits for an administrator). */
  start?: 'menu' | 'cover' | 'save';
  /** The place's own addition (a crate's tracks of it), drawn as its Context section. */
  context?: Snippet | null;
  /** A copy left its library (moved, replaced or deleted): its opener's list kept true. */
  ongone?: () => void;
  /** A move's or a delete's Undo went through. */
  onundone?: () => void;
  /** Its resume point was removed here (its page's Resume goes too). */
  onresumegone?: () => void;
  onclose: () => void;
};

/** Add to playlist's steps (lib/playlists/PlaylistsStep): the menu, the playlists, the question when one holds some. */
export type ToPlaylistStep = 'menu' | 'lists' | 'again';
/** Several tracks on their way to a playlist as the steps and the adding take them (lib/records/tracksToPlaylist). */
export interface ToPlaylist {
  readonly source: () => string;
  readonly ids: () => string[];
  /** What they are, for the sheet's words ("this album"). */
  readonly whole: string;
  states: Record<string, TrackStateView>;
  /** The playlist they are going into: one at a time. */
  adding: string | null;
  /** The playlist that holds some already, while the sheet asks. */
  again: { p: Playlist; already: number; of: number } | null;
  ask: (list: string[]) => void;
  readonly playlists: TrackStateView['playlists'];
  readonly known: boolean;
  member: (id: string, p: Playlist) => boolean;
  holds: (p: Playlist) => boolean;
}

/** Its props (lib/playlists/PlaylistsStep). */
export type PlaylistsStepProps = { to: ToPlaylist; step: ToPlaylistStep; onclose: () => void };

type Slots = {
  TrackMenu: Component<TrackMenuProps>;
  SubjectMenu: Component<SubjectMenuProps>;
  VisualsAutoSheet: Component<VisualsAutoSheetProps>;
  BandSheet: Component<BandSheetProps>;
  SelectionMenu: Component<SelectionMenuProps>;
  DownloadStep: Component<DownloadStepProps>;
  AlbumMenu: Component<AlbumMenuProps>;
  BandcampAlbumMenu: Component<BandcampAlbumMenuProps>;
  RecordEdit: Component<RecordEditProps>;
  SeveralAlbums: Component<SeveralAlbumsProps>;
  ReplaceTrackSheet: Component<ReplaceTrackSheetProps>;
  PlaylistMenu: Component<PlaylistMenuProps>;
  /** Search's results from every page's search (lib/search/GlobalResults): it takes no props. */
  GlobalResults: Component;
  ContentControls: Component<ContentControlsProps>;
  RecordSheet: Component<RecordSheetProps>;
  PlaylistsStep: Component<PlaylistsStepProps>;
  RowHeart: Component<RowHeartProps>;
};
const filled: Partial<Slots> = {};

/** App.svelte fills every slot as it starts. */
export function fillSlots(given: Slots) {
  Object.assign(filled, given);
}

/** A slot's component, filled by App.svelte before anything was drawn. */
export function slot<K extends keyof Slots>(name: K): Slots[K] {
  const c = filled[name];
  if (!c) throw new Error(`The ${name} slot is empty: App.svelte fills the slots as it starts`);
  return c as Slots[K];
}
