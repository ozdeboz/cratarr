// The places the one record sheet (lib/records/sheet/Record.svelte) opens from, as the owners below it name them. Pure.

/** The places a record opens from (the when-table's `from`, shared/when.json; `label` the server reads as `missing`'s row). */
export const PLACES = ['library', 'artist', 'search', 'work', 'missing', 'label', 'discover', 'crate', 'playlist', 'player', 'downloads', 'incoming', 'problem', 'several', 'device', 'page', 'requests', 'soulseek'] as const;
export type PlaceWord = (typeof PLACES)[number];
