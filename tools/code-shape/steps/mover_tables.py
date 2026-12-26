"""The mover's tables beside the plan (tools/code-shape/mover). Pure: the run's tables in, rows and findings out.

  traits.tsv      each hub's method or lift placed away with a receiver: its owner's extension trait on the hub type, in
                  the owner's crate, implemented for the hub there with its body (the owner, 2026-12-17; unit, trait,
                  crate, the trait's file, why)
  trait-uses.tsv  each call of a trait's method: a `use` of the trait where the caller's crate sees it, else `in_store`, a
                  forwarder kept in the hub's crate (B1b), or `test` for a test's call (the mover's)
  b1b-owners.tsv  each method whose owner cannot see its hub type: B1b's, no trait's
  test-moves.tsv  each test calling traits' methods: it stays, moves with its owners, or is B1b's and why
  support.tsv     the fixtures and the raw db access: test support on their hub, made plain pub
  lifts.tsv       each method becoming a free function where it is placed, and lifts-calls.tsv each call of one

  handles.tsv, hubs.tsv, calls.tsv  each crate's owner handle (S10's naming rule), the hubs held on it and its call sites: the handle
                  pass's; B1a's hold reads the first alone (mover/src/hold.rs), and only that pass counts the last two's
                  findings (pass_findings)

Hub state stays on the hub, read through accessors: methods-away's private fields."""
import os
import re


def handle_name(crate):
    """S10's name of a crate's handle: its name's words, each capitalised, then `Db` (file-changes: FileChangesDb)."""
    return ''.join(w[:1].upper() + w[1:] for w in crate.rstrip('^').replace('_', '-').split('-')) + 'Db'


def struct_name(unit):
    """The name of the struct a unit names (`<file>#<module path>/<Name>#`), or None for any other unit."""
    d = unit.split('#', 1)[1] if '#' in unit else ''
    if not d.endswith('#') or '#' in d[:-1]:
        return None
    return d[:-1].split('/')[-1]


def handles(placed):
    """Each crate's handle unit, by `placed` (each unit to the crate the simulation places it in); findings for a crate
    with two structs of its handle's name."""
    by_crate = {}
    for unit, crate in placed.items():
        if struct_name(unit) == handle_name(crate):
            by_crate.setdefault(crate.rstrip('^'), []).append(unit)
    found, findings = {}, []
    for crate, units in sorted(by_crate.items()):
        if len(units) == 1:
            found[crate] = units[0]
        else:
            findings.append(f'{crate}: two structs named {handle_name(crate)} placed there: ' + ', '.join(sorted(units)))
    return found, findings


def hub_field(type_name):
    """The field holding a hub on a handle: the hub as it is reached today (the worker guard's `by` names, Serve's
    accessors): its name in lower case (Catalogue: catalogue, UserData: userdata)."""
    return type_name.lower()


def hubs(away, handles):
    """Each handle's hubs, sorted (crate, hub's unit, field), from methods-away's rows (`away`); findings for each crate
    hub methods go to from their types that has no handle. A lift and an `other` method (a value type's) are no hub's:
    they become free functions where they are placed, or stay with their types (free_methods)."""
    rows, homeless = set(), {}
    for r in away:
        if r['kind'] != 'hub':
            continue
        crate = r['method placed in'].rstrip('^')
        if crate not in handles:
            homeless[crate] = homeless.get(crate, 0) + 1
            continue
        if r['private fields read'] or r['private methods called']:
            rows.add((crate, r['type unit'], hub_field(r['type'])))
    findings = [f'{c}: {n} method{" goes" if n == 1 else "s go"} there from their types, and it has no handle ({handle_name(c)})'
                for c, n in sorted(homeless.items())]
    return sorted(rows), findings


def receiver(text, col):
    """The receiver of the method call whose name starts at column `col` of the line `text`: the columns (start, end) of
    the expression before its `.`, read back by matching brackets; None when the line shows none (a call chained from
    the line before, a path's call `T::m(`)."""
    end = col - 1
    if end < 1 or text[end] != '.':
        return None
    i, depth = end, 0
    while i > 0:
        c = text[i - 1]
        if c in ')]':
            depth += 1
        elif c in '([':
            if depth == 0:
                break
            depth -= 1
        elif depth == 0 and not (c.isalnum() or c in '_.:?'):
            break
        i -= 1
    return (i, end) if i < end and depth == 0 else None


def candidates(lines, handle):
    """The bindings typed with the handle `handle` in `lines` (a caller's lines naming it: its parameters, its typed
    locals, its type's fields): each name before a `:` whose type names the handle, sorted."""
    typed = re.compile(r'\b([a-z_][a-z0-9_]*)\s*:\s*[^,;=)]*\b' + re.escape(handle) + r'\b')
    return sorted({m.group(1) for line in lines for m in typed.finditer(line)})


def call_rows(sites, line_of, holders_of):
    """The call sites' rows (file, line, col, end line, end col, text, why; positions as the index gives them) and
    findings. `sites`: each call of a method going to a handle (file, line, the method's name's column, the handle's
    crate, the handle's name, the method's unit, the crate its caller goes to); `line_of(file, line)`: a line's text;
    `holders_of(file, line, crate)`: the bindings of that crate's handle in scope there."""
    rows, findings = [], []
    for file, line, col, crate, handle, method, caller_crate in sites:
        name = '::'.join(re.search(r'impl#\[`?([A-Za-z_][A-Za-z0-9_]*)[^\]]*\]([a-z_][a-z0-9_]*)\(\)\.$', method).groups())
        text = line_of(file, line)
        span = receiver(text, col)
        if span is None:
            findings.append(f'{file}:{line + 1}: {name} called with a receiver not on its line')
            continue
        written = text[span[0]:span[1]]
        if written == 'self' and caller_crate == crate:
            continue
        held = holders_of(file, line, crate)
        if len(held) == 1 and held[0] != written:
            rows.append((file, line, span[0], line, span[1], held[0], f"the caller holds {crate}'s handle as {held[0]}"))
        elif not held:
            findings.append(f"{file}:{line + 1}: {name} called on {written}: no holder of {crate}'s handle ({handle}) in scope")
        elif len(held) > 1:
            findings.append(f"{file}:{line + 1}: {name} called on {written}: several holders of {crate}'s handle: {', '.join(held)}")
    return rows, findings


