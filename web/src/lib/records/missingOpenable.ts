// What opening a record not had takes (lib/listening/missingRows holds the rows' keys and lines), for lib/library/albums'
// openNotHad: its record where one holds it, else what the sources know it by. For the artist page and Discover's list. Pure.
import type { MissingAlbum } from '../core/api';
import type { Openable } from '../library/openRecord';

/** What opening it takes: its record where one holds it, else what the sources know it by. */
export const missingOpenable = (m: MissingAlbum): Openable => ({
  record: m.id ?? null,
  release_group: m.release_group ?? null,
  discogs_master: m.discogs_master ?? null,
  discogs_release: m.discogs_release ?? null,
  title: m.title,
  artist: m.credit,
  year: m.year,
  bandcamp: m.bandcamp ?? null,
});
