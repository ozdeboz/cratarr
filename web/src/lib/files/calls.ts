import { route, withQuery } from '../core/route';
import { posting, request, type FileRun, type FileRecord, type FileChosen, type SeveralRecord, SEVERAL_AT_ONCE, post } from '../core/api';
import type { FilePlan } from '../generated/FilePlan';
import type { FileRunAnswer } from '../generated/FileRunAnswer';
import type { SeveralAnswer } from '../generated/SeveralAnswer';


export const getFilePlan = (kind: string, albums?: string[]) =>
  request<FilePlan>(withQuery(route('/api/file-changes/plans/{kind}', kind), albums?.length ? `?albums=${albums.map(encodeURIComponent).join(',')}` : ''));
export const applyFilePlan = (kind: string, records: Pick<FileRecord, 'album' | 'stamp'>[], chosen?: FileChosen) =>
  request<FileRun>(
    route('/api/file-changes/plans/{kind}/apply', kind),
    posting({ albums: records.map((r) => r.album), stamps: Object.fromEntries(records.flatMap((r) => (r.stamp ? [[r.album, r.stamp]] : []))), ...chosen }),
  );
export const getFileRuns = (since?: number) => request<FileRun[]>(withQuery(route('/api/file-changes/runs'), since ? `?since=${since}` : ''));
export const getFileRun = (id: string) => request<FileRunAnswer>(route('/api/file-changes/runs/{id}', id));
export const undoFileRun = (id: string, albums?: string[]) => request<FileRun>(route('/api/file-changes/runs/{id}/undo', id), posting(albums ? { albums } : {}));
/** What several records allow the viewer, asked SEVERAL_AT_ONCE at a time, their answers in the order asked; an id the server
 *  knows no record by is left out. */
export async function recordsSeveral(ids: string[]): Promise<SeveralRecord[]> {
  const out: SeveralRecord[] = [];
  for (let at = 0; at < ids.length; at += SEVERAL_AT_ONCE) {
    const { records } = await post<SeveralAnswer>(route('/api/records/several'), { ids: ids.slice(at, at + SEVERAL_AT_ONCE) });
    out.push(...records);
  }
  return out;
}
/** Take an album out of the queue while it waits or converts. */
export const cancelJob = (id: number) => request<null>(route('/api/incoming/jobs/{id}/cancel', id), { method: 'POST' });
