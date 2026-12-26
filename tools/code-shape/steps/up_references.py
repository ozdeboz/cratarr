"""The up-reference check (the owner, 2026-12-19, by question): every reference, after the move, from an item to one placed
in a crate the item's own cannot see (above it, or a peer: OWN-1). Each is a compile error or a cycle to come; a dry run
waits for none from a staying item (tests and test support included). Pure: the index and a stage's places in, the lines
out (shape.py writes them for the plan and for B0). Test support follows its users (`support_follows`)."""
import re


def _desc(k):
    return k.split(' ', 4)[4] if k.count(' ') >= 4 else k


def references_after(refs, placed, homes, renames=None):
    """Every reference, after the move: (file, line, item, named, item's crate after, before, named's after, before).
    `refs`: the index's symbols; `placed`: unit -> crate after the move (a unit with no row goes where its type, else its
    file, else it is); `homes`: a test's unit -> the crate its row puts it in; `renames`: today's name -> the stage's. The
    item at a line is the innermost one around it, else its file; a module is a path, never an item; a line inside the
    named item's own span is not a reference, nor is a line naming a fn's own item (`_fn_local`: two fns' locals may share
    one symbol)."""
    renames = renames or {}

    def ren(c):
        return renames.get(c, c)

    def unit(k):
        return refs[k]['file'] + '#' + _desc(k)

    def own(u):  # a member, or an enum's variant (`Kind#Genre#`), goes with its type
        m = re.match(r'(.*[/#])([A-Za-z0-9_]+)#[^/#]+#?$', u)
        m = m if m and m.group(2) != 'impl' else re.match(r'(.*/)impl#\[(\w+)\]', u)  # a method, with its impl's type
        return (placed.get(u) or (placed.get(m.group(1) + m.group(2) + '#') if m else None) or '').rstrip('^')

    def crate_after(k):
        return own(unit(k)) or (placed.get(refs[k]['file']) or '').rstrip('^') or ren(refs[k].get('crate', ''))

    spans, crate_of, found = {}, {}, {}
    for k, r in refs.items():
        crate_of.setdefault(r['file'], r.get('crate', ''))
        if r.get('span') and _desc(k) and not _desc(k).endswith('/'):
            spans.setdefault(r['file'], []).append((r['span'][-1] - r['span'][0], r['span'][0], r['span'][-1], k))
    for s in spans.values():
        s.sort()

    def item_at(f, line):
        if (f, line) not in found:
            k = next((k for _, a, b, k in spans.get(f, ()) if a <= line <= b), None)
            if k is None:
                now = ren(crate_of.get(f, ''))
                found[f, line] = (f, (placed.get(f) or '').rstrip('^') or now, now)
            else:
                found[f, line] = (unit(k), homes.get(unit(k)) or crate_after(k), ren(refs[k].get('crate', '')))
        return found[f, line]

    for k, r in refs.items():
        if not _desc(k) or _desc(k).endswith('/') or _fn_local(refs, k):
            continue
        at, at_now = crate_after(k), ren(r.get('crate', ''))
        lo, hi = (r['span'][0], r['span'][-1]) if r.get('span') else (r['line'], r['line'])
        for f, lines in r.get('refs', {}).items():
            for line in sorted(set(lines)):
                if f == r['file'] and lo <= line <= hi:
                    continue
                yield (f, line, *item_at(f, line)[:1], unit(k), *item_at(f, line)[1:], at, at_now)


def up_references(refs, placed, tier, homes, deps=None, renames=None, forwarded=frozenset()):
    """(file, line, item, named, its crate, stays|moves) per reference out of reach, sorted (`references_after`; `deps`:
    crate -> the crates it reaches today). In reach: the same crate, one reached today, or one a tier below. A reference
    whose ends both keep their crates compiles today and is not listed; nor is a file's own line (a `use`) naming an
    item no reader in that file stays with, a use the mover drops (tables 128). `forwarded`: (file, line, unit) of the calls
    trait-uses names `in_store`, which reach the body the mover keeps in the hub's crate: a staying item's is in reach."""
    renames = renames or {}
    reach = {renames.get(c, c): {renames.get(o, o) for o in os_} for c, os_ in (deps or {}).items()}

    def sees(c, o):
        return c == o or o in reach.get(c, ()) or (c in tier and o in tier and tier[c] > tier[o])
    every = list(references_after(refs, placed, homes, renames))
    read = {(f, named) for f, _line, item, named, after, now, *_ in every if item != f and after == now}
    out = []
    for f, line, item, named, after, now, at, at_now in every:
        if item == f and (f, named) not in read:
            continue
        if at in ('', '-') or after in ('', '-') or sees(after, at) or (after == now and at == at_now):
            continue
        if after == now and (f, line, named) in forwarded:
            continue
        out.append((f, line, item, named, at, 'stays' if after == now else 'moves'))
    return sorted(out)


