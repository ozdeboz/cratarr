// The page's paths to the server (0.20, A: the page's route paths generated from the server's route table). route()
// (lib/core/route) takes a path of the table (lib/generated/routes, written by scripts/generated.sh) and a value for each
// of its parameters, and the request functions take only what it makes: the compiler refuses a path written by hand, one
// the table lacks, and a value too few or too many; valuesOf() reads a made path back. Where a path goes to the browser
// itself (fetch, an image's src) or is read back by hand, ESLint refuses it (web/eslint.config.js). The compiler here is
// TypeScript's own over the lines below, with the settings svelte-check reads the page by (web/tsconfig.json): each refusal
// marked, and nothing else found.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { ESLint } from 'eslint';

const { route, valuesOf, withQuery } = await import('../src/lib/core/route.ts');
const WEB = fileURLToPath(new URL('..', import.meta.url));

/** The compiler's findings over `text`, read as a file of the tests' folder with the page's settings: `<line>: <message>`. */
function findings(text: string): string[] {
  const file = join(WEB, 'tests', 'route-paths.check.ts').replaceAll('\\', '/');
  const { options } = ts.parseJsonConfigFileContent(ts.readConfigFile(join(WEB, 'tsconfig.json'), ts.sys.readFile).config, ts.sys, WEB);
  const host = ts.createCompilerHost(options);
  const source = host.getSourceFile;
  const exists = host.fileExists;
  const here = (name: string) => name.replaceAll('\\', '/') === file;
  host.getSourceFile = (name, language, ...rest) => (here(name) ? ts.createSourceFile(name, text, language) : source(name, language, ...rest));
  host.fileExists = (name) => here(name) || exists(name);
  const program = ts.createProgram([file], options, host);
  const checked = program.getSourceFile(file);
  return [...program.getSyntacticDiagnostics(checked), ...program.getSemanticDiagnostics(checked)].map(
    (d) => `${d.file && d.start !== undefined ? d.file.getLineAndCharacterOfPosition(d.start).line + 1 : '-'}: ${ts.flattenDiagnosticMessageText(d.messageText, ' ')}`,
  );
}

/** The lines of `text`, a file `file` of the page, that ESLint refuses as a path written outside route(): `<line>: <message>`. */
async function refused(text: string, file: string): Promise<string[]> {
  const eslint = new ESLint({ cwd: WEB, overrideConfigFile: join(WEB, 'eslint.config.js') });
  const [result] = await eslint.lintText(text, { filePath: join(WEB, file) });
  return result.messages.filter((m) => m.ruleId === 'no-restricted-syntax').map((m) => `${m.line}: ${m.message}`);
}

const lineOf = (finding: string) => Number(finding.slice(0, finding.indexOf(':')));

test('route() puts each value in its parameter, in order and encoded, and withQuery a query after the path or its query', () => {
  assert.equal(route('/api/me'), '/api/me');
  assert.equal(route('/api/albums/{source}/{album}/cover', 'cratarr', 'a b/c?d#e%'), '/api/albums/cratarr/a%20b%2Fc%3Fd%23e%25/cover');
  assert.equal(route('/api/track/{source}/{id}/beats', 'own', 7), '/api/track/own/7/beats');
  assert.equal(withQuery(route('/api/queue/jump'), '?source=a%20b'), '/api/queue/jump?source=a%20b');
  assert.equal(withQuery(route('/api/me'), ''), '/api/me');
  assert.equal(withQuery(withQuery(route('/api/me'), '?a=1'), '?b=2'), '/api/me?a=1&b=2');
});

test('valuesOf() reads a path route() made back to its values, decoded, and none from any other text', () => {
  assert.deepEqual(valuesOf('/api/albums/{source}/{album}/cover', route('/api/albums/{source}/{album}/cover', 'cratarr', 'a b/c?d')), ['cratarr', 'a b/c?d']);
  assert.deepEqual(valuesOf('/api/me', '/api/me'), []);
  assert.equal(valuesOf('/api/albums/{source}/{album}/cover', '/api/albums/cratarr/1/cover?v=2'), null, 'a query after it');
  assert.equal(valuesOf('/api/albums/{source}/{album}/cover', '/api/albums/cratarr/1'), null, 'a shorter path');
  assert.equal(valuesOf('/api/albums/{source}/{album}/cover', '/api/albums/cratarr/%E0%A4%A/cover'), null, 'a value no route() made');
  assert.equal(valuesOf('/api/me', '/api/mean'), null, 'a longer path');
});

