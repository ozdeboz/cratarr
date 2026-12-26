// The live channel's events stood in for, as lib/core/dataChanges takes them (`changesOn(on)`): `on` registers a handler
// by event name and gives back its removal, `emit` tells every handler of that name, as though the server sent it. Each
// call makes a channel of its own, so the tests that share a process share no handlers.
export function liveChannel() {
  const handlers = new Map<string, Set<(d: unknown) => void>>();
  const on = <T>(name: string, h: (d: T) => void) => {
    const set = handlers.get(name) ?? new Set();
    handlers.set(name, set);
    set.add(h as (d: unknown) => void);
    return () => void set.delete(h as (d: unknown) => void);
  };
  const emit = (name: string, d: unknown) => handlers.get(name)?.forEach((h) => h(d));
  return { on, emit };
}
