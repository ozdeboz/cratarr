// A component's source read as the card layout's tests read it, with no layout: its styles, a rule's declarations, one
// declaration's value, what an element gets from the rules by the cascade, and a stretch of its text between two markers. Paths
// are under src/lib, as harness/lib's.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { libText } from './lib.ts';

/** A component's styles. */
export const style = (file: string) => libText(file).match(/<style>([\s\S]*)<\/style>/)?.[1] ?? '';

/** The page's own stylesheet (src/app.css): its rules reach every component. */
export const pageStyle = () => readFileSync(new URL('../../src/app.css', import.meta.url), 'utf8').replace(/\r\n/g, '\n');

/** A stylesheet and whether its rules are a component's (scoped: Svelte adds a class to each, so they weigh one more). */
export type Sheet = { css: string; scoped: boolean };

/** What an element of `classes`, its `data-at` `at`, gets from the sheets' rules of one compound selector of classes and that
 *  attribute (none for the others): by the cascade, specificity first, then the order (the sheets' as given, the page's first).
 *  A side not set is `auto`. */
export function drawn(sheets: Sheet[], classes: string[], at = '') {
  let i = 0;
  const rules = sheets.flatMap(({ css, scoped }) =>
    [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/(?:^|\n)\s*([^{}\n]+?)\s*\{([^}]*)\}/g)].flatMap((m) => {
      const n = i++;
      const sel = m[1].match(/^((?:\.[\w-]+)+)(?:\[data-at='(\w+)'\])?$/);
      if (!sel) return [];
      const own = sel[1].split('.').filter(Boolean);
      if (!own.every((x) => classes.includes(x)) || (sel[2] !== undefined && sel[2] !== at)) return [];
      return [{ weight: own.length + (sel[2] === undefined ? 0 : 1) + (scoped ? 1 : 0), i: n, decls: m[2] }];
    }),
  );
  const got: Record<string, string> = { top: 'auto', right: 'auto', bottom: 'auto', left: 'auto', transform: 'none' };
  for (const r of rules.sort((x, y) => x.weight - y.weight || x.i - y.i))
    for (const d of r.decls.matchAll(/([\w-]+):\s*([^;]+);/g)) got[d[1]] = d[2].trim();
  return got;
}

/** The declarations of the rule for exactly `selector`, else null. */
export const rule = (css: string, selector: string) =>
  css.match(new RegExp(`(?:^|\\n)\\s*${selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*\\{([^}]*)\\}`))?.[1] ?? null;

/** One declaration's value in a rule's declarations. */
export const value = (decls: string | null, prop: string) => decls?.match(new RegExp(`(?:^|[\\s;])${prop}:\\s*([^;]+);`))?.[1].trim() ?? null;

/** `text` from `from` to the next `to`. */
export const part = (text: string, from: string, to: string) => {
  const i = text.indexOf(from);
  assert.ok(i >= 0, `no ${from}`);
  const j = text.indexOf(to, i + from.length);
  return text.slice(i, j < 0 ? undefined : j);
};