def sites_of(refs, away, handles, placed, line_of):
    """The call sites' rows and findings from the run (`refs`: refs.json, with each method's sites; `away`: methods-away's
    rows; `handles`: each crate's handle unit; `placed`: each unit's crate; `line_of(file, line)`: the tree's lines)."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    key_of = {refs[k]['file'] + '#' + desc(k): k for k in refs}
    # The functions of each file, innermost first: a call's caller is the first holding its line.
    functions = {}
    for k, r in refs.items():
        if k.endswith(').') and r.get('span'):
            functions.setdefault(r['file'], []).append((r['span'][1] - r['span'][0], r['span'][0], r['span'][1], k))
    for fs in functions.values():
        fs.sort()

    # Each type by its name: a caller's own type, for its fields.
    types_named = {}
    for k in refs:
        d = desc(k)
        if d.endswith('#') and '#' not in d[:-1]:
            types_named.setdefault(d[:-1].split('/')[-1], []).append(k)

    def caller(file, line):
        return next((k for _n, lo, hi, k in functions.get(file, []) if lo <= line <= hi), None)

    def holders(file, line, crate):
        hk = key_of.get(handles[crate])
        k = caller(file, line)
        if hk is None or k is None:
            return []
        name = desc(hk)[:-1].split('/')[-1]
        lo, hi = refs[k]['span']
        own = candidates([line_of(file, n) for n in refs[hk]['refs'].get(file, []) if lo <= n <= hi], name)
        # The caller's own type's fields, read through self.
        m = re.search(r'impl#\[`?([A-Za-z_][A-Za-z0-9_]*)', desc(k))
        types = [t for t in types_named.get(m.group(1), []) if refs[t]['crate'] == refs[k]['crate']] if m else []
        if len(types) == 1 and refs[types[0]].get('span'):
            t = refs[types[0]]
            tlo, thi = t['span']
            own += ['self.' + f for f in candidates([line_of(t['file'], n) for n in refs[hk]['refs'].get(t['file'], []) if tlo <= n <= thi], name)]
        return sorted(set(own))

    sites = []
    for r in away:
        crate = r['method placed in'].rstrip('^')
        k = key_of.get(r['method'])
        if r['kind'] != 'hub' or crate not in handles or k is None or takes_no_receiver(text_of(refs[k], line_of)):
            continue
        for file, spots in refs[k].get('sites', {}).items():
            for line, col, _end in spots:
                c = caller(file, line)
                caller_crate = placed.get(refs[c]['file'] + '#' + desc(c), '').rstrip('^') if c else None
                sites.append((file, line, col, crate, handle_name(crate), r['method'], caller_crate))
    return call_rows(sorted(sites), line_of, holders)


def text_of(ref, line_of):
    """A definition's text from the tree (`ref`: its refs.json entry, with its lines' span), line comments dropped; empty
    without a span."""
    if not ref.get('span'):
        return ''
    lo, hi = ref['span']
    return '\n'.join(re.sub(r'//.*', '', line_of(ref['file'], n)) for n in range(lo, hi + 1))


def takes_no_receiver(text):
    """Whether a method's text (`text_of`) shows its signature with no `self` parameter (no `fn` read: not known, so no)."""
    sig = text.split('{', 1)[0]
    return bool(re.search(r"\bfn\b", sig)) and not re.search(r"\(\s*(&\s*('\w+\s+)?)?(mut\s+)?self\b", sig)


def builds_self(text):
    """Whether a method's body builds its type from its fields (`Self { .. }`, `Self(..)`)."""
    return bool(re.search(r'\bSelf\s*[{(]', text.split('{', 1)[1] if '{' in text else ''))


def lifts_building(lifts, refs, line_of):
    """The findings for test support lifted after its users (`lifts`: follow_rows' lifts rows) whose body builds its type."""
    key_of = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs}
    return [f'{u}: test support lifted to {crate} builds its type, so it stays with it: part it in the source, '
            f'what builds staying a method and what names {crate} going up'
            for u, crate, _why in lifts if u in key_of and builds_self(text_of(refs[key_of[u]], line_of))]


def free_methods(refs, away, free=frozenset(), line_of=None):
    """The methods away that become free functions where they are placed (unit, crate, why), sorted, and findings: a lift
    (placed at the top) or a hub's method taking no receiver (`line_of(file, line)`: the tree's lines, its text read from
    them), and an `other` method whose verdict is `free` (`free`: those units, rules/residue.tsv). A lift taking one is its
    owner's trait's (`traits`). One building its type from its fields is a finding instead: as a free function it would
    need them widened, or it stays with its type. A `with-type` method gets no row: it stays."""
    key_of = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs}
    rows, findings = [], []
    for r in away:
        unit, crate, kind = r['method'], r['method placed in'].rstrip('^'), r['kind']
        k = key_of.get(unit)
        text = text_of(refs[k], line_of) if k is not None and line_of else ''
        if kind == 'lift' and k is not None and not takes_no_receiver(text):
            continue
        if kind == 'lift':
            why = f'lifted to {crate}'
        elif kind == 'other' and unit in free:
            why = f"a free function of {crate}'s (the owner's verdict)"
        elif kind == 'hub' and takes_no_receiver(text):
            why = f"no receiver: a free function of {crate}'s"
        else:
            continue
        if k is None:
            what = 'a lifted method' if kind == 'lift' else 'a method made a free function'
            findings.append(f'{unit}: {what} the index does not read: its calls are not in lifts-calls.tsv')
        elif builds_self(text):
            findings.append(f"{unit}: builds its type from its fields: as a free function of {crate}'s it needs them widened, "
                            'or it stays with its type')
        else:
            rows.append((unit, crate, why))
    return sorted(rows), findings


def lift_rows(refs, away, free=frozenset(), line_of=None):
    """lifts-calls.tsv's rows (file, line, col, end line, end col, unit, why; positions as the index gives them) and
    findings: each call of a method becoming a free function where it is placed (free_methods), by its name's span, for
    the mover to write as a call of that function (`refs`: refs.json, with each method's sites; `away`: methods-away's
    rows)."""
    key_of = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs}
    methods, findings = free_methods(refs, away, free, line_of)
    rows = []
    for unit, crate, why in methods:
        said = f'a call of a method lifted to {crate}' if why.startswith('lifted') else f"a call of a method made a free function of {crate}'s"
        for file, spots in refs[key_of[unit]].get('sites', {}).items():
            rows.extend((file, line, col, line, end, unit, said) for line, col, end in spots)
    return sorted(rows), findings


def pass_findings(handle_pass, handles, hubs, calls, lifts):
    """The findings of the mover's tables a check counts, by pass (docs/versions/0.20.md, "Extension traits, in two
    passes"): the handles' and the lifts' in both; the hubs' and the call sites' only in the handle pass (`handle_pass`,
    B1b), as B1a's mover reads neither table."""
    return handles + (hubs + calls if handle_pass else []) + lifts


# The move's extension traits (the owner, 2026-12-17): each owner's methods of a hub, the lifts among them, are one trait
# per hub type in the owner's crate, implemented for the hub there with their bodies; hub state is read through accessors
# (methods-away's private fields). traits.tsv, trait-uses.tsv and b1b-owners.tsv are the mover's.

def crate_folder(crate, today):
    """A crate's folder: the move renames a crate and leaves its folder as it is (`today`: new name -> today's; a made crate's is
    its name)."""
    return f"crates/{(today or {}).get(crate.rstrip('^'), crate.rstrip('^'))}/"


def trait_name(crate, type_name):
    """An owner's trait on a hub type: the owner's words, each capitalised, then `Data` for the user data's (UserData), else
    the type's name (discography on Catalogue: DiscographyCatalogue). Where the two are one word, the hub's extension: the
    catalogue's on Catalogue is CatalogueExt, the libraries' on Library LibraryExt (the owner, 2026-12-18)."""
    owner = ''.join(w[:1].upper() + w[1:] for w in crate.rstrip('^').replace('_', '-').split('-'))
    hub = 'Data' if type_name == 'UserData' else type_name
    return hub + 'Ext' if owner in (hub, hub + 's', hub[:-1] + 'ies') else owner + hub


