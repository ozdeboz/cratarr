// The page's source as a test reads it where the page needs a whole app to run: a file's text by its path under src, its
// line ends as LF whatever the checkout's, and every .svelte file under a folder of src (paths under src, with `/`).
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join, posix } from 'node:path';

const SRC = fileURLToPath(new URL('../../src/', import.meta.url));

/** A file's text by its path under src. */
export const srcText = (f: string) => readFileSync(join(SRC, f), 'utf8').replace(/\r\n/g, '\n');

/** Every .svelte file under `dir` of src, by its path under src. */
export const svelteFiles = (dir: string): string[] =>
  readdirSync(join(SRC, dir), { withFileTypes: true }).flatMap((d) =>
    d.isDirectory() ? svelteFiles(posix.join(dir, d.name)) : d.name.endsWith('.svelte') ? [posix.join(dir, d.name)] : [],
  );