_FN_SPANS = {}


def _fn_local(refs, k):
    """Whether `k`, no fn, is defined inside a fn's span in its file: rust-analyzer names a const or static inside a fn
    without the fn (`tests/G.`), several fns' sharing one symbol; it is the fn's own, no item of the module."""
    if k.endswith(').'):
        return False
    if _FN_SPANS.get('of') is not refs:
        _FN_SPANS.clear()
        _FN_SPANS['of'] = refs
        for f, r in refs.items():
            if f.endswith(').') and r.get('span'):
                _FN_SPANS.setdefault(r['file'], []).append((r['span'][0], r['span'][-1]))
    line = refs[k].get('line')
    return any(lo < line <= hi for lo, hi in _FN_SPANS.get(refs[k]['file'], ()))


def _support(refs, k, tests=None, test_files=frozenset()):
    """Test support: an item of a `testing` or tests module, or of a test-only file (`test_files`: its module named as it may
    be, u1_tests_incoming, every_copy, fake), not a test, a module, a member or variant, a trait impl's method or a fn's own
    (`_fn_local`). A test: a unit of `tests` (test-moves' rows) where given, the index marking a test file's every fn one."""
    d, r = _desc(k), refs[k]
    test = (r['file'] + '#' + d in tests) if tests is not None else r.get('test')
    if test or not d or d.endswith('/') or re.search(r'impl#\[[^\]]*\]\[', d) or _fn_local(refs, k):
        return False
    m = re.search(r'(^|/)([A-Za-z0-9_]+)#[^/#]+#?$', d)  # a member, or an enum's variant (`Kind#Genre#`)
    if m and m.group(2) != 'impl':
        return False
    if r['file'] in test_files:
        return True
    return any(re.fullmatch(r'testing|tests|[a-z0-9_]+_tests', s) for s in d.split('/')[:-1])


def own_impl(u):
    """How the units of type `u`'s own impls start (`m/impl#[Lib]` of `m/Lib#`); a fn's, nothing's."""
    m = re.match(r'(.*[/#])(\w+)#$', u)
    return f'{m.group(1)}impl#[{m.group(2)}]' if m else u + ' '


def helper_edges(refs, tests=None, test_files=frozenset()):
    """item -> the test support it names (`_support`): the helpers a test or a helper reaches, for homes through them."""
    items = {refs[k]['file'] + '#' + _desc(k) for k in refs if _support(refs, k, tests, test_files)}
    edges = {}
    for _f, _n, item, named, *_ in references_after(refs, {}, {}):
        if named in items and named != item:
            edges.setdefault(item, set()).add(named)
    return edges


def support_follows(refs, placed, homes, renames=None, tests=None, test_files=frozenset(), followed=frozenset(), tier=None):
    """Test support following its users (the owner's fix 2, test support is library code; 2026-12-19): an item of a
    `testing` or tests module, not a test, whose users have all moved goes to the one other crate they are in, to a
    fixed point (one used from another crate today by users that stay has lost none; one in a file moving whole is
    already where its file goes); (unit, crate today, crate it goes to, as it is | a free fn taking its receiver),
    sorted. A member goes with its type, and a trait's impl method with its impl: neither follows alone. One with users
    in two crates stays. One of `followed` (it followed before) whose users are all back in its crate goes back there.
    One that followed and whose users end up split goes to the lowest of their crates that all the others see, if that
    crate sees what it names (`tier`), else it stays (the owner, 2026-12-22): as it is, its users split."""
    renames = renames or {}
    items = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _support(refs, k, tests, test_files)}
    placed, out = dict(placed), {}
    for _ in range(len(items) + 1):
        users, lands, names = {}, {}, {}
        for f, _n, item, named, after, now, at, _at_now in references_after(refs, placed, homes, renames):
            # A type's own impl and a file's own line (a `use`, an impl's header) are no users: they go where it goes.
            if named in items and item != f and not item.startswith(own_impl(named)):
                users.setdefault(named, set()).add(after if after != now else None)
                lands.setdefault(named, set()).add(after)
            if item in items and at:
                names.setdefault(item, set()).add(at)
        moved = False
        for u, crates in sorted(users.items()):
            k = items[u]
            if 'impl#[' in _desc(k):  # Rust keeps it in its type's crate, its users reaching it there
                continue
            here = ((placed.get(u) or placed.get(refs[k]['file']) or '').rstrip('^')
                    or renames.get(refs[k].get('crate', ''), refs[k].get('crate', '')))
            to = next(iter(crates))
            if to is None and u in followed:
                to = renames.get(refs[k].get('crate', ''), refs[k].get('crate', ''))
            if len(crates) == 1 and to not in (None, '', '-') and to != here:
                placed[u], moved = to, True
                out[u] = (u, renames.get(refs[k].get('crate', ''), refs[k].get('crate', '')), to, 'as it is')
            elif tier and len(crates) > 1 and (u in followed or u in out):
                def sees(c, o):
                    return c == o or tier.get(c, -1) > tier.get(o, 99)
                low = [c for c in lands[u] if all(sees(o, c) for o in lands[u])]
                if low and low[0] != here and all(sees(low[0], o) for o in names.get(u, ()) if o in tier):
                    placed[u], moved = low[0], True
                    today = renames.get(refs[k].get('crate', ''), refs[k].get('crate', ''))
                    out[u] = (u, today, low[0], 'as it is, its users split')
        if not moved:
            break
    return sorted(out.values())