def trait_file(home, trait):
    """A trait's file: its name in snake case, in its crate's home folder."""
    return home + re.sub(r'(?<!^)(?=[A-Z])', '_', trait).lower() + '.rs'


def homes(placed, today=None):
    """Each crate's home: the folder holding most of its own files placed in it, those in its folder today (`placed`: each
    unit's and file's crate; a unit, `file#symbol`, is no file). A file the plan brings in from another crate is not its
    home; a crate with none has none here. A tie goes to the first folder by name. `today`: a renamed
    crate's name today."""
    by = {}
    for name, crate in placed.items():
        if '#' in name or not name.endswith('.rs') or not crate or not name.startswith(crate_folder(crate, today)):
            continue
        folder = name.rsplit('/', 1)[0] + '/'
        counts = by.setdefault(crate.rstrip('^'), {})
        counts[folder] = counts.get(folder, 0) + 1
    return {c: min(n, key=lambda d: (-n[d], d)) for c, n in by.items()}


def traits(away, free, tier, home, today=None):
    """traits.tsv's rows (unit, trait, crate, file, why) and b1b-owners.tsv's (unit, crate, the type's crate, why), each
    sorted: each hub's method or lift placed away with a receiver (`free`: the units becoming free functions instead) is
    its owner's trait's, where the owner sees the hub type (a higher tier); else B1b's. `home`: each crate's home folder;
    `today`: a renamed crate's name today."""
    rows, below = [], []
    for r in away:
        # Test support stays on its hub as it is, an inherent method (B1a dry run on tables 143: pretend_read_for_tests).
        if r['kind'] not in ('hub', 'lift') or r['method'] in free or '/testing/' in r['method']:
            continue
        crate, at = r['method placed in'].rstrip('^'), r['type placed in'].rstrip('^')
        if tier.get(crate, -1) <= tier.get(at, 99):
            below.append((r['method'], crate, at, f"its owner cannot see {r['type']} (in {at})"))
            continue
        name = trait_name(crate, r['type'])
        rows.append((r['method'], name, crate, trait_file(home.get(crate, crate_folder(crate, today) + 'src/'), name),
                     f"{crate}'s methods of {r['type']}"))
    return sorted(rows), sorted(below)


def tests_impl_apart(rows, units, refs, placed, tier):
    """The findings for a trait's methods (traits.tsv's `rows`) in an impl of test support that the mover places in another
    crate than their trait's. Such an impl is no unit of the plan (`units`: the plan's): the cut takes it whole where what it
    names in its own file goes, the highest where those part (cut::followed); a field goes with its type. A file's
    methods on one type are read as one impl; `placed`: unit or file -> crate after the move."""
    impls = {}
    for unit, _trait, crate, *_ in rows:
        if unit not in units:
            impls.setdefault(unit.rsplit(']', 1)[0], []).append((unit, crate.rstrip('^')))
    of_file = {}
    for k, r in refs.items():
        if _desc(k) and not _desc(k).endswith('/'):
            of_file.setdefault(r['file'], []).append((r['file'] + '#' + _desc(k), r))
    out = []
    for held in impls.values():
        file, own = held[0][0].split('#', 1)[0], {u for u, _c in held}
        spans = [r['span'] for u, r in of_file.get(file, ()) if u in own and r.get('span')]
        named = {(placed.get(u) or placed.get(re.sub(r'#[^/#]+#?$', '#', u)) or placed.get(file) or '').rstrip('^')
                 for u, r in of_file.get(file, ()) if u not in own
                 and any(s[0] <= n <= s[-1] for n in r.get('refs', {}).get(file, ()) for s in spans)}
        at = max(sorted(named), key=lambda c: tier.get(c, -1), default=None)
        out += [f"test support apart: {u} is {c}'s by its rule, and the mover takes its impl to {at}, where what it names goes"
                for u, c in held if at and c != at]
    return out


def to_promote(rows):
    """The findings for private test support the move needs public (support.tsv's rows: unit, crate, now, after, why, kind,
    place): a commit of the source's, made before the move, as the mover changes no test's module."""
    return [f'to promote first: {u} ({now} in {crate}; tests landing elsewhere need it pub, in {place})'
            for u, crate, now, _after, _why, kind, place in rows if kind == 'promoted' and now != 'pub']


def uncovered(methods, final, covered, units=None):
    """The findings for the inherent methods the move parts from their type with no way to compile there (`methods`:
    method-types' rows (method, type unit); `final(unit)`: the crate the unit ends in, `-` where it is deleted;
    `covered`: the units with a traits or a lifts row; `units`: the plan's units). A method with no unit of its own (under
    a test cfg) has no row: the mover's cut takes the impl holding it where its self type goes, so it is never parted."""
    out = []
    for method, of in sorted(methods):
        to, at = (final(method) or '').rstrip('^'), (final(of) or '').rstrip('^')
        if method in covered or to in ('', '-', at) or (units is not None and method not in units):
            continue
        if re.search(r'/(testing|tests|\w+_tests)/impl#', method) and of.rpartition('/')[0] == method.split('/impl#')[0]:
            continue  # a testing or tests module's own type: the cut sends an impl there with its self type (cut::impls_of)
        name = of.rstrip('#').replace('#', '/').rsplit('/', 1)[-1]
        out.append(f'parted: {method} goes to {to}, its type {name} is in {at}, with no row in traits.tsv or lifts.tsv: '
                   "an inherent impl cannot leave its type's crate")
    return out


def ends_in(units, placed, crates):
    """Where a unit ends in B1a, as a function of its name: its own row in the plan (`units`: target-units' rows, unit
    first), else its own place (`placed`), else its file's row or place, else the crate it is in today (`crates`: file ->
    crate). A type the rules dissolve (`-`) is dissolved by B1b: in B1a it stands where it stands today."""
    to = {r[0]: r[2] for r in units}

    def final(unit):
        file = unit.split('#', 1)[0]
        here = crates.get(file)
        end = next((c for c in (to.get(unit), placed.get(unit), to.get(file), placed.get(file)) if c), here)
        return here if end == '-' and unit.endswith('#') else end
    return final