test('the compiler takes what route() makes, and refuses a path by hand, one the table lacks, and a value too few or too many', () => {
  const lines = `import { route, serverRoute, valuesOf, withQuery } from '../src/lib/core/route';
import { later, laterJson, post, putJson, quietly, request } from '../src/lib/core/api';

const id = 'a/b';
const read: [string, string] | null = valuesOf('/api/albums/{source}/{album}', id);
void read;
void request(serverRoute(id));
void request(route('/api/me'));
void quietly(route('/api/albums/{source}/{album}/cover', 'cratarr', id));
void post(withQuery(route('/api/queue/jump'), '?source=x'), { id });
void putJson(route('/api/track/{source}/{id}/words', 'cratarr', 7), {});
void later(route('/api/me'), {}, () => 0);
void laterJson(route('/api/me'), {}, () => 0);
// @ts-expect-error: a path written by hand
void request('/api/me');
// @ts-expect-error: a path written by hand
void quietly(\`/api/albums/cratarr/\${id}/cover\`);
// @ts-expect-error: a path written by hand
void post('/api/queue/jump', { id });
// @ts-expect-error: a path written by hand
void putJson('/api/me', {});
// @ts-expect-error: a path written by hand
void later('/api/me', {}, () => 0);
// @ts-expect-error: a path written by hand
void laterJson('/api/me', {}, () => 0);
// @ts-expect-error: a path the table lacks
void request(route('/api/nowhere'));
// @ts-expect-error: a value too few
void request(route('/api/albums/{source}/{album}/cover', 'cratarr'));
// @ts-expect-error: a value too many
void request(route('/api/me', id));
// @ts-expect-error: text put after a route's path
void request(route('/api/me') + '/devices');
// @ts-expect-error: a query that is none
void request(withQuery(route('/api/me'), '/devices'));
// @ts-expect-error: a path the table lacks, read back
void valuesOf('/api/nowhere', id);
`;
  assert.deepEqual(findings(lines), []);
});

test("ESLint refuses a path to the server written outside route(), in the page's code and its components' markup, and says route()", async () => {
  const code = await refused(
    [
      "fetch('/api/me');",
      'fetch(`/api/albums/cratarr/${id}/cover`);',
      'const back = `${location.origin}/api/spotify/callback`;',
      "img.src = '/api/' + id;",
      "fetch(route('/api/me'));",
      "fetch(withQuery(route('/api/albums/{source}/{album}/cover', 'cratarr', id), '?b=2'));",
      'const back2 = `${location.origin}${route(\'/api/spotify/callback\')}`;',
      "location.assign('https://www.last.fm/api/auth/');",
      "const help = 'Made at last.fm/api/account/create.';",
      "void fetch('/signout', { method: 'POST' });",
      'const kept = /^\\/api\\/stream\\/([^/]+)$/.exec(key);',
      "void fetch(route('/signout'), { method: 'POST' });",
      "const read = valuesOf('/api/stream/{source}/{id}', key);",
      'const digits = /^\\d+$/.test(key);',
    ].join('\n'),
    'src/lib/routed/calls.ts',
  );
  assert.deepEqual(code.map(lineOf), [1, 2, 3, 4, 10, 11], code.join('\n'));
  for (const finding of code) assert.match(finding, /route\(/);
  const markup = await refused(
    ['<script lang="ts">', "  const mine = '/api/me';", '</script>', '<img src="/api/albums/cratarr/1/cover" alt="" />', '<img src={coverOf(id)} alt="" />'].join('\n'),
    'src/lib/routed/Cover.svelte',
  );
  assert.deepEqual(markup.map(lineOf), [2, 4], markup.join('\n'));
});
