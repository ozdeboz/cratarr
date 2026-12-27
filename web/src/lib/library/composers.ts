// The Library's composers (0.10, lib/classical), pure so the tests take them as they are.
import type { ArtistPicture } from '../generated/ArtistPicture';
import { arranged } from '../wasm/order';

/** A composer as Cratarr lists them (GET /api/classical/composers). */
export type Composer = { key: string; name: string; sort_name?: string | null; records: number; photo?: string | null; /** An album artist here: their one picture (PIC.2); `photo` its address. */ picture?: ArtistPicture };

/** The composers in the order chosen (lib/library/ComposerList; lib/wasm/order): by their sort name (Bach, Johann Sebastian), as a
 *  library's index reads, or by how many records (fewest first; turned round, most first), those with as many by name either way. */
export function composersInOrder(list: readonly Composer[], order: 'name' | 'records', down: boolean): Composer[] {
  const title = (c: Composer) => c.sort_name || c.name;
  if (order === 'name') return arranged(list, 'title', down, (c) => ({ title: title(c), id: c.key }));
  return arranged(list, 'value', false, (c) => ({ value: down ? -c.records : c.records, title: title(c), id: c.key }));
}
