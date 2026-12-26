// ESLint over the page's TypeScript and its Svelte components (their scripts and markup), for two rules. Cognitive
// complexity per function, limit 15 (Sonar's definition and default, by eslint-plugin-sonarjs), an error (decision 0117):
// the functions over it before then are ESLint's bulk suppressions (eslint-suppressions.json, written by `eslint
// --suppress-rule sonarjs/cognitive-complexity`, never by hand), and one no longer needed fails as a new one does, so they
// only shrink (`eslint --prune-suppressions`). The gate's `pnpm complexity` fails on either. And a path of the server's
// route table written anywhere but as route()'s or valuesOf()'s path (lib/core/route; 0.20, A), an error that fails the
// step: the compiler holds the request functions to what route() makes, this the rest, where a path goes to the browser
// itself (fetch, an image's or audio's src, a download's link) or is read back. The table's first parts (api, rest,
// signin, …) are read from its paths' type (lib/generated/routes), so a new one is held too.
import { readFileSync } from 'node:fs';
import sonarjs from 'eslint-plugin-sonarjs';
import tseslint from 'typescript-eslint';
import svelteParser from 'svelte-eslint-parser';

const routes = readFileSync(new URL('./src/lib/generated/routes.ts', import.meta.url), 'utf8');
const firsts = [...new Set([...routes.matchAll(/^ {2}\| '\/([\w-]+)/gm)].map((m) => m[1]))];
// A text beginning with a first part of the table's, then a slash, a query or its end (esquery's regex holds no slash).
const tablePath = `/^\\x2F(?:${firsts.join('|')})(?:\\x2F|\\?|$)/`;
// The same as a regex's start (`/^\/api\//`): a path read back by hand.
const tableRegex = `/^\\^?\\\\\\x2F(?:${firsts.join('|')})(?:\\\\\\x2F|\\\\\\?|$)/`;
const message = "Write a path of the server's route table with route() (lib/core/route), and a query after it with withQuery().";
const read = "Read a path of the server's route table back with valuesOf(), as route() writes it (lib/core/route).";
const paths = [
  'error',
  ...['Literal', 'SvelteLiteral'].map((node) => ({
    selector: `${node}[value=${tablePath}]:not(CallExpression[callee.name=/^(?:route|valuesOf)$/] > :first-child)`,
    message,
  })),
  { selector: `TemplateElement[value.raw=${tablePath}]`, message },
  { selector: `Literal[regex.pattern=${tableRegex}]`, message: read },
];
const rules = { 'sonarjs/cognitive-complexity': ['error', 15], 'no-restricted-syntax': paths };

export default [
  { ignores: ['dist/**', 'node_modules/**'] },
  {
    files: ['src/**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    plugins: { sonarjs },
    rules,
  },
  {
    files: ['src/**/*.svelte'],
    languageOptions: { parser: svelteParser, parserOptions: { parser: tseslint.parser } },
    plugins: { sonarjs },
    rules,
  },
  // The table's paths written out, route()'s to take.
  { files: ['src/lib/generated/routes.ts'], rules: { 'no-restricted-syntax': 'off' } },
];
