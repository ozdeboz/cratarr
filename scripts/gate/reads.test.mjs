// The swallowed-read guard (reads.mjs), by hand vectors. Run by the gate's plan step.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { swallowed } from './reads.mjs';

test("a read whose catch returns an empty text is named, by its line", () => {
  const text = [
    "import { readFileSync } from 'node:fs';",
    'const read = (f: string) => {',
    '  try {',
    "    return readFileSync(join(LIB, f), 'utf8');",
    '  } catch {',
    "    return '';",
    '  }',
    '};',
    'const other = (f) => { try { return readFileSync(f, "utf8"); } catch (e) { return ""; } };',
    "const later = await readFile(path, 'utf8').catch(() => '');",
  ].join('\n');
  assert.deepEqual(swallowed(text), [3, 9, 10]);
});

test('a read that throws, or a catch that does something else, is not', () => {
  const text = [
    "const read = (f: string) => readFileSync(new URL(f, LIB), 'utf8');",
    'try {',
    "  JSON.parse(readFileSync(f, 'utf8'));",
    '} catch (e) {',
    "  throw new Error(`no ${f}`);",
    '}',
    "try { run(); } catch { return ''; }",
  ].join('\n');
  assert.deepEqual(swallowed(text), []);
});
