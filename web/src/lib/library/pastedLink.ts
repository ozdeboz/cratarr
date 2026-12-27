// What a link pasted in search opens: a Bandcamp album's page (0.19.7), a Discogs release or master (the owner, 2026-12-26: "pasting
// discogs url should open like bandcamp"). The whole text one link, its scheme optional; a link among words is words. Discogs' in
// every form it writes them: a language before it, the title behind its number or before it, the older `/master/view/N`. Read as the
// server reads a pasted link (references.rs, `ref_of_link`): one set of cases holds both to it (pasted_links.json). Pure.
import { bandcampAlbumOf } from '../playing/bandcampPreview';

export type PastedLink = { bandcamp: string } | { discogs_release: number } | { discogs_master: number };

/** What `text` names, where it is one link that opens; else null. */
export function pastedLink(text: string): PastedLink | null {
  const page = bandcampAlbumOf(text);
  if (page) return { bandcamp: page };
  const link = text.trim();
  if (!link || /\s/.test(link)) return null;
  let u: URL;
  try {
    u = new URL(/^https?:\/\//i.test(link) ? link : `https://${link}`);
  } catch {
    return null;
  }
  if (!/^(?:.+\.)?discogs\.com$/.test(u.hostname)) return null;
  const m = /\/(release|master)\/(?:view\/)?(\d{1,15})(?!\d)/.exec(u.pathname);
  const number = Number(m?.[2]);
  if (!m || !number) return null;
  return m[1] === 'master' ? { discogs_master: number } : { discogs_release: number };
}
