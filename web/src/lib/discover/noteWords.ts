// The notes of Discover's look as the page says them (LOOK-2): its words, then those of picks shown from an earlier day, with it.
import type { DiscoverFound } from '../generated/DiscoverFound';
import { when } from '../ui/when';

export const noteWords = ({ notes, dated }: Pick<DiscoverFound, 'notes' | 'dated'>): string[] =>
  [...notes, ...(dated ?? []).map((n) => `${n.text} ${when(n.from)}.`)];
