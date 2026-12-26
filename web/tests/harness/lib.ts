// A page file's text as a test reads it: by its path under src/lib, its line ends as LF whatever the checkout's.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const LIB = fileURLToPath(new URL('../../src/lib/', import.meta.url));
export const libText = (f: string) => readFileSync(join(LIB, f), 'utf8').replace(/\r\n/g, '\n');