def trait_uses(refs, rows, placed, tier, tests=None):
    """trait-uses.tsv's rows (file, line, col, end line, end col, unit, how, why; the method name's span as the index gives
    it), sorted: each call of a trait's method (`rows`: traits.tsv's) is `use` where its caller's crate (`placed`) is the
    trait's or above it, else `in_store`, a forwarder kept in the hub's crate (B1b). A call from the same trait's method
    needs no row. One from a function the plan places nowhere (a test) follows its test (`tests`: test-moves' how and
    crate by test): `use` where it stays or moves; on B1b's list, from where it is for now, `use` or `in_store` as any other
    call (the bodies parked in the store until B1b). A call outside any function takes its
    file's crate."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    tests = tests or {}
    key_of = {refs[k]['file'] + '#' + desc(k): k for k in refs}
    functions = {}
    for k, r in refs.items():
        if k.endswith(').') and r.get('span'):
            functions.setdefault(r['file'], []).append((r['span'][1] - r['span'][0], r['span'][0], r['span'][1], k))
    for fs in functions.values():
        fs.sort()
    trait_of = {r[0]: r[1] for r in rows}
    out = []
    for unit, trait, crate, _file, _why in rows:
        k = key_of.get(unit)
        for file, spots in (refs[k].get('sites', {}) if k is not None else {}).items():
            for line, col, end in spots:
                c = next((f for _n, lo, hi, f in functions.get(file, []) if lo <= line <= hi), None)
                cu = refs[c]['file'] + '#' + desc(c) if c else None
                if cu is not None and trait_of.get(cu) == trait:
                    continue
                if cu is not None and cu not in placed:
                    how, at = tests.get(cu, ('', ''))
                    if how in ('stay', 'move'):
                        verb = 'staying in' if how == 'stay' else 'moving to'
                        out.append((file, line, col, line, end, unit, 'use', f'a test {verb} {at} sees {trait} ({crate})'))
                    elif how == 'b1b':
                        # Where it is until B1b places it, its own crate (what keeps it is private there, whatever its file's
                        # place): a use where that sees the trait, else a forwarder in store.
                        here = refs[c].get('crate', '') or (placed.get(file) or '').rstrip('^')
                        if here == crate or tier.get(here, -1) > tier.get(crate, 99):
                            out.append((file, line, col, line, end, unit, 'use', f"a test on B1b's list, in {here} for now, sees {trait} ({crate})"))
                        else:
                            out.append((file, line, col, line, end, unit, 'in_store',
                                        f"{here} is below {trait} ({crate}): a forwarder in the hub's crate (B1b)"))
                    else:
                        out.append((file, line, col, line, end, unit, 'test', "a test's call: it goes where its test goes, the mover's"))
                    continue
                at = (placed.get(cu) if cu is not None else placed.get(file) or '').rstrip('^')
                if at == crate or tier.get(at, -1) > tier.get(crate, 99):
                    out.append((file, line, col, line, end, unit, 'use', f'{at} sees {trait} ({crate})'))
                else:
                    out.append((file, line, col, line, end, unit, 'in_store',
                                f"{at} is below {trait} ({crate}): a forwarder in the hub's crate (B1b)"))
    return sorted(out)


def test_moves(refs, rows, placed, tier, line_of, accessors=frozenset(), support=frozenset(), testing=frozenset(),
               exported=frozenset(), open_crates=frozenset()):
    """test-moves.tsv's rows (test, file, how, crate, the moved methods it calls, why), sorted: where each function the
    plan places nowhere (a test, or a test's helper) calling traits' methods (`rows`: traits.tsv's), directly or through
    such a helper, goes (the owner, 2026-12-18):
      0  `stay`: its crate (its file's in the plan, or its folder's) already sees every owner it calls
      1  the fixtures and the raw db access (`support`) are test support on their hub, no owner's, reachable from all
      2  `move`: to its one owner's crate, or to the highest of several when that one sees the rest; the crates of the
         items it uses above its own crate count as owners here (the owner, 2026-12-18, by question)
      else `b1b`, with the reason: sibling owners, an item above the crate or beside it, or one private where it stays.
    An item stays reachable where it goes with the test, or where the crate sees its crate (`placed`, `tier`) and it is
    plain `pub` (`line_of(file, line)`: the tree's lines), a trait's method, an item a macro makes (its line declares
    nothing), test support, a hub's field with an accessor (`accessors`: those fields' units), or an item exported for tests
    (`exported`: units, rules/test-exports.tsv; the owner, 2026-12-18, by question). Test support in a crate of
    `open_crates` (a test-only one that depends on no crate of its own) is seen from every crate: its dev-dependency closes
    no loop."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    def unit(k):
        return refs[k]['file'] + '#' + desc(k)

    def place_of(s):
        """Where `s` goes: its own placed row, else its type's (a field, member or variant has none of its own); none:
        unplaced."""
        u = unit(s)
        m = re.match(r'(.*[/#])([A-Za-z0-9_]+)#[^/#]+#?$', u)
        return (placed.get(u) or (placed.get(m.group(1) + m.group(2) + '#') if m else None) or '').rstrip('^')

    functions = {}
    for k, r in refs.items():
        if k.endswith(').') and r.get('span'):
            functions.setdefault(r['file'], []).append((r['span'][1] - r['span'][0], r['span'][0], r['span'][1], k))
    for fs in functions.values():
        fs.sort()
    tests = {k for fs in functions.values() for _n, _lo, _hi, k in fs if unit(k) not in placed}
    owner_of = {r[0]: r[2] for r in rows if r[0] not in support}
    uses = {t: set() for t in tests}
    holder = {}  # (file, line): the innermost function holding it, read once
    for s, r in refs.items():
        for file, lines in r.get('refs', {}).items():
            for line in lines:
                if (file, line) not in holder:
                    holder[(file, line)] = next((k for _n, lo, hi, k in functions.get(file, []) if lo <= line <= hi), None)
                c = holder[(file, line)]
                if c in uses and c != s:
                    uses[c].add(s)
    direct = {t: sorted(unit(s) for s in used if unit(s) in owner_of) for t, used in uses.items()}
    owners = {t: {owner_of[m] for m in ms} for t, ms in direct.items()}
    for _ in range(len(tests)):  # a helper's owners are its callers' too, to a fixed point
        grew = False
        for t, used in uses.items():
            more = set().union(*(owners[h] for h in used if h in owners)) - owners[t]
            if more:
                owners[t] |= more
                grew = True
        if not grew:
            break
    reachable = frozenset(accessors) | frozenset(support) | frozenset(exported)

    def sees(c, o):
        return c == o or tier.get(c, -1) > tier.get(o, 99)

    def blocked(used, crate):
        for s in sorted(used, key=unit):
            u, at = unit(s), place_of(s)
            if u in testing:  # test support: reached through the dev-dependency on its crate, where the crate sees it
                home = own_crate(s)
                if home and home not in open_crates and not sees(crate, home):
                    return f'uses test support {u}, in {home}, which {crate} cannot see'
                continue
            if s in uses or u in owner_of or at in ('', '-', crate):
                continue
            if not sees(crate, at):
                return f'uses {u}, in {at}, which {crate} cannot see'
            text = line_of(refs[s]['file'], refs[s]['line'])
            declares = re.search(r'\b(fn|struct|enum|const|static|type|trait|mod)\b|^\s*[a-z_][a-z0-9_]*\s*:', text)
            trait_method = re.search(r'impl#\[[^\]]*\]\[', u)
            if u not in reachable and declares and not trait_method and not re.match(r'\s*pub\s', text):
                return f'uses {u}, private in {at}'
        return None

    def own_crate(t):
        f = refs[t]['file']
        here = (placed.get(f) or '').rstrip('^')
        if here:
            return here
        m = re.match(r'crates/([^/]+)/', f)
        return m.group(1) if m else ('server' if f.startswith('src/') else '')

    decided = {}
    for t, own in owners.items():
        here = own_crate(t)
        # The items it uses going where its crate cannot see them (above it, or a peer: OWN-1): it cannot stay, with or without
        # owners (B0 dry run 7).
        above = {at for at in (place_of(s) for s in uses[t] if s not in uses)
                 if at not in ('', '-') and here and not sees(here, at)} - set(own)
        if not own and not above:
            if refs[t].get('test'):  # the cut refuses a test with no row: one calling no trait's method stays where it is
                decided[t] = ('stay', here, '', "calls no trait's method: it stays where it is")
            continue
        if not own and not refs[t].get('test'):
            continue
        methods = ','.join(direct[t])
        if unit(t) in testing:
            decided[t] = ('stay', here, methods, "test support on its hub, no owner's")
            continue
        if here and not above and all(sees(here, o) for o in own) and not blocked(uses[t], here):
            decided[t] = ('stay', here, methods, f'{here} sees every owner it calls')
            continue
        own = set(own) | above
        top = max(sorted(own), key=lambda c: tier.get(c, -1))
        if any(not sees(top, o) for o in own):
            decided[t] = ('b1b', '', methods, 'sibling owners: ' + ', '.join(sorted(own)))
            continue
        why = blocked(uses[t], top)
        if why:
            decided[t] = ('b1b', '', methods, why)
        elif above:
            decided[t] = ('move', top, methods, 'the highest crate of its owners and of the items it uses above its own (the owner, '
                          '2026-12-18, by question), which sees the rest: ' + ', '.join(sorted(own)))
        elif len(own) > 1:
            decided[t] = ('move', top, methods, 'the highest of its owners, which sees the rest: ' + ', '.join(sorted(own)))
        else:
            decided[t] = ('move', top, methods, f'its moved methods all go to {top}')
    # A helper shared by tests landing in different crates cannot be copied (the clones check): a test that would move away
    # (unless the helper is public test support, `testing`: reached through the dev-dependency on its crate)
    # from tests landing elsewhere is B1b's. A test calling no trait's method stays where it is.
    # A B1b test lands in its own crate for now: it stays in its file until B1b decides (and B0 keeps it there).
    lands = {t: (decided[t][1] if decided[t][0] != 'b1b' else own_crate(t)) if t in decided else own_crate(t) for t in tests}
    def test_local(h):
        # An item no function, placed nowhere and declared under a test cfg, in a test file or a tests module. Not a
        # module (a path), a type's member (it goes with its type), nor public test support (`testing`): a private
        # `testing` module's item is a helper as a tests module's is (B1a dry run on tables 143: track_intake's).
        r, last = refs[h], desc(h).split(' ')[-1]
        if last.endswith('/') or re.search(r'#[^/#]+\.$', last) or unit(h) in testing:
            return False
        if any(lo < r['line'] <= hi for _n, lo, hi, k in functions.get(r['file'], []) if k != h):
            return False  # declared inside a function's body: that function's own
        return (h not in tests and unit(h) not in placed and (r.get('test') or under_test_cfg(r['file'], r['line'], line_of)
                or re.search(r'(^|/)(tests|[a-z0-9_]+_tests)/', desc(h).split(' ')[-1])))

    callers = {}
    for t in tests:
        for h in uses[t]:
            if (h in tests and h != t) or (h in refs and test_local(h)):
                callers.setdefault(h, set()).add(t)
    for t, (how, crate, methods, _why) in list(decided.items()):
        if how != 'move':
            continue
        for h in sorted((h for h in uses[t] if h in callers and unit(h) not in testing), key=unit):
            stay = {c for c in callers[h] - {t} if lands[c] and lands[c] != crate and decided.get(c, ('stay',))[0] in ('stay', 'b1b')}
            away = sorted({lands[c] for c in callers[h] - {t} if lands[c] and lands[c] != crate} - {lands[c] for c in stay})
            if stay:
                decided[t] = ('b1b', '', methods, f'shares a helper with tests that stay: {unit(h)}')
                break
            if away:
                decided[t] = ('b1b', '', methods, f"shares a helper with tests that move to {', '.join(away)}: {unit(h)}")
                break
    return sorted((unit(t), refs[t]['file']) + d for t, d in decided.items())


def unsplittable(rows, refs, line_of):
    """What the cut cannot part, as findings (B1a dry runs on tables 143 and 144): a test row of an integration test file
    (a crate's `tests/`: no library's file, never cut) that moves; and a tests' module with a visibility (other files may
    name its items: split before the move, as the promotion is) whose tests land in two crates, or whose items other files
    name (dry run at 474f21121: discover.rs' missing_tests, shared with playing's tests). Neither can wait for B1b:
    a test whose uses leave its crate's reach moves (B1a compiles on its own). `rows`: test-moves' rows after the follow."""
    key_of = {r['file'] + '#' + _desc(k): k for k, r in refs.items() if _desc(k)}
    modules = {(r['file'], _desc(k)): k for k, r in refs.items() if _desc(k).endswith('/')}
    out, by_module = [], {}
    for t, file, how, crate, *_ in rows:
        if how == 'move' and re.match(r'crates/[^/]+/tests/', file):
            out.append(f'unsplittable: {t} moves to {crate} from an integration test file, which the cut does not part')
        k = key_of.get(t)
        if not k:
            continue
        segs = _desc(k).split('/')[:-1]
        for i in range(len(segs), 0, -1):
            m = modules.get((file, '/'.join(segs[:i]) + '/'))
            if not m:
                continue
            # The test's own module only: a public one holding a private tests module is none (shape at 474f21121: run::cost).
            if re.match(r'\s*pub\b', line_of(refs[m]['file'], refs[m]['line'])):
                by_module.setdefault(refs[m]['file'] + '#' + _desc(m), set()).add(crate)
            break
    named_elsewhere = set()
    for m in by_module:
        mf, md = m.split('#', 1)
        if any(r['file'] == mf and _desc(k).startswith(md) and _desc(k) != md and not r.get('test')
               and any(f != mf for f in r.get('refs', {})) for k, r in refs.items()):
            named_elsewhere.add(m)
    for m, lands in sorted(by_module.items()):
        if len(lands) > 1:
            said = ', '.join(sorted(lands))
            out.append(f"unsplittable: the tests of {m}, a tests' module with a visibility, land in {said}: split it before the move")
        elif m in named_elsewhere:
            out.append(f"unsplittable: {m}, a tests' module with a visibility, holds items other files name: split it before the "
                       "move, those into its parent's testing module")
    return sorted(out)


def support_changes(refs, units, placed, line_of):
    """support.tsv's rows (unit, crate, its visibility now, after, why), sorted: each test support item (`units`: the
    fixtures and the raw db access) becomes plain `pub` on its hub, for the tests that move away from it."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    out = []
    for k, r in refs.items():
        u = r['file'] + '#' + desc(k)
        if u not in units:
            continue
        text = line_of(r['file'], r['line'])
        now = 'pub(crate)' if re.match(r'\s*pub\(crate\)', text) else 'pub' if re.match(r'\s*pub\s', text) else 'private'
        out.append((u, (placed.get(u) or '').rstrip('^'), now, 'pub', "test support on its hub, no owner's", 'hub', ''))
    return sorted(out)


def export_rules(path):
    """rules/test-exports.tsv as unit -> why: tab-separated, blank lines and `#` lines left out; none without the file."""
    if not os.path.exists(path):
        return {}
    with open(path, encoding='utf-8') as f:
        return dict(l.rstrip('\n').split('\t')[:2] for l in f if l.strip() and not l.startswith('#'))


def test_exports(refs, rules, placed, line_of, modules):
    """support.tsv's rows (unit, crate, now, after, why), sorted, for the items exported for tests (`rules`: unit -> why,
    rules/test-exports.tsv; the owner, 2026-12-18, by question): a pub forwarder in the item's module's pub test-utils module
    (`modules`: those there are; a new one where there is none) makes it test-visible. `pub use` cannot widen a private item,
    so a forwarder: a const for a const, a fn for a fn. Its own visibility stays as it is."""
    key_of = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _desc(k)}
    out = []
    for u, why in rules.items():
        k = key_of.get(u)
        if k is None:
            continue
        d = _desc(k)
        target = d[:d.rfind('/') + 1] + 'testing/'
        there = k.rsplit(' ', 1)[0] + ' ' + target in modules
        vis = re.match(r'\s*(pub(\([^)]*\))?)\s', line_of(refs[k]['file'], refs[k]['line']))
        now = vis.group(1) if vis else 'private'
        out.append((u, (placed.get(u) or '').rstrip('^'), now, now,
                    f'test-visible through a pub forwarder in {target}, '
                    + ('the pub test-utils module there' if there else 'a new pub test-utils module')
                    + f' (`pub use` cannot widen it): {why}', 'forwarder', rust_path(target) + forwarder_name(d)))
    return sorted(out)


def rust_path(module):
    """A module's path in its crate, as Rust writes it: `catalogue/parts/testing/` -> `catalogue::parts::testing`."""
    return module.strip('/').replace('/', '::')


def forwarder_name(desc):
    """A forwarder's name where it differs from its item's, as `, as <name>`: a method's is a free fn named for its type
    (`impl#[Journal]db().` -> `journal_db`, taking the journal); a const's or a free fn's is its own (empty)."""
    m = re.search(r'impl#\[`?([A-Za-z0-9_]+)[^\]]*\]([a-z0-9_]+)\(\)\.$', desc)
    return f', as {re.sub(r"(?<!^)([A-Z])", r"_\1", m.group(1)).lower()}_{m.group(2)}' if m else ''


def support_places(rows):
    """The findings for support.tsv's rows (unit, crate, now, after, why, kind, place): a promoted or forwarder row needs a
    place (its testing module's Rust path), a hub or dev-dependency row has none, and every row has one of the four kinds."""
    out = []
    for r in rows:
        kind, place = r[5], r[6]
        if kind in ('promoted', 'forwarder') and not place:
            out.append(f'support: a {kind} row with no place: {r[0]}')
        elif kind in ('hub', 'dev-dependency') and place:
            out.append(f'support: a {kind} row with a place: {r[0]}')
        elif kind not in ('hub', 'promoted', 'forwarder', 'dev-dependency'):
            out.append(f'support: a row of no kind: {r[0]}')
    return out


_TEST_CFG = re.compile(r'#!?\[\s*cfg\s*\((?!\s*not\b).*\btest\b')
_TEST_UTILS = re.compile(r'#!?\[\s*cfg\s*\((?!\s*not\b).*feature = "test-utils"')


def _attached(file, n, line_of):
    """The attribute and doc lines directly above line `n` (0-based), nearest first: they stop at a blank line or code."""
    out, i = [], n - 1
    while i >= 0 and line_of(file, i).strip().startswith(('#[', '//')):
        out.append(line_of(file, i).strip())
        i -= 1
    return out


def under_test_cfg(file, n, line_of, cfg=_TEST_CFG):
    """Whether the item at line `n` (0-based; `line_of(file, n)`: its file's lines) is test-only: a test cfg
    (`cfg(test)`, `cfg(any(test, ..))`, the test-utils feature; not `cfg(not(test))`) among its own attributes, its
    impl's or trait's, or a module's holding it, or the file's `#![cfg(test)]`. Another item's cfg above it, past a
    blank line, is not its own (`moment::now_secs()`, under `PINNED`'s)."""
    if any(cfg.search(a) for a in _attached(file, n, line_of)):
        return True
    text = line_of(file, n)
    indent, i = len(text) - len(text.lstrip()), n - 1
    while i >= 0 and indent > 0:
        t = line_of(file, i)
        s = t.strip()
        if s and not s.startswith(('//', '#[')) and len(t) - len(t.lstrip()) < indent:
            if re.match(r'(pub(\([^)]*\))?\s+)?(unsafe\s+)?(impl|mod|trait)\b', s) \
                    and any(cfg.search(a) for a in _attached(file, i, line_of)):
                return True
            indent = len(t) - len(t.lstrip())
        i -= 1
    return any(line_of(file, j).strip().startswith('#![') and cfg.search(line_of(file, j)) for j in range(40))


def _desc(k):
    return k.split(' ', 4)[4] if k.count(' ') >= 4 else ''


def public_modules(refs, line_of, lines_of=None):
    """The modules built for tests elsewhere, as keys: a `pub mod` under `#[cfg(any(test, feature = "test-utils"))]`, declared
    inline or in its parent's file (`pub mod fence;`, `lines_of(file)`: a file's lines, None where there is none)."""
    out = set()
    for k, r in refs.items():
        d = _desc(k)
        if not d.endswith('/'):
            continue
        text = line_of(r['file'], r['line'])
        if re.match(r'\s*pub\s+mod\s', text):
            first = r.get('span', [r['line'] - 3])[0]
            if any('feature = "test-utils"' in line_of(r['file'], n) for n in range(first, r['line'])):
                out.add(k)
            continue
        if lines_of is None or re.match(r'\s*(pub(\([^)]*\))?\s+)?mod\s', text):
            continue
        name = d.rstrip('/').rsplit('/', 1)[-1]
        here = r['file'][:-len('/mod.rs')] if r['file'].endswith('/mod.rs') else r['file'][:-len('.rs')]
        up = here.rsplit('/', 1)[0]
        for parent in (up + '.rs', up + '/mod.rs', up + '/lib.rs', up + '/main.rs'):
            lines = lines_of(parent) or []
            at = next((i for i, line in enumerate(lines) if re.match(rf'\s*pub\s+mod\s+{re.escape(name)}\s*;', line)), None)
            if at is not None:
                if any('feature = "test-utils"' in line for line in lines[max(0, at - 4):at]):
                    out.add(k)
                break
    return frozenset(out)


def public_testing(refs, line_of, lines_of=None):
    """The public test support of the codebase's own pattern: each `pub` item (fn, type, const) in a public module built for tests elsewhere
    ([`public_modules`]), as units. A test in another crate reaches it through its dev-dependency on that crate with the
    feature; a private `mod tests` it cannot reach."""
    modules = public_modules(refs, line_of, lines_of)
    out = set()
    for k, r in refs.items():
        d = _desc(k)
        if not d.endswith('/') and k.rsplit(' ', 1)[0] + ' ' + d[:d.rfind('/') + 1] in modules \
                and re.match(r'\s*pub\s', line_of(r['file'], r['line'])):
            out.add(r['file'] + '#' + d)
    return frozenset(out)


def gated_support(refs, line_of):
    """Each `pub` item built for tests elsewhere wherever it stands (`#[cfg(any(test, feature = "test-utils"))]` on it, its
    impl or its module), as units: `Turn::for_tests` in its type's own impl. A crate whose moved tests use one needs the
    feature (`dev_features`) as for a testing module's item; its place is the plan's as any item's."""
    return frozenset(r['file'] + '#' + _desc(k) for k, r in refs.items() if _desc(k) and not _desc(k).endswith('/')
                     and re.match(r'\s*pub\s', line_of(r['file'], r['line']))
                     and under_test_cfg(r['file'], r['line'], line_of, _TEST_UTILS))


def promote(run, refs, testing, line_of, modules):
    """The owner, 2026-12-18 ("promote now, in B1a"): a private test helper holding a test back (`run(testing)`: test-moves'
    rows with that test support) becomes pub test support, with the private test helpers it calls, in its parent's pub
    test-utils module (`modules`: those there are; a new one where there is none); its tests are placed as if it were
    reachable. test-moves' rows then, and support.tsv's for the promoted (unit, crate, now, after, why), sorted."""
    key_of = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _desc(k)}

    def test_only(k):
        """A test fn, an item in a `tests` or `*_tests` module (the index marks test fns only), or one under a test cfg:
        its own, its impl's or its module's (the mover agrees: an item without one is not promoted)."""
        r = refs[k]
        in_tests = any(re.fullmatch(r'tests|[a-z0-9_]+_tests', s) for s in _desc(k).split('/')[:-1])
        return r.get('test') or in_tests or under_test_cfg(r['file'], r['line'], line_of)

    def in_reach(c, h):
        """Whether [c] is in reach of helper [h] as it is, from [h]'s new home: its parent's testing module, a child of
        that parent, sees the parent's private items and its ancestors' (Rust's privacy), in the same crate."""
        if refs[c].get('crate') != refs[h].get('crate'):
            return False
        d = _desc(h)
        up = d[:d.rfind('/')].rsplit('/', 1)
        parent = up[0] + '/' if len(up) > 1 else ''
        dc = _desc(c)
        module = dc[:dc.index('impl#')] if 'impl#' in dc else dc[:dc.rfind('/') + 1]
        return parent.startswith(module)

    def callees(k):
        r, (lo, hi) = refs[k], refs[k]['span']
        return {u for u, c in key_of.items() if _desc(c).endswith(').') and c != k
                and any(lo <= n <= hi for n in refs[c].get('refs', {}).get(r['file'], []))}

    promoted = set()
    for _ in range(20):  # what a promotion frees may share another helper: to a fixed point
        moves = run(frozenset(testing) | frozenset(promoted))
        held = {row[5].rsplit(': ', 1)[1] for row in moves if row[5].startswith('shares a helper')}
        new = {h for h in held - promoted - set(testing) if h in key_of and test_only(key_of[h])}
        if not new:
            break
        while new:
            promoted |= new
            new = {c for h in new for c in callees(key_of[h]) if c not in promoted and c not in testing and test_only(key_of[c])
                   and not in_reach(key_of[c], key_of[h])}
    else:
        moves = run(frozenset(testing) | frozenset(promoted))
    # A promotion that frees no test is none: as test support the item is still out of reach where its tests land.
    blockers = {row[5].split('uses test support ', 1)[1].split(', in ', 1)[0] for row in moves if row[5].startswith('uses test support ')}
    for h in sorted(blockers & promoted):
        trial = run(frozenset(testing) | frozenset(promoted - {h}))
        if [r[:4] for r in trial] == [r[:4] for r in moves]:
            promoted.discard(h)
            moves = trial
    # A promoted method of a type declared in a tests module: the type goes with it, else the testing module would hold
    # an impl of a type it cannot see.
    for u in sorted(promoted):
        m = re.match(r'(.*/)impl#\[`?([A-Za-z0-9_]+)', _desc(key_of[u]))
        if m and re.fullmatch(r'tests|[a-z0-9_]+_tests', m.group(1).rstrip('/').rsplit('/', 1)[-1]):
            promoted |= {v for v, c in key_of.items() if _desc(c) == m.group(1) + m.group(2) + '#'}
    rows = []
    for u in sorted(promoted):
        k = key_of[u]
        d = _desc(k)
        m = d[:d.rfind('/') + 1]
        seg = m.rstrip('/').rsplit('/', 1)[-1]
        parent = m[:len(m) - len(seg) - 1] if re.fullmatch(r'tests|testing|[a-z0-9_]+_tests', seg) else m
        rows.append(promoted_row(u, k, parent + 'testing/', refs, line_of, modules))
    return moves, rows


