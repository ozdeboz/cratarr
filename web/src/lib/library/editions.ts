// A record that stands for several editions (the server's `editions`, RV9): its card's mark and a row's line with it. Pure.

/** A card's mark where it stands for several editions: "2 editions"; none for one. */
export const editionsMark = (n: number | null | undefined): string | null => (n && n >= 2 ? `${n} editions` : null);
/** A row's line with the mark after its parts, as they are joined ("Applescal · 2012 · 2 editions"). */
export const withEditions = (line: string | null | undefined, n: number | null | undefined): string => [line, editionsMark(n)].filter(Boolean).join(' · ');