def _off_hub_fixture(refs, k, gated=frozenset()):
    """A fn built for tests off the store hubs (rule 1 keeps Catalogue's and UserData's in store): a `for_tests` or
    `*_for_tests` one, or one of `gated` (`gated_support`: under the test-utils feature wherever it stands)."""
    d = _desc(k)
    hub = refs[k].get('crate') == 'store' and re.search(r'impl#\[(Catalogue|UserData)\]', d)
    named = re.search(r'[\]/_]for_tests\(\)\.$', d) or (d.endswith(').') and refs[k]['file'] + '#' + d in gated)
    return bool(named) and not hub


def support_up(refs, found, tier, tests=None, renames=None, test_files=frozenset(), gated=frozenset()):
    """Low tests follow the helper up (the owner, 2026-12-19, by question): test support (`_support`) whose own staying
    lines (`found`) name what the move places out of its reach goes to the lowest crate that sees it all, by meaning: their
    single highest, else app where they are siblings below it (a wiring helper, `b0.WIRING`); one reaching siblings above
    app stays, its lines listed. (unit, crate today, crate it goes to, as it is | a free fn taking its receiver), sorted;
    its low users' tests then follow it by the test rule. `renames`: today's crate name -> the stage's. A `*_for_tests`
    fn off the store hubs (Catalogue's, UserData's, which rule 1 keeps) is test support too, and one of `gated`."""
    from b0 import WIRING
    renames = renames or {}
    key_of = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _desc(k)}
    reach = {}
    for _f, _n, item, _named, at, how in found:
        k = key_of.get(item)
        if how == 'stays' and k and (_support(refs, k, tests, test_files) or _off_hub_fixture(refs, k, gated)):
            reach.setdefault(item, set()).add(at)
    out = []
    for u, crates in sorted(reach.items()):
        home = max(crates, key=lambda c: tier.get(c, -1))
        if not all(c == home or tier.get(home, -1) > tier.get(c, 99) for c in crates):
            home = WIRING if all(tier.get(c, 99) < tier.get(WIRING, -1) for c in crates) else None
        if home:
            shape = 'a free fn taking its receiver' if 'impl#[' in _desc(key_of[u]) else 'as it is'
            now = refs[key_of[u]].get('crate', '')
            out.append((u, renames.get(now, now), home, shape))
    return out


def support_pinned(refs, placed, homes, renames=None, tests=None, public=frozenset(), tier=None):
    """Public test support that stays (the owner's rule, 2026-12-18: test support is held back by nothing; B1a dry run on
    tables 143 and 144): an item of a public test-utils module (`public`: its module keys, `public_modules`) with no row of
    its own whose users part ways, one of them moved (as `shared_support` reads a private one's). The cut would send it
    after its users, so it gets a row keeping it in its crate, its users reaching it through their dev-dependency. Users
    the move leaves where they are hold nothing back. With `tier`, one with a user below its crate (its file going lower,
    its tests with it: dry run at e5bb4fb8b, file_runs.rs) goes to its lowest user's crate, where that is one every other
    user's is above. (unit, crate, its lines), sorted."""
    renames = renames or {}
    items = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _support(refs, k, tests)
             and k.rsplit(' ', 1)[0] + ' ' + _desc(k)[:_desc(k).rfind('/') + 1] in public}
    users = {}
    for _f, _n, item, named, after, now, _at, *_ in references_after(refs, placed, homes, renames):
        if named in items and named != item:
            users.setdefault(named, set()).add(after if after != now else None)
    out = []
    for u, crates in sorted(users.items()):
        k = items[u]
        if u in placed or 'impl#[' in _desc(k):  # a method goes in its impl, no unit of its own (dry run at 474f21121)
            continue
        here = renames.get(refs[k].get('crate', ''), refs[k].get('crate', ''))
        if len(crates) < 2 or not crates - {None}:
            continue
        ends = {c or here for c in crates}
        low = min(ends, key=lambda c: tier.get(c, 99)) if tier else here
        if tier and tier.get(low, 99) < tier.get(here, -1) and all(c == low or tier.get(c, -1) > tier[low] for c in ends):
            here = low
        out.append((u, here, str(refs[k]['span'][-1] - refs[k]['span'][0] + 1)))
    return out


