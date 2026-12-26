// The account's preferences as Cratarr's server keeps them (the other end of lib/core/accountPrefs; the store's
// keep_if_newer), for the isolated tests of the page's sync: all of them at GET /api/me/preferences; one sent by a PUT to
// /api/me/preferences/<key>, kept only where it changed later than the one held, and answered with the one held.

/** The preferences held, by key. */
export type Held = Record<string, { value: unknown; changed: number }>;

/**
 * Cratarr's answer to the page's ask at [path] when it asks for the account's preferences, held in [held]; null for any other
 * ask. [told] hears each one sent before it is kept, and refuses it by answering itself.
 */
export function preferencesAnswer(
  path: string,
  init: RequestInit | undefined,
  held: Held,
  told: (key: string, value: unknown) => Response | void = () => {},
): Response | null {
  const key = path.match(/\/api\/me\/preferences\/(\w+)$/)?.[1];
  if (key && init?.method === 'PUT') {
    const { value, changed } = JSON.parse(String(init.body));
    const refused = told(key, value);
    if (refused) return refused;
    if (!held[key] || changed > held[key].changed) held[key] = { value, changed };
    return Response.json(held[key]);
  }
  return path.endsWith('/api/me/preferences') ? Response.json({ values: held }) : null;
}
