"""The files a crate keeps only because they are there today (decision 0115: an owner by meaning, never by the crate a file
sits in): no rule moved them, no owner verdict placed them, no pull-up lifted them. Each needs a verdict (rules/stays.tsv)."""
import collections


def kept_alone(placements, tier):
    """`placements`: (file, crate today, crate in the target, the reason it is placed there, lines); `tier`: crate -> tier.
    Each file kept in its crate today with no reason, to its lines, on every tier: the lowest and the top as much as the
    owners' (0.20's design review). `tier` is kept for the callers' sake: no tier is left out."""
    kept = collections.Counter()
    for f, c, t, why, n in placements:
        if not why and t == c:
            kept[(f, t)] += n
    return {k: n for k, n in kept.items() if n}
