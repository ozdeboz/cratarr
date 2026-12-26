// The browser end-to-end tests' three invented accounts (scripts/browser-e2e.sh): `ann`, an administrator (a server with
// no accounts takes any caller as one), and `bob` and `cy`, made by her once sign-in is asked. `cy` is accounts.e2e's alone:
// it switches her library off and keeps it so, which on ann hid the fixture library from every file after it. Their passwords are made here
// and written to the file named, one `name password` a line; never printed. With a folder, the library there is then
// added as Settings adds one (a Music library by its path, through /api/settings): the server writes its own settings.
//
//   node e2e/accounts.mjs <server> <file> [library folder]
import { randomBytes } from 'node:crypto';
import { writeFileSync } from 'node:fs';

const [server, file, library] = process.argv.slice(2);
if (!server || !file) throw new Error('usage: accounts.mjs <server> <file> [library folder]');
const accounts = [
  { name: 'ann', admin: true },
  { name: 'bob', admin: false },
  { name: 'cy', admin: false },
].map((a) => ({ ...a, password: randomBytes(18).toString('base64url') }));
const headers = { 'Content-Type': 'application/json', Origin: server };

async function add(a, cookie) {
  const r = await fetch(`${server}/api/users`, { method: 'POST', headers: { ...headers, ...(cookie ? { Cookie: cookie } : {}) }, body: JSON.stringify(a) });
  if (!r.ok) throw new Error(`${a.name} not made: ${r.status}`);
}

await add(accounts[0]);
const signIn = await fetch(`${server}/signin`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/x-www-form-urlencoded', Origin: server },
  body: new URLSearchParams({ username: accounts[0].name, password: accounts[0].password }),
  redirect: 'manual',
});
const cookie = (signIn.headers.getSetCookie?.() ?? []).map((c) => c.split(';')[0]).join('; ');
if (!cookie) throw new Error(`${accounts[0].name} not signed in: ${signIn.status}`);
for (const a of accounts.slice(1)) await add(a, cookie);
if (library) {
  await addLibrary(library, cookie);
  await seen(cookie);
}

/** The fixture library seen, asked as the first account: a word it holds finds its album, and the crate facts are built on it
 *  (SCENARIOS-S3.1). Until then every test's search reads "nothing found" and the crates "being prepared", as 0.18.10's and
 *  0.18.11's did, and a test fails far from the cause. Asked for a minute: the first folder pass reads it in a second, on a
 *  Windows folder through WSL too (2026-12-08). Here, after the library is added: asked before it, it is never seen (0.20's
 *  first landing gate, 2026-12-10, when the library moved from a settings file to this script). */
async function seen(cookie) {
  const ask = async (path) => (await fetch(`${server}${path}`, { headers: { Cookie: cookie } })).json().catch(() => ({}));
  for (let i = 0; ; i++) {
    const found = (await ask('/api/search?q=kite&kinds=album')).groups?.album?.items?.length ?? 0;
    if (found > 0 && (await ask('/api/health')).facts === true) return;
    if (i >= 60) throw new Error("the fixture library's albums cannot be seen: a search for kite (Kite Theory) found none in a minute");
    await new Promise((done) => setTimeout(done, 1000));
  }
}

/** The library at `folder` added as Settings adds one: Cratarr's own source, the folder a Music library by its path. Asked
 *  again for a while: a folder the server cannot see yet is refused ("cannot see"), as the server's own end-to-end does. */
async function addLibrary(folder, cookie) {
  const source = { id: 'cratarr', kind: 'cratarr', enabled: true, libraries: [{ id: folder, kind: 'main' }], values: { folders: [folder] } };
  for (let i = 0; ; i++) {
    const r = await fetch(`${server}/api/settings`, {
      method: 'PUT',
      headers: { ...headers, Cookie: cookie },
      body: JSON.stringify({ sources: [source] }),
    });
    if (r.ok) return;
    const said = await r.text();
    if (i >= 30 || !said.includes('cannot see')) throw new Error(`library ${folder} not added: ${r.status} ${said}`);
    await new Promise((done) => setTimeout(done, 1000));
  }
}
writeFileSync(file, accounts.map((a) => `${a.name} ${a.password}`).join('\n') + '\n', { mode: 0o600 });
console.log(`accounts made: ${accounts.map((a) => a.name).join(', ')}`);
