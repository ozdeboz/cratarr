// Health's problems in the global search, under its name (the owner, 2026-10-25): as far as its report is in (read when Health
// was opened). Registered by health itself through search's control-page finder (lib/search/everywhere providePageParts), so
// search reads nothing of health.
import { HEALTH } from '../core/panel.svelte';
import { providePageParts, type PageLink } from '../search/everywhere.svelte';
import { problems } from './healthReport.svelte';

/** Registers Health's finder, for as long as the app runs (App.svelte, as it starts: after the other control pages', the order
 *  the results keep for equals); `pages()` gives the pages shown now. */
export function provideHealthFinder(pages: () => PageLink[]) {
  providePageParts({ page: 'health', label: 'Health', parts: () => problems().map((x) => ({ view: HEALTH + x.key, label: x.name, sub: x.title })) }, pages);
}
