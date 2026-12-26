import { route, withQuery } from '../core/route';
import { request, ApiError, post } from '../core/api';
import type { BeyondFound } from '../generated/BeyondFound';
import type { SearchBeyondAskedAnswer } from '../generated/SearchBeyondAskedAnswer';


/** Beyond's search for the words (SCENARIOS-LOOKUPS LK.D8, global search's and Find more music's): what Cratarr keeps for
 *  them read; where nothing is kept (404), the search sent (`POST`), which answers the rows or begins its job, followed by
 *  its id, `seen` told the rows as each source answers (its task's `result` while it runs), the whole answer at its end. */
export async function searchBeyond(q: string, limit = 20, offset = 0, seen?: (r: BeyondFound) => void): Promise<BeyondFound> {
  const kept = withQuery(route('/api/search/beyond'), `?${new URLSearchParams({ q, limit: String(limit), ...(offset ? { offset: String(offset) } : {}) })}`);
  try {
    return await request<BeyondFound>(kept);
  } catch (e) {
    if (!(e instanceof ApiError && e.status === 404)) throw e;
  }
  const sent = await post<BeyondFound | SearchBeyondAskedAnswer>(route('/api/search/beyond'), { q, limit, offset });
  if (!('task' in sent)) return sent;
  // No task to follow: it ended between the ask and the answer, and what it found is kept.
  if (!sent.task) return request<BeyondFound>(kept);
  const { tasks } = await import('../core/tasks.svelte');
  const ended = await tasks.ended(sent.task, (t) => {
    if (t.result && seen) seen(t.result as BeyondFound);
  });
  if (ended.error) throw new ApiError(ended.error, false, 200);
  return (ended.result ?? { q, albums: [], artists: [] }) as BeyondFound;
}
