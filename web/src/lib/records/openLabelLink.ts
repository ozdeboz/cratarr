// A label opened by what names it, wherever a link or a row does (the record's and the track's Go to label, LBL.4; the search's
// Listed labels, LBL.3): by its id its page at once; by a reference alone (`label-open:<source>/<id>`) Cratarr finds or makes it
// first, then its page. Never the reference handed to the panel, which reads what it doesn't know as a playlist.
import { viewOver } from '../core/panel.svelte';
import { toast } from '../core/toast.svelte';
import { openLabelByRef } from './calls';
import { labelOpenLink, labelSubject } from './labelPage';

/** Opens the label `l` names by a reference alone; false, and nothing done, where it names something else. */
export function openLabelLink(l: { href: string; title: string }): boolean {
  const byRef = labelOpenLink(l);
  if (!byRef) return false;
  openLabelByRef(byRef).then(
    ({ id }) => viewOver(labelSubject(id)),
    (e) => toast.fail(e, "It couldn't be opened"),
  );
  return true;
}
