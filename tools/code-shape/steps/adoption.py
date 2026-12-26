"""Where an adopted helper stands (the owner, 2026-12-14, by question): an adoption is a guess from the helper's callers when
the tables were drawn, not a ruling, so once the callers have moved the helper follows them. Pure: its crate, its users'
crates and the tiers in, a crate out."""


def follow(crate, users, tier):
    """The adopted helper's crate: its users' when they all stand in one other crate the tiers know, above or below (they
    moved, it moves with them; a crate below it that it then reaches back into is a break the check names); else its own (no
    user, a user beside it, or users in several crates, below them all)."""
    others = {u for u in users if u not in (None, '-')}
    if len(others) == 1:
        (t,) = others
        if t != crate and t.rstrip('^') in tier:
            return t
    return crate
