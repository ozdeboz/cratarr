// Which sheet a record opens on (the one record sheet, lib/records/sheet/Record.svelte, or the one it opened before), for
// every opener, the owners below the sheet's among them.
import { reach } from './reach.svelte';
import { OWN } from './sources.svelte';

/** Whether a record of `source` opens on the one sheet: Cratarr's own, while Cratarr answers. Out of reach it opens the sheet
 *  it opens today until the server marks what works away (RS8, RS17: lane A's DC1a part 2; 2026-11-21). */
export const opensRecord = (source: string) => source === OWN && !reach.away;
