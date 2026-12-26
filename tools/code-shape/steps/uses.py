"""Which lines of a file name an item without using it (unit_edges.py): a `use` or `mod` line is a path, the item's real uses
counted where they are. A re-export (`pub use`, `pub(crate) use`) is a use of its own: the file holding it needs the item
even when every caller names it elsewhere, so a move that puts the item above that file breaks the build (0.20's design
review)."""
import re

USE = re.compile(r'^\s*(pub(\([a-z]+\))?\s+)?(use|mod)\s')


def _start(lines, line):
    """The `use` or `mod` line a line belongs to (a `use` spanning lines walked back to its start), or None."""
    if line >= len(lines):
        return None
    i = line
    while i > 0 and not USE.match(lines[i]) and not lines[i].rstrip().endswith(';') and lines[i - 1].rstrip().endswith((',', '{')):
        i -= 1
    return USE.match(lines[i])


def path_only(lines, line):
    """Whether `line` (0-based) of a file's `lines` names an item only as a path: a private `use`, or any `mod`."""
    m = _start(lines, line)
    return bool(m) and not (m.group(1) and m.group(3) == 'use')


def reexport(lines, line):
    """Whether `line` (0-based) of a file's `lines` is part of a re-export (`pub use`, `pub(crate) use`)."""
    m = _start(lines, line)
    return bool(m) and bool(m.group(1)) and m.group(3) == 'use'


def reexport_counts(using, item, tier=None):
    """Whether a re-export is a use the target keeps: the re-exporting file's crate in the target (`using`) holds its item
    (`item`) or stands above it (`tier`: crate -> tier). One pointing up or across is a path the mover rewrites with its
    users' (each user's real use is counted where it is), never an edge of the target, whether its item moves or not."""
    if using == item:
        return True
    return tier is not None and using in tier and item in tier and tier[item] < tier[using]


def assoc_owner(desc):
    """The type an associated item (a const or type of an impl block, `m/impl#[T]NAME.`) belongs to, as its descriptor `m/T#`;
    None for a method or any other item. The index leaves an impl block's consts to its file, so their uses were the file's
    (0.20's design review: FactsPreparing's words)."""
    m = re.match(r'^(.*/)?impl#\[`?([A-Za-z_]\w*)[^\]]*\](?:\[[^\]]+\])?[A-Za-z_]\w*\.$', desc)
    if not m or desc.endswith('().'):
        return None
    return (m.group(1) or '') + m.group(2) + '#'
