"""The files the move splits: those whose items (tests included) the plan sends to two crates or more. A change to one of
them before the move has to be cut again; a file going whole, or staying whole, keeps its history."""


def split_files(units, moved, tests=(), renames=None):
    """{file: its crates, sorted} for each file whose items end in two crates or more. `units`: units.tsv's (unit, file, crate);
    `moved`: target-units.tsv's (unit or file, from, to); `tests`: test-moves.tsv's (test, file, how, crate); `renames`:
    today's crate -> its name after the move (a renamed crate is no move). An item with no row goes with its file."""
    renames, to, ends = renames or {}, {r[0]: r[2].rstrip('^') for r in moved}, {}

    def add(file, crate):
        if crate not in ('', '-'):  # a dissolved item ends nowhere
            ends.setdefault(file, set()).add(crate)
    home = {file: to.get(file, renames.get(crate, crate)) for _unit, file, crate in units}
    for unit, file, _crate in units:
        add(file, to.get(unit, home[file]))
    for _test, file, how, crate in tests:
        add(file, crate if how == 'move' else home.get(file, crate))
    return {f: sorted(cs) for f, cs in sorted(ends.items()) if len(cs) > 1}
