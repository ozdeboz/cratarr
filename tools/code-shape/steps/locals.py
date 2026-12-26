"""Local items (a const, a type, a helper fn defined inside a function's body): the mover holds each where the function
holding it goes, so the plan places it there too (target.py). Pure: the units' lines in, each local's holder out."""
import collections


def holders(units):
    """Each local item's holder: the innermost function (a unit ending `().`) whose lines hold the unit's, in its file
    (`units`: unit -> (file, first line, lines)). A unit no function holds (a struct's field, an item at a module's top)
    has none."""
    by_file = collections.defaultdict(list)
    for u, (f, first, n) in units.items():
        by_file[f].append((first, first + n - 1, u))
    out = {}
    for spans in by_file.values():
        fns = [(b - a, a, b, u) for a, b, u in spans if u.endswith('().')]
        for a, b, u in spans:
            held = [(size, h) for size, fa, fb, h in fns if h != u and fa <= a and b <= fb and (fa, fb) != (a, b)]
            if held:
                out[u] = min(held)[1]
    return out


def namesake(using, used, held_by):
    """Whether `using`'s reference to `used` names a namesake: `used` is a local item (`held_by`: holders' result), and
    `using` is neither its holder nor held inside it. Rust names a local only from within its holder, so the index's one
    symbol for two functions' locals of one name stands, at `using`, for its own."""
    holder = held_by.get(used)
    if holder is None:
        return False
    u = using
    while u is not None:
        if u == holder:
            return False
        u = held_by.get(u)
    return True


def local_rows(rows, held_by):
    """The findings for target-units rows (unit, from, to, lines, why) of local items (`held_by`: holders' result): a
    local item goes only with its holder, inside its body, so a row of its own is refused (dry run 11)."""
    return [f'target-units: a row for a local item, which goes only with its holder ({held_by[r[0]]}): {r[0]}'
            for r in rows if r[0] in held_by]
