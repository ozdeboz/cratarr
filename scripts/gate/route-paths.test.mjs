// The page's route paths (route-paths.mjs; 0.20, A): the route table's paths as the one type the page's route() takes
// (web/src/lib/core/route.ts), and the committed web/src/lib/generated/routes.ts the lookup lists' own, so a list changed
// without scripts/generated.sh run fails here.
//
//   node --test scripts/gate/route-paths.test.mjs      (the gate's plan step)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { routePaths } from './route-paths.mjs';
import { table } from './routes.mjs';

const at = (path) => new URL(`../../${path}`, import.meta.url);

test('each path of the table once, in code point order, whatever its methods, after the comment saying where it is from', () => {
  const lines = routePaths(['GET /api/me', 'PUT /api/me', 'GET /api/albums/{source}/{album}', 'GET /rest/getAlbum']).split('\n');
  const type = lines.indexOf('export type RoutePath =');
  assert.ok(type > 0 && lines.slice(0, type).every((l) => l.startsWith('//')), lines.join('\n'));
  assert.deepEqual(lines.slice(type), ['export type RoutePath =', "  | '/api/albums/{source}/{album}'", "  | '/api/me'", "  | '/rest/getAlbum';", '']);
});

test('no route at all, or a path the type cannot hold as it is, is refused', () => {
  assert.throws(() => routePaths([]), /no route/);
  assert.throws(() => routePaths(["GET /api/it's"]), /not a path/);
  assert.throws(() => routePaths(['GET /api/a\\b']), /not a path/);
});

test("the committed web/src/lib/generated/routes.ts is the lookup lists' paths (scripts/generated.sh writes it)", () => {
  const routes = table(readFileSync(at('server/tests/get_lookups.txt'), 'utf8'), readFileSync(at('server/tests/write_lookups.txt'), 'utf8'));
  const file = at('web/src/lib/generated/routes.ts');
  assert.equal(existsSync(file) ? readFileSync(file, 'utf8').replaceAll('\r', '') : 'no file', routePaths(routes));
});