def promoted_row(u, k, target, refs, line_of, modules, why=''):
    """support.tsv's row for test support promoted into `target` (a module path with `/`): (unit, crate, now, after, why,
    kind, place); `why` adds the reason."""
    there = k.rsplit(' ', 1)[0] + ' ' + target in modules
    vis = re.match(r'\s*(pub(\([^)]*\))?)\s', line_of(refs[k]['file'], refs[k]['line']))
    return (u, refs[k].get('crate', ''), vis.group(1) if vis else 'private', 'pub',
            f"test support, promoted (the owner, 2026-12-18): into {target}, "
            + ('the pub test-utils module there' if there else 'a new pub test-utils module') + why, 'promoted', rust_path(target))


def dev_features(refs, moves, used, cargo_of, test_crates=frozenset(), today=None):
    """support.tsv's rows for the owner crates (Cargo.toml, crate, now, after, why), sorted: each crate whose moved tests
    (`moves`: test-moves' rows) use test support of another crate (`used`: units) needs a dev-dependency on that crate with
    its `test-utils` feature. A crate already holding it needs no row; `cargo_of(crate)` is its Cargo.toml, None if none. A test-only crate (`test_crates`) takes the dev-dependency
    with no feature: it has none, its whole API being test support. `today`: a renamed
    crate's name today (new name -> today's), by which its folder, its manifest and its own test support go."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    names = today or {}
    key_of = {refs[k]['file'] + '#' + desc(k): k for k in refs}
    spans = {}
    for t, file, how, crate, *_ in moves:
        if how == 'move' and t in key_of:
            lo, hi = refs[key_of[t]]['span']
            spans.setdefault(file, []).append((lo, hi, crate))
    need = {}
    for u in sorted(used):
        k = key_of.get(u)
        dep = refs[k].get('crate', '') if k else ''
        for file, lines in (refs[k].get('refs', {}) if k else {}).items():
            for line in lines:
                for lo, hi, crate in spans.get(file, []):
                    if lo <= line <= hi and names.get(crate, crate) != dep:
                        need.setdefault((crate, dep), u)
    out = []
    for (crate, dep), u in need.items():
        text = cargo_of(names.get(crate, crate))
        dev = re.search(r'^\[dev-dependencies\]\n(.*?)(?=^\[|\Z)', text, re.S | re.M) if text is not None else None
        plain = dep in test_crates
        wanted = rf'^cratarr-{re.escape(dep)}\s*[.=]' if plain else rf'^cratarr-{re.escape(dep)}\s*=.*"test-utils"'
        if dev and re.search(wanted, dev.group(1), re.M):
            continue
        out.append((crate_folder(crate, today) + 'Cargo.toml', crate, 'no Cargo.toml' if text is None else 'without it',
                    f'cratarr-{dep} dev-dependency' + ('' if plain else ', features ["test-utils"]'), f"its moved tests use {dep}'s test support: {u}", 'dev-dependency', ''))
    return sorted(out)


def test_fns(refs, moves):
    """test-moves.tsv's rows as the cut reads them: test fns only. A non-test item in a tests module (a helper, an impl's
    method) goes with the tests naming it, the cut's own rule: no row of its own."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    not_tests = {refs[k]['file'] + '#' + desc(k) for k in refs if refs[k].get('test') is False}
    return [r for r in moves if r[0] not in not_tests]