def shared_support(refs, placed, homes, renames=None, tests=None, public=None):
    """Test support that cannot follow (the owner's promotion ruling, 2026-12-18; dry run 8b): an item of a private tests
    module (`tests` or `*_tests`) whose users end in two crates, one moved, is out of the moved one's sight: promoted into
    its parent's pub testing module, with the tests helpers it calls, to a fixed point. (unit, crate, testing module as a
    path with `/`), sorted. A public test-utils module's items (`public`: its keys) are pub already; a private `testing`
    module's (`pub(crate)`, under `cfg(test)`; B1a dry run on tables 144: track_intake's Through) are promoted where they
    are, made public. A public tests' module (`pub mod *_tests`, test-utils) whose items other files name holds them for
    those files too: they are promoted into its parent's testing module, its tests left private (dry run at 474f21121:
    discover.rs' missing_tests, named by playing's tests). One whose users all go one way follows instead."""
    renames = renames or {}
    tests_mod = re.compile(r'tests|[a-z0-9_]+_tests' if public is None else r'tests|testing|[a-z0-9_]+_tests')
    items = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _support(refs, k, tests)
             and any(tests_mod.fullmatch(s) for s in _desc(k).split('/')[:-1])
             and k.rsplit(' ', 1)[0] + ' ' + _desc(k)[:_desc(k).rfind('/') + 1] not in (public or ())}
    named_out = {} if public is None else {
        refs[k]['file'] + '#' + _desc(k): k for k in refs if _support(refs, k, tests)
        and k.rsplit(' ', 1)[0] + ' ' + _desc(k)[:_desc(k).rfind('/') + 1] in public
        and re.fullmatch(r'tests|[a-z0-9_]+_tests', (_desc(k).split('/')[:-1] or [''])[-1])
        and any(f != refs[k]['file'] for f in refs[k].get('refs', {}))}
    items.update(named_out)
    users, calls = {}, {}
    for _f, _n, item, named, after, now, *_ in references_after(refs, placed, homes, renames):
        if named in items and named != item:
            users.setdefault(named, set()).add(after if after != now else None)
            calls.setdefault(item, set()).add(named)
    out = {u for u, crates in users.items() if len(crates) > 1 and crates - {None}} | set(named_out)
    work = list(out)
    while work:
        for c in calls.get(work.pop(), ()):
            if c not in out:
                out.add(c)
                work.append(c)

    def home(u):
        d = _desc(items[u])
        segs = d.split('/')[:-1]
        i = max(n for n, s in enumerate(segs) if tests_mod.fullmatch(s))
        return '/'.join(segs[:i] + ['testing']) + '/'  # a testing module's: where it is
    return sorted((u, renames.get(refs[items[u]].get('crate', ''), refs[items[u]].get('crate', '')), home(u)) for u in out)


def fixture_users(refs, placed, homes, renames, stays):
    """Each `*_for_tests` fn or test support (`_support`) among `stays`' items (the check's staying lines): its users
    counted per crate they end in, each user item once (a file's own line, a `use`, is none); (unit, crate, users),
    sorted. The numbers for a question on a fixture no crate both sees and is seen from (stores_for_tests; 2026-12-19)."""
    key_of = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _desc(k)}
    items = {r[2] for r in stays if r[2] in key_of and (r[2].endswith('_for_tests().') or _support(refs, key_of[r[2]]))}
    users = {}
    for f, _n, item, named, after, *_ in references_after(refs, placed, homes, renames):
        if named in items and item not in (named, f):
            users.setdefault((named, after), set()).add(item)
    return sorted((u, c, len(v)) for (u, c), v in users.items())


def lines(found):
    """The lines as asked: `<file>:<line>  <item>  names <item>  placed in <crate>`."""
    return [f'{f}:{n}  {item.rstrip(".#")}  names {named.rstrip(".#")}  placed in {at}' for f, n, item, named, at, _ in found]


def today_reach(crates, cargo_of):
    """crate -> the crates it reaches today, dev-dependencies included (`cargo_of(crate)`: its manifest's text, its
    `cratarr-<name>` lines), to a fixed point."""
    deps = {c: set(re.findall(r'(?m)^cratarr-([a-z0-9-]+)\s*[.=]', cargo_of(c) or '')) for c in crates}
    for _ in crates:
        grown = {c: os_ | {x for o in os_ for x in deps.get(o, ())} for c, os_ in deps.items()}
        if grown == deps:
            break
        deps = grown
    return deps
