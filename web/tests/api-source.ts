// The API client's text, for the tests that read it (0.20's split by owner, APP-5): core's transport and shared calls in
// core/api.ts, each owner's calls in its calls.ts. A test of how a call asks, or a guard over every call, reads them all.
import { readFileSync, readdirSync } from 'node:fs';

const LIB = new URL('../src/lib/', import.meta.url);

export function apiSource(): string {
  const owners = readdirSync(LIB, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name).sort();
  const files = ['core/api.ts', ...owners.map((o) => `${o}/calls.ts`)];
  return files
    .flatMap((f) => {
      try {
        return [readFileSync(new URL(f, LIB), 'utf8')];
      } catch {
        return [];
      }
    })
    .join('\n')
    .replace(/\r\n/g, '\n');
}
