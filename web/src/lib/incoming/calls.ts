import { route } from '../core/route';
import { quietly, request, type Job } from '../core/api';
import type { IntakeCard } from '../generated/IntakeCard';


export const getIntakeCard = (source: string, album: string) => request<IntakeCard>(route('/api/albums/{source}/{album}/card', source, album));
/** Incoming's conversion jobs, as the queue holds them now. */
export const getJobs = () => quietly<Job[]>(route('/api/incoming/jobs'));
