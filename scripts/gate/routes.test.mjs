// The two route checks (routes.mjs; 0.20's gate item, the owner 2026-12-12), by hand vectors. Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { called, covered, inlined, namedIn, outside, pathHelpers, redirects, report, table } from './routes.mjs';

test("the route table is the lookup lists' first column, each route once, comments passed over", () => {
  const gets = ['# Every GET route: ROUTE | PATH | …', 'GET /api/about | /api/about | 200 | - | x', 'GET /api/artists/{id} | /api/artists/ar-1 | 200 | - | x', 'GET /api/artists/{id} | /api/artists/ar-2 | 404 | - | x'].join('\n');
  const writes = ['PUT /api/artists/{id}/name | /api/artists/ar-1/name | 200 | - | x', 'DELETE /api/artists/{id}/name | /api/artists/ar-1/name | 200 | - | x'].join('\r\n');
  assert.deepEqual(table(gets, writes), ['DELETE /api/artists/{id}/name', 'GET /api/about', 'GET /api/artists/{id}', 'PUT /api/artists/{id}/name']);
});

test('a route is covered by a success its handler answered (the owner, 2026-12-13): a 2xx, never a refusal', () => {
  const heard = ['GET /api/about 200', 'GET /api/artists/{id} 404', 'PUT /api/artists/{id}/name 401', 'DELETE /api/artists/{id}/name 405', 'POST /api/crates 403', '', 'GET /rest/getAlbum 200', 'DELETE /api/auth/keys/{id} 204', 'DELETE /api/auth/keys/{id} 404', 'PUT /api/me/subsonic-password 409', 'GET /api/x 500'].join('\n');
  assert.deepEqual([...covered([heard])].sort(), ['DELETE /api/auth/keys/{id}', 'GET /api/about', 'GET /rest/getAlbum'], 'a refusal or a failure covers nothing');
  assert.deepEqual([...covered(['GET /api/about 200\n', 'GET /api/state 200\n'])].sort(), ['GET /api/about', 'GET /api/state']);
});

test("a redirect covers only a route whose success is one, declared with its reason (routes-redirect.txt)", () => {
  const heard = ['POST /signin 303', 'GET /api/library 303', 'GET /api/spotify/callback 302'].join('\n');
  const declared = redirects('POST /signin\tthe sign-in form answers See Other, back where the page was\nGET /api/spotify/callback\tSpotify sends the browser back, and on\n');
  assert.deepEqual([...covered([heard], declared)].sort(), ['GET /api/spotify/callback', 'POST /signin']);
  assert.deepEqual([...covered([heard])], [], 'none declared, no redirect covers');
  assert.throws(() => redirects('POST /signin\n'), /reason/);
});

test("a route is called by a client that names its path, a parameter standing for anything up to the next slash", () => {
  const page = 'fetch(`/api/artists/${encodeURIComponent(id)}`); get("/api/about")';
  assert.equal(called('GET /api/artists/{id}', [page]), true);
  assert.equal(called('GET /api/about', [page]), true);
  assert.equal(called('PUT /api/artists/{id}/name', [page]), false, 'a longer path is not the shorter one');
  assert.equal(called('GET /api/abouts', [page]), false);
  assert.equal(called('PUT /api/artists/{id}/name', ['laterJson(`/api/artists/${a}/name`, { name })']), true);
  assert.equal(called('GET /api/files/{*path}', ["'/api/files/' + rel"]), true, 'a rest parameter may be all that follows');
});

test('the routes reached from outside are declared by route or by a prefix, each with its reason', () => {
  const text = ['# header', 'GET /rest/*\tSubsonic clients', 'POST /mcp\tMCP clients', 'GET /api/scrobble/lastfm/callback/{code}\tLast.fm signs in back here'].join('\n');
  const o = outside(text);
  assert.equal(o('GET /rest/getAlbum'), true);
  assert.equal(o('POST /mcp'), true);
  assert.equal(o('GET /mcp'), false);
  assert.equal(o('GET /api/scrobble/lastfm/callback/{code}'), true);
  assert.equal(o('GET /api/about'), false);
  assert.throws(() => outside('GET /api/about\n'), /reason/);
});

test('the report: the routes no test covers, and those no client calls and nothing outside reaches', () => {
  const routes = ['GET /api/about', 'GET /api/artists/{id}', 'PUT /api/artists/{id}/name', 'GET /rest/getAlbum'];
  const r = report({ routes, heard: ['GET /api/about 200\nPUT /api/artists/{id}/name 401\n'], clients: ['get(`/api/artists/${id}`); get("/api/about")'], outsideText: 'GET /rest/*\tSubsonic clients\n', redirectText: '' });
  assert.deepEqual(r.untested, ['GET /api/artists/{id}', 'GET /rest/getAlbum', 'PUT /api/artists/{id}/name']);
  assert.deepEqual(r.uncalled, ['PUT /api/artists/{id}/name']);
});

test("a path the page builds with a helper is the helper's path, a literal argument in its place", () => {
  const code = inlined([
    'export const trackPath = (source: string, id: string) => `/api/track/${encodeURIComponent(source)}/${encodeURIComponent(id)}`;',
    'quietly(`${trackPath(t.source, t.id)}/played`, { method: "POST" })',
    "export const userUrl = (name: string, what: string) => `/api/users/${encodeURIComponent(name)}/${what}`;",
    "request(userUrl(user.name, 'role'), json('PUT', { role }))",
  ]);
  assert.equal(called('POST /api/track/{source}/{id}/played', code), true);
  assert.equal(called('PUT /api/users/{name}/role', code), true);
  assert.equal(called('PUT /api/users/{name}/room', code), false);
  assert.equal(called('GET /api/track/{source}/{id}', code), true, "the helper's own path, named by its definition");
});

test("a helper returning route()'s path, a query after it or not, is a path helper: a call names its path, a literal in place", () => {
  const texts = [
    "export const trackPath = (source: string, id: string): Route => route('/api/track/{source}/{id}', source, id);",
    "export const dropTrack = (t: Track) => request(trackPath(t.source, t.id), { method: 'DELETE' });",
    "export const coverOf = (record: string) => withQuery(route('/api/albums/{source}/{album}/cover', 'cratarr', record), '?v=2');",
    "img.src = coverOf('7');",
  ];
  assert.deepEqual([...pathHelpers(texts).keys()], ['trackPath', 'coverOf']);
  const code = inlined(texts);
  assert.deepEqual(namedIn(['/api/track/{source}/{id}', '/api/albums/{source}/{album}/cover'])(code[1]), ['/api/track/{source}/{id}']);
  assert.equal(code[3].includes('/api/albums/cratarr/7/cover'), true, code[3]);
});
