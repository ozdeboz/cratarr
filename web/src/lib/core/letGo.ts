// An ask let go of, told to the worker that carries it (public/sw.js; APP-7). A browser tells no worker that the page aborted what
// it asked: the worker's own fetch went on, holding one of the six connections a browser keeps to one server, and an ask only
// forgotten kept the next one waiting. So each ask that can be let go names itself to the worker, and says when it is.

/** The header an ask names itself by, to the worker alone. */
const ASK = 'X-Cratarr-Ask';
let asks = 0;
const worker = () => (typeof navigator === 'undefined' ? null : (navigator.serviceWorker?.controller ?? null));

/** What `asks` name is no longer waited for: an ask's own name, a picture's address. */
export const letGo = (asks: string[]) => void (asks.length && worker()?.postMessage({ type: 'let-go', asks }));

/** A read as it is sent: named to the worker, which hears when its signal aborts. As it came with no worker, and for what the
 *  worker does not carry (anything but a read). */
export function named(init: RequestInit & { signal: AbortSignal }): RequestInit {
  if (!worker() || (init.method ?? 'GET') !== 'GET') return init;
  const ask = String(++asks);
  init.signal.addEventListener('abort', () => letGo([ask]), { once: true });
  const headers = new Headers(init.headers);
  headers.set(ASK, ask);
  return { ...init, headers };
}
