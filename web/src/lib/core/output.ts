// Where this device plays, as the preferences keep it (lib/core/prefs output; decisions 0022, 0031): read back by the prefs
// themselves, so core's. Pure, so the tests take it as it is.
/** Where this device plays, as kept (0.12: the media server's player, `remote`, went from Cratarr's mode; one kept
 *  from before plays here again, without a word). Anything else: not an output. */
export const savedOutput = (v: unknown): 'local' | `player:${string}` | null =>
  v === 'local' || v === 'remote' ? 'local' : typeof v === 'string' && v.startsWith('player:') && v.length > 'player:'.length ? (v as `player:${string}`) : null;
