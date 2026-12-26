import { route } from '../core/route';
import { quietly, type VisualsSnapshot, request } from '../core/api';
import type { GroupVisuals } from '../generated/GroupVisuals';
import type { VisualsSaved } from '../generated/VisualsSaved';


export const getGroupVisuals = (group: string) => quietly<GroupVisuals>(route('/api/groups/{group}/visuals', group));
/** Settings into a group's visuals (the server merges them key by key, the routes route by route): `base` 0 only where
 *  the group has none yet (else a 409); `writer` names this page, so it knows its own change when it comes back. */
export const putGroupVisuals = (group: string, body: { base: number; settings: Record<string, unknown>; writer: string }) =>
  quietly<VisualsSaved>(route('/api/groups/{group}/visuals', group), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
export const saveVisualsSnapshot = (name: string, settings: Record<string, unknown>, picture: string | null = null) =>
  request<VisualsSnapshot>(route('/api/visuals/snapshots'), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(picture ? { name, settings, picture } : { name, settings }),
  });
export const renameVisualsSnapshot = (id: string, name: string) =>
  request<VisualsSnapshot>(route('/api/visuals/snapshots/{id}', id), { method: 'PATCH', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name }) });
/** A snapshot saved over: the visuals' settings now and a new picture, its name (changed, where given) and time kept. */
export const saveOverVisualsSnapshot = (id: string, settings: Record<string, unknown>, picture: string | null, name?: string) =>
  request<VisualsSnapshot>(route('/api/visuals/snapshots/{id}', id), {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ settings, ...(picture ? { picture } : {}), ...(name ? { name } : {}) }),
  });
export const deleteVisualsSnapshot = (id: string) => request<void>(route('/api/visuals/snapshots/{id}', id), { method: 'DELETE' });
