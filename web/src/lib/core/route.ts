// The page's paths to the server (0.20, A: the page's route paths generated from the server's route table). route() takes a
// path of the table (RoutePath: lib/generated/routes, written by scripts/generated.sh from the lookup lists the router is held
// to) and a value for each of its parameters, in order, each encoded; the request functions (lib/core/api's) take only what
// it makes. So the compiler refuses a path written by hand, one the table lacks and a value too few or too many, and a route
// the server renames is refused at each caller until it names the new one. A query goes after a route by withQuery, as
// follow() and crateQuery() write one; valuesOf() reads a made path back (a kept write's, a picture's address). Where a path
// goes to the browser itself (fetch, an image's src), ESLint refuses one written outside route() (web/eslint.config.js).
import type { RoutePath } from '../generated/routes';

declare const made: unique symbol;
/** A path of the server's route table with its values in place: route()'s alone. */
export type Route = string & { readonly [made]: true };
/** What goes after a route's path: a query (`?…`), or nothing. */
export type Query = `?${string}` | '';
/** One `T` for each of a path's parameters, in order. */
type Each<P extends string, T> = P extends `${string}{${string}}${infer Rest}` ? [T, ...Each<Rest, T>] : [];

/** The table's `path` with `values` in its parameters, each encoded as one part of a path. */
export function route<P extends RoutePath>(path: P, ...values: Each<P, string | number>): Route {
  let at = 0;
  return path.replace(/\{[^}]*\}/g, () => encodeURIComponent(String(values[at++]))) as Route;
}

/** A route with a query after it: after its own, where it has one. */
export const withQuery = (path: Route, query: Query): Route => (query && path.includes('?') ? `${path}&${query.slice(1)}` : `${path}${query}`) as Route;

/** A path the server gave in an answer (a record's action, RV10): one of its own routes, made by it. */
export const serverRoute = (href: string): Route => href as Route;

/** The values `text` holds in the table's `path`, in order and decoded: none where `text` is not that path, a query after it
 *  included (its caller's to read), or holds a value no route() made. */
export function valuesOf<P extends RoutePath>(path: P, text: string): Each<P, string> | null {
  const literal = path.split(/\{[^}]*\}/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  const found = new RegExp(`^${literal.join('([^/?#]+)')}$`).exec(text);
  try {
    return found && (found.slice(1).map(decodeURIComponent) as Each<P, string>);
  } catch {
    return null;
  }
}
