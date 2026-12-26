// Cratarr as a page finds it when nothing is new, for the isolated tests that load what asks it as the page starts
// (lib/core/changes, lib/core/deviceSync): it says it has a change log, the log holds nothing to tell, and the library's
// index has not moved. A test answers itself what it is about, and leaves the rest to this.

/** What Cratarr answers a read of `url`. */
export function nothingNew(url: string): Response {
  if (url.startsWith('/api/changes')) return new Response(JSON.stringify({ rev: 1, changes: [], more: false }));
  if (url.startsWith('/api/capabilities')) return new Response(JSON.stringify({ capabilities: ['changes'], version: '1' }));
  if (url.startsWith('/api/index')) return new Response(null, { status: 204 });
  return new Response('{}', { headers: { 'content-type': 'application/json' } });
}