def unnamed(refs, rows):
    """The table against the workspace's test fns, both ways: (test fns with no row, rows naming no test fn), sorted. The
    cut refuses a test with no row by name."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    fns = {refs[k]['file'] + '#' + desc(k) for k in refs if refs[k].get('test') and k.endswith(').')}
    named = {r[0] for r in rows}
    return sorted(fns - named), sorted(named - fns)


_TEST_ATTR = re.compile(r'#\[\s*(tokio::)?test\b')


def marked_tests(refs, line_of):
    """The test fns as the source has them (the index marks tests by file alone): each fn under #[test] or
    #[tokio::test(...)], read upward from its name's line (`line_of(file, line)`, 0-based) through its signature, doc
    comments and other attributes, to the end of the item before."""
    out = set()
    for k, r in refs.items():
        if not k.endswith(').') or 'line' not in r:
            continue
        n, seen = r['line'], 0
        while n > 0 and seen < 40:
            n, seen = n - 1, seen + 1
            text = line_of(r['file'], n).strip()
            if _TEST_ATTR.match(text):
                out.add(k)
                break
            if text.endswith(('}', ';', '{')) and not text.startswith(('#', '//')):
                break
    return frozenset(out)


def test_only_crates(manifests):
    """The test-only crates (`manifests`: crate -> its Cargo.toml's text): those some package names in its dev-dependencies
    and none in its dependencies (cratarr-test-utils: only tests use it, so its pub API is test support as it is)."""
    dev, prod = set(), set()
    for text in manifests.values():
        for head, body in re.findall(r'^\[([^\]]+)\]\n(.*?)(?=^\[|\Z)', text or '', re.S | re.M):
            named = set(re.findall(r'^cratarr-([a-z0-9-]+)\s*[.=]', body, re.M))
            (dev if head.strip() == 'dev-dependencies' else prod if head.strip().endswith('dependencies') else set()).update(named)
    return frozenset(c for c in manifests if c in dev and c not in prod)


def open_test_crates(manifests):
    """The test-only crates (test_only_crates) depending on no crate of their own (`manifests`: crate -> its Cargo.toml's
    text): a dev-dependency on one closes no loop, so every crate sees its test support (test_moves' `open_crates`)."""
    out = set()
    for c in test_only_crates(manifests):
        sections = re.findall(r'^\[([^\]]+)\]\n(.*?)(?=^\[|\Z)', manifests[c] or '', re.S | re.M)
        if not any(re.search(r'^cratarr-[a-z0-9-]+\s*[.=]', body, re.M) for head, body in sections
                   if head.strip().endswith('dependencies') and head.strip() != 'dev-dependencies'):
            out.add(c)
    return frozenset(out)


def promoted_in_test_crates(rows, test_crates):
    """The findings for promoted support rows (unit, crate, now, after, why, kind, place) in a test-only crate: its API is
    test support as it is, never promoted (gating it would break every crate's tests)."""
    return [f'support: a promoted row in a test-only crate ({r[1]}): {r[0]}' for r in rows if r[5] == 'promoted' and r[1] in test_crates]


def module_public(lines_of, crate, segs):
    """Whether a module (`segs`: its path in `crate`) is reachable from outside the crate: each module on its path
    declared plain `pub mod` (in its parent's file, `lines_of(file)`: its lines or None; `pub(crate)` is private)."""
    root = 'src' if crate == 'server' else f'crates/{crate}/src'
    for i, seg in enumerate(segs):
        found = None
        for depth in range(i, -1, -1):  # the parent's file first, then an ancestor's holding it inline
            base = '/'.join((root,) + tuple(segs[:depth]))
            files = (f'{root}/lib.rs', f'{root}/main.rs') if depth == 0 else (base + '.rs', base + '/mod.rs')
            for f in files:
                m = next((re.match(r'\s*(pub(\([^)]*\))?\s+)?mod\s', line) for line in lines_of(f) or []
                          if re.match(rf'\s*(pub(\([^)]*\))?\s+)?mod\s+{re.escape(seg)}\b', line)), None)
                if m:
                    found = m
                    break
            if found:
                break
        if not found or not found.group(1) or found.group(2):
            return False
    return True


def _free(r):
    """Whether a promoted or forwarder row's item is named by its path: a forwarder (a free fn or const), a free fn, const,
    static or type, or a method of a test-local type (its impl goes with the type). A method of a type declared elsewhere
    is reached through its type, whatever module its impl sits in."""
    desc = r[0].split('#', 1)[-1]
    if r[5] == 'forwarder' or 'impl#' not in desc:
        return True
    module = desc[:desc.index('impl#')].rstrip('/').rsplit('/', 1)[-1]
    return bool(re.fullmatch(r'tests|[a-z0-9_]+_tests', module))


def _first_private(crate, place, public):
    mods = place.split(',', 1)[0].strip().split('::')[:-1]
    return next((i for i in range(1, len(mods) + 1) if not public(crate, tuple(mods[:i]))), None), mods


def private_places(rows, public):
    """The findings for promoted and forwarder rows (unit, crate, now, after, why, kind, place) of a free item whose
    testing module sits under a private module (`public(crate, segs)`): out of other crates' reach by its path."""
    return [f'support: a free item under a private module: {r[0]} in {r[6]}' for r in rows
            if r[5] in ('promoted', 'forwarder') and r[6] and _free(r) and _first_private(r[1], r[6], public)[0] is not None]


def lift_places(rows, public):
    """The rows with each free item's testing place under a private module moved to the nearest ancestor's `testing` whose
    whole path is pub (the crate root's at the last), never opening a private parent; its why says so. A method of a type
    declared elsewhere keeps its place: it is reached through its type."""
    out = []
    for r in rows:
        i, mods = _first_private(r[1], r[6], public) if r[5] in ('promoted', 'forwarder') and r[6] and _free(r) else (None, [])
        if i is None:
            out.append(r)
            continue
        rest = r[6].partition(',')[2]
        new = '::'.join(mods[:i - 1] + ['testing'])
        why = r[4] + f"; placed in {new}: {'::'.join(mods[:i])} is private, out of other crates' reach"
        out.append(r[:4] + (why, r[5], new + (',' + rest if rest else '')))
    return out


def clashing_files(units, places, today):
    """The findings for two files the move lands at one path, which the mover refuses (`units`: target-units' rows; `places`:
    a whole file's path below its new crate's src; `today`: a renamed crate's name today)."""
    at = {}
    for unit, old, new, *_ in units:
        file, new = unit.split('#', 1)[0], new.rstrip('^')
        head, sep, rel = file.partition('/src/')
        if new == '-' or not sep or not head.startswith('crates/') or file.rsplit('/', 1)[-1] in ('mod.rs', 'lib.rs'):
            continue  # a module file is joined with the others at its path and declared anew
        if new == old.rstrip('^'):
            path = file  # what stays keeps its path
        elif '#' not in unit and file in places:
            path = crate_folder(new, today) + 'src/' + places[file]
        else:
            path = crate_folder(new, today) + 'src/' + rel
        at.setdefault(path, set()).add(file)
    return [f"two files at one path: {p} ({', '.join(sorted(fs))})" for p, fs in sorted(at.items()) if len(fs) > 1]
