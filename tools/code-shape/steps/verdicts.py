"""The residue verdicts simulated (0.20's design review: listed, never placed): a `with-type` verdict puts its method or impl in
its type's crate, so what it uses from there, and what uses it, is judged against the tiers as every other unit is."""


def verdict_breaks(moved, outs, ins, placed, tier):
    """`moved`: unit -> the crate its verdict puts it in; `outs`/`ins`: unit -> the units it uses / that use it; `placed`: unit ->
    its crate in the target; `tier`: crate -> tier. Each reference the verdict's crate breaks: (from crate, to crate, unit,
    other unit), where a crate uses one of a lower tier or itself only."""
    def crate(u):
        c = moved.get(u, placed.get(u))
        return c.rstrip('^') if c else c

    def breaks(a, b):
        return a and b and a != b and a in tier and b in tier and tier[b] >= tier[a]

    found = set()
    for u, c in moved.items():
        for v in outs.get(u, ()):
            if breaks(crate(u), crate(v)):
                found.add((crate(u), crate(v), u, v))
        for w in ins.get(u, ()):
            if breaks(crate(w), crate(u)):
                found.add((crate(w), crate(u), w, u))
    return sorted(found)
