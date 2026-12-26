"""A deleted item's uses (the owner, 2026-12-14, by question, from 0.20's design review): an item the rules delete (`-`)
that code staying still uses is a finding, unless a rule says what replaces it (rules/replaced.tsv: the deleted item's
prefix, the crate its uses go to, why); `-` there says its uses dissolve into what the other rules route, each user's
reference becoming another's (say why). Pure: a unit and the rules in, a crate or nothing out."""


def replacing(unit, rules):
    """The crate replacing a deleted unit: the longest prefix in `rules` [(prefix, crate)] the unit starts with, else None."""
    best = max((p for p, _c in rules if unit == p or unit.startswith(p)), key=len, default=None)
    return dict(rules)[best] if best is not None else None


def tested(uses, deleted):
    """The deleted items that tests staying still use (`uses`: test-uses' rows (test file, unit, references); `deleted(unit)`:
    whether the rules delete it, a file too): (unit, references, the tests' files), sorted. The mover deletes code naming a
    deleted item with it, so such a test would go in silence, whatever replaces the item in the product (replaced.tsv)."""
    out = {}
    for file, unit, n in uses:
        if deleted(unit) and not deleted(file):
            was = out.get(unit, (0, set()))
            out[unit] = (was[0] + int(n), was[1] | {file})
    return [(u, n, tuple(sorted(files))) for u, (n, files) in sorted(out.items())]


def gone(item, place, units):
    """Whether the move deletes an item or a file (`place(name)`: its crate by the rules, `-` deleted; `units`: the units). The
    mover reads rows of units: an item that is none (a tests' own helper, a field) goes only with its type or its file,
    whatever a pattern on names says of it."""
    if item in units or '#' not in item:
        return place(item) == '-'
    file, of = item.split('#', 1)
    held = [file] + [t for t in (f'{file}#{of[:i + 1]}' for i, c in enumerate(of) if c == '#') if t in units]
    return any(place(t) == '-' for t in held)


def files_kept(rows, staying):
    """target-units' rows (unit, from, to, lines, why) less the row deleting a file a unit stays in (`staying`: those files): the
    mover takes away a file whose row says `-`, the piece staying in it too; its other units go by rows of their own."""
    return [r for r in rows if not (r[2] == '-' and r[0] in staying)]
