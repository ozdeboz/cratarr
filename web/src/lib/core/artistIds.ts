// An artist's id for life and how it is asked (W10, C55; lib/records/artistIds holds the rest of an artist's names and chips):
// the id the server serves, by id or by name, whose page Go to artist opens, whom a credit is under, and how a related artist
// opens. Said in core, where the API client asks by it, the lists name it and the player's artist chip opens it. Pure.

/** Cratarr's own artist's id for life, as the server serves it. */
export const isArtistId = (s: string) => /^ar-\d{1,15}$/.test(s);

/** How an artist page asks the server: by id where its subject is one, else by name. */
export const artistAsk = (nameOrId: string): { id: string } | { name: string } => (isArtistId(nameOrId) ? { id: nameOrId } : { name: nameOrId });

/** Whose page Go to artist opens: Bandcamp's preview and a Discover suggestion are Cratarr's; any other source stays its own. */
export const artistSource = (source: string) => (source === 'bandcamp' || source === 'discover' ? 'cratarr' : source);

/** Whom a credit is under: "A feat. B" is A's (the albums are under the main artist). */
export const mainArtist = (artist: string | null | undefined) => artist?.split(/\s+(?:feat\.?|ft\.|featuring)\s+/i)[0].trim() || null;

/** How a related or Beyond artist opens (W10): by their id, their MusicBrainz id, or their name (lib/records/artistIds artistOpen). */
export type ArtistOpen = { id: string } | { mbid: string; name: string } | { name: string };
