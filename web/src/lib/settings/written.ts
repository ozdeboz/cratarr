// What Catalogue's "Written to files" offers (decision 0097): its sheet's rows, and the line of the row that opens it. Pure, so
// the tests take it as it is.
import type { CatalogueKind } from '../core/api';

/** The sheet's rows, a switch each: what a review on the page writes. The words' switches (genre, style, mood, tags) keep what was
 *  chosen and come back with a review of their own (docs/plans.md, "Writing to files"). */
export const WRITTEN: { kind: CatalogueKind; name: string; field: string }[] = [
  { kind: 'type', name: 'Types and years', field: 'Release type, date, and Classical as a genre' },
];

/** The rows switched on, by name. */
export const writtenLine = (kinds: readonly { kind: CatalogueKind; write: boolean }[]) =>
  WRITTEN.filter((r) => kinds.some((k) => k.kind === r.kind && k.write))
    .map((r) => r.name)
    .join(', ') || 'Nothing';
