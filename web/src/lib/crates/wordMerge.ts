// A word's own actions in its crate's menu (lib/crates/CrateMenu: a genre's, a style's, a mood's or a tag's crate): its spelling
// merged into another everywhere, taken off one record, and who says it. The library's (lib/library/words), handed down as
// App.svelte starts, so crates reads them without reaching up to the library.
import type { WordKind, WordSource } from '../core/api';

export type WordMerge = {
  /** Its spelling becomes `into` everywhere; whether it did (a failure is said). */
  merge: (k: WordKind, from: string, into: string) => Promise<boolean>;
  /** A kind's field in a record's hand words. */
  fieldOf: (k: WordKind) => 'genres' | 'styles' | 'moods' | 'tags';
  /** Who says a word, strongest first: "set by hand, Discogs". */
  sourceNames: (ids: readonly WordSource[]) => string;
};
let given: WordMerge | null = null;

/** App.svelte, as it starts: the library's own. */
export function provideWordMerge(w: WordMerge) {
  given = w;
}

/** A word's actions, as the library handed them down. */
export function wordMerge(): WordMerge {
  if (!given) throw new Error("A word's merge read before App.svelte handed it down");
  return given;
}
