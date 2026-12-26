"""What a unit is, as unit_edges reads the compiler's index: a function or method, a type, a top-level const or static; a
field only when a move rule names it (a hub's field whose type is placed above the hub goes to its owner's handle: the
owner, 2026-12-15, 0.20.md), its own lines then its own unit; never a module, nor a trait's declared method (it cannot go
apart from its trait: its lines and uses are the trait's). Pure: a symbol, its file and the rules' named units in, a yes
or no out."""


def bare(sym):
    """The index's symbol without its `rust-analyzer cargo <crate> <version> ` prefix, as the rules and patterns.csv name it."""
    return sym.split(' ', 4)[-1] if sym.startswith('rust-analyzer ') else sym


def unit_kind(sym, file, ruled):
    """Whether `sym`, defined in `file`, is a unit; `ruled` the units the move rules name, `file#symbol`."""
    last = bare(sym).split('/')[-1]
    if sym.endswith('().') and '#' in last and not last.startswith('impl#'):
        return False  # a trait's declared method, `Trait#m().` (an impl's is `impl#[Type]m().`): its trait's
    if sym.endswith('().') or (sym.endswith('#') and '#' not in last[:-1]) or (sym.endswith('.') and '#' not in last):
        return True
    return sym.endswith('.') and '#' in last and f'{file}#{bare(sym)}' in ruled
