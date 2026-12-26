"""B0, one owner first (0.20; the owner, 2026-12-18, by question): the mover's first run moves only the chosen owners'
crates' rows and renames only the chosen crates in place (rules/b0.tsv); every other unit and test stays where it is
today. Pure: the full plan's tables in, B0's out (shape.py writes them to b0/)."""
import re


def b0_rules(path, renames):
    """rules/b0.tsv as (the crates moved into, today's name -> new name for the crates renamed in place, the why):
    rows `crate  moves|renamed  why`; `renames`: renames.tsv's new name -> today's."""
    crates, renamed, why = set(), {}, ''
    with open(path, encoding='utf-8') as f:
        for line in f:
            if not line.strip() or line.startswith('#'):
                continue
            crate, kind, why = line.rstrip('\n').split('\t')[:3]
            if kind == 'moves':
                crates.add(crate)
            elif kind == 'renamed':
                renamed[renames[crate]] = crate
    return crates, renamed, why


def b0_place(placed, today, crates, renamed, file_of=None):
    """Each unit's and file's crate in B0: its plan place where that is a chosen crate, else where it is today, under
    the new name where its crate is renamed in place (`today`: unit -> crate now; `renamed`: today's -> new). A file
    holding a unit bound for no chosen crate stays where it is (`file_of`: unit -> file): the unit would be left behind
    (the plan sends the file's rest one way, its units another); its units bound for a chosen crate go by span."""
    out = {}
    for u, c in placed.items():
        c = c.rstrip('^')
        if c in crates:
            out[u] = c
        else:
            t = today.get(u, c)
            out[u] = renamed.get(t, t)
    for u, f in (file_of or {}).items():
        to = placed.get(u, '').rstrip('^')
        if f in out and out[f] in crates and to not in crates and to not in ('', '-') and to != renamed.get(today.get(u), today.get(u)):
            out[f] = renamed.get(today.get(f, out[f]), today.get(f, out[f]))
    return out


def left_behind(file_of, place, today, renamed):
    """The findings for units left behind in a file that moves (`file_of`: unit -> file; `place`: b0_place's): the mover
    takes a file whole, so a unit of it kept elsewhere has nowhere to stay."""
    out = []
    for u, f in sorted(file_of.items()):
        now = renamed.get(today.get(f, ''), today.get(f, ''))
        if f in place and place[f] != now and u in place and place[u] != place[f]:
            out.append(f'b0: a unit left behind in a file moving to {place[f]}: {u} ({place[u]})')
    return out


def b0_tests(moves, crates, crate_of, why, traited=None):
    """test-moves' rows for B0 and the test map trait-uses reads: a test moving to a chosen crate moves; a staying one
    stays (in its file's crate, `crate_of(file)`); any other is kept where it is, and trait-uses reads it where it sits
    (as B1b's: a use where its crate sees the trait, else a forwarder in the hub's crate). The methods named are
    B0's trait methods alone (`traited`: their units, b0/traits.tsv): one with no B0 traits row stays an inherent
    method where it is, and a moved test calls it as it is."""
    rows, uses = [], {}
    for t, file, how, crate, methods, w in moves:
        methods = ','.join(m for m in methods.split(',') if m and (traited is None or m in traited))
        if how == 'move' and crate in crates:
            rows.append((t, file, how, crate, methods, w))
            uses[t] = (how, crate)
        elif how == 'stay':
            rows.append((t, file, how, crate_of(file) or crate, methods, w))
            uses[t] = (how, crate_of(file) or crate)
        else:
            was = f'move to {crate}' if how == 'move' else how
            rows.append((t, file, 'stay', crate_of(file), methods, f'{why}: kept where it is (117: {was})'))
            uses[t] = ('b1b', '')
    return rows, uses

# A test whose references spread over sibling crates is a wiring test: app (the owner, 2026-12-19, by question).
WIRING = 'app'


def _homes(rows, found, tier, helpers):
    """Each test row's crates out of its reach (`found`'s lines, through its helpers transitively) and the home that sees
    them all: the highest of them, with a moving test's own crate, where that one sees the rest; spread over sibling crates
    with no single highest, app (`WIRING`; the owner, 2026-12-19, by question); None where none does. A moving item's
    lines count for a moving test's own alone: a helper's, from its new place, are that helper's break."""
    moving = {r[0] for r in rows if r[2] == 'move'}
    away = {}
    for _f, _n, item, _named, at, how in found:
        if how == 'stays' or item in moving:
            away.setdefault(item, set()).add(at)
    helpers = helpers or {}

    def reached(t):
        seen, work, got = {t}, [t], set()
        while work:
            x = work.pop()
            got |= away.get(x, set())
            for h in helpers.get(x, ()):
                if h not in seen:
                    seen.add(h)
                    work.append(h)
        return got
    out = {}
    for t, _file, how, crate, *_ in rows:
        targets = reached(t)
        if not targets or how not in ('stay', 'b1b', 'move'):
            continue
        cand = targets | ({crate} if how == 'move' and crate else set())
        home = max(cand, key=lambda c: tier.get(c, -1))
        if not all(c == home or tier.get(home, -1) > tier.get(c, 99) for c in cand):
            home = WIRING if all(tier.get(c, 99) < tier.get(WIRING, -1) for c in cand) else None
        out[t] = (cand, home)
    return out


def held_low(uses, rows, refs, owner, place):
    """Lines as the up-reference check's, for each waiting test (`rows`: test-moves', how `b1b`) whose call keeps a trait's
    method in its hub's crate (`uses`: trait-uses' `in_store` rows): the trait's crate (`owner`: method -> crate) and the
    test's own, so the follow sends it where both are seen, or to app (the owner, 2026-12-21, by question: such tests move up
    in B1a, since the bodies kept for them close crate cycles). `place`: unit or file -> crate after the move."""
    waiting = {r[0] for r in rows if r[2] == 'b1b' and ', private in ' not in r[5]}
    spans = {}
    for k, r in refs.items():
        u = r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k)
        if u in waiting and r.get('span'):
            spans.setdefault(r['file'], []).append((r['span'][0], r['span'][-1], u, r.get('crate', '')))
    out = set()
    for file, line, _col, _end, _ecol, unit, how, _why in uses:
        for lo, hi, t, crate in spans.get(file, ()) if how == 'in_store' and unit in owner else ():
            if lo <= line <= hi:
                here = (place.get(file) or crate).rstrip('^')
                out |= {(file, line, t, unit, owner[unit].rstrip('^'), 'stays'), (file, line, t, file, here, 'stays')}
    return sorted(out)


def b0_follow(rows, uses, found, tier, helpers=None, stage='B0'):
    """A stage's test rows and test map with each test moved with the items it uses that the stage places out of its
    crate's reach (`found`: the up-reference check's lines on the stage's places), through its test helpers, transitively
    (`helpers`: item -> the support it names; fix 3, 2026-12-19): to the highest of their crates where that one sees the
    rest. A staying, kept or b1b test, or a moving one going higher (B1a compiles on its own: the owner's rule (2),
    2026-12-18, adopted in B1a); else it stays as it is, its lines listed (`stuck_tests`; B0 on tables 124)."""
    homes = _homes(rows, found, tier, helpers)
    said = 'B0 moves' if stage == 'B0' else 'the move places'
    out, uses = [], dict(uses)
    for t, file, how, crate, methods, w in rows:
        home = homes.get(t, (None, None))[1]
        if home and (how != 'move' or home != crate):
            why = f"{stage}: goes with the items it uses that {said} out of its crate's reach: {home}"
            out.append((t, file, 'move', home, methods, why))
            uses[t] = ('move', home)
            continue
        out.append((t, file, how, crate, methods, w))
    return out, uses


def stuck_tests(rows, found, tier, helpers=None):
    """(test, its crates out of reach) for each test no crate sees everything from: a real cycle, the only case for the
    owner (the owner's test rule; 2026-12-19)."""
    return sorted((t, sorted(cand)) for t, (cand, home) in _homes(rows, found, tier, helpers).items() if home is None)


def cut_lands(rows, refs, renames=None):
    """Where the cut puts each test of `rows` (test-moves' rows): its row's crate, a B1b one in its file's crate today, as
    the cut reads `b1b` as `stay` (dry run at 474f21121: labels.rs' numbered, shared by a B1b test and one moving to
    discography, its file going there). test -> crate."""
    renames = renames or {}
    today = {r['file']: renames.get(r.get('crate', ''), r.get('crate', '')) for r in refs.values()}
    return {r[0]: r[3] or today.get(r[1], '') for r in rows if r[3] or r[2] == 'b1b'}


def with_file(rows, uses, refs, renames=None):
    """A staying test of a file the plan moves (its row's crate is not the file's today) goes with its file (B1a dry run on
    tables 144: home.rs' back, its file going to app): where another test of that file moves, the cut parts the file, and
    the cut reads `stay` as its crate today, so the row says `move` to the file's crate. A file no test of which moves
    goes whole, its staying tests in it. (rows, test map)."""
    renames = renames or {}
    today = {r['file']: renames.get(r.get('crate', ''), r.get('crate', '')) for r in refs.values()}
    cut = {file for _t, file, how, *_ in rows if how == 'move'}
    out, uses = [], dict(uses)
    for t, file, how, crate, methods, why in rows:
        if how == 'stay' and file in cut and crate and crate != today.get(file, crate):
            out.append((t, file, 'move', crate, methods, f'{why}; with its file, which the plan moves to {crate}'))
            uses[t] = ('move', crate)
            continue
        out.append((t, file, how, crate, methods, why))
    return out, uses


def ruled_tests(rows, ruled):
    """test-moves' rows with each test a moves row names (`ruled`: test -> (crate, why)) sent there: what a test needs at
    run time the plan cannot read from names (the Studio's experiment, 2026-12-22: an open step attached)."""
    return [(t, f, 'move', ruled[t][0], m, ruled[t][1]) if t in ruled else (t, f, how, c, m, why) for t, f, how, c, m, why in rows]


def whole_test_files(rows, test_files):
    """(file, crate) for each test-only file (`test_files`) whose test rows all move to one crate: it moves whole there,
    with its helpers and its uses (B0 on tables 125, 2026-12-19)."""
    to = {}
    for _t, file, how, crate, *_ in rows:
        to.setdefault(file, set()).add(crate if how == 'move' else None)
    return sorted((f, next(iter(cs))) for f, cs in to.items() if f in test_files and len(cs) == 1 and None not in cs)


def follow_rows(follows, refs, why):
    """Test support following its users (`follows`: support_follows' rows) as rows of the mover's own tables (reuse over a
    third table, 2026-12-19): (target-units rows, lifts rows, lifts-calls rows). One going as it is: unit, from, to, its
    lines, why; a method made a free fn of the destination's testing module: that row, a lifts
    row, and a lifts-calls row per call (its name's span, as the index gives it)."""
    key_of = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs}
    units, lifts, calls = [], [], []
    for u, now, to, shape in follows:
        r = refs[key_of[u]]
        said = f'{why}: test support whose users have all moved to {to} follows them'
        if shape == 'as it is, its users split':
            said = f'{why}: test support whose users split goes to the lowest of their crates that the others see, {to}' \
                   ' (the owner, 2026-12-22)'
        units.append((u, now, to, str(r['span'][-1] - r['span'][0] + 1), said))
        if shape.startswith('as it is'):
            continue
        lifts.append((u, to, said + ', a free fn of its testing module'))
        for file, spots in r.get('sites', {}).items():
            calls.extend((file, line, col, line, end, u, f"a call of a test helper made a free fn of {to}'s testing module")
                         for line, col, end in spots)
    return sorted(units), sorted(lifts), sorted(calls)


def less_followed(rows, units, lifts):
    """`rows` (a table's, their unit first) without those of test support a stage places itself (`units`, `lifts`:
    `follow_rows`' rows): an item has one place."""
    own = {r[0] for r in units} | {r[0] for r in lifts}
    return [r for r in rows if r[0] not in own]


def methods_away(units, placed, traits, lifts):
    """The findings for an inherent method placed in another crate than its type (`units`: target-units' rows, unit, from,
    to, ...; `placed`: a unit's or file's crate after) with no traits.tsv or lifts.tsv row (`traits`, `lifts`: units): Rust
    keeps an inherent impl in its type's crate, and the mover refuses one written elsewhere."""
    out = []
    for u, _now, to, *_rest in units:
        m = re.match(r'((crates/[^/]+/)[^#]*#.*/)impl#\[`?([A-Za-z0-9_]+)[^\]]*\](?!\[)', u)
        if not m or u in traits or u in lifts or to in ('', '-'):
            continue
        # its type: in its own file, else the one of that name its crate holds today (an inherent impl stands beside it)
        named = {c for k, c in placed.items() if k.startswith(m.group(2)) and k.endswith('/' + m.group(3) + '#')}
        at = (placed.get(m.group(1) + m.group(3) + '#') or (named.pop() if len(named) == 1 else None)
              or placed.get(u.split('#')[0]) or _now).rstrip('^')
        if to.rstrip('^') != at:
            out.append(f'a method placed in another crate than its type, with no traits.tsv or lifts.tsv row: {u} ({to}, its type in {at})')
    return out


def whole_file_row(file, to, why, lines):
    """The target-units row of a test file moving whole (`lines`: its lines as the tree has them): a test-only file is in no
    production table, so its crate is read from its path and its lines from the file."""
    m = re.match(r'crates/([^/]+)/', file)
    said = f'{why}: a test file whose tests all move to {to}, whole'
    return (file, m.group(1) if m else 'server', to, str(len(lines)), said)


def test_only_files(files, test_mods):
    """The test-only files: a `_tests.rs` or `tests.rs` file of `files` (the index's), or a module file under a test cfg
    (`test_mods`: test-mods.txt); the production tables hold neither."""
    return {f for f in files if f.endswith(('_tests.rs', '/tests.rs'))} | set(test_mods)


def follow_stage(refs, rows, uses, place, tier, reach, renames, test_files, lines_of, why, stage, public=None, held=(),
                 gated=frozenset(), ruled=None, kept=None):
    """One stage's follow (B0's, and the plan's for B1a): its test rows (test fns only) and test map with each test moved
    with what it reaches (`b0_follow`), a test-only file whose tests all go to one crate moved whole, and test support
    following its users, or promoted where its users end in two crates; (rows, test map, places after, target-units rows,
    lifts rows, lifts-calls rows, stuck tests, (unit, crate, testing module) to promote). Public test support (`public`:
    the test-utils modules' keys) that its users do not all take along stays, by a row of its own (`support_pinned`).
    `held`: lines beside the check's own (`held_low`). `gated`: the units built for tests
    wherever they stand (`gated_support`): each goes up where it cannot see what it names, else keeps its place.
    `ruled`: the test-only files a rule places (file -> crate): each goes there whole."""
    from up_references import (_off_hub_fixture, _support, helper_edges, shared_support, support_follows, support_pinned,
                               support_up, up_references)
    # A row places test support, never a method alone: that goes by its trait or lift row (its type's crate else).
    kept = {u: v for u, v in (kept or {}).items() if 'impl#[' not in u}
    place, units, in_file, ruled = dict(place), [], {}, ruled or {}
    place.update({u: c for u, (c, _why) in kept.items()})  # test support a row places: no follow moves it
    for k, r in refs.items():
        in_file.setdefault(r['file'], set()).add(r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k))
    for f, c in ruled.items():
        place.update({u: c for u in in_file.get(f, ())} | {f: c})
    rows = [(*r[:2], 'move', ruled[r[1]], *r[4:]) if r[1] in ruled else r for r in rows]
    uses = dict(uses) | {r[0]: ('move', r[3]) for r in rows if r[1] in ruled}
    found = up_references(refs, place, tier, {r[0]: r[3] for r in rows if r[3]}, reach, renames) + list(held)
    helpers = helper_edges(refs, {r[0] for r in rows}, test_files)
    rows, uses = b0_follow(rows, uses, found, tier, helpers, stage)
    for f, c in sorted((ruled | dict(whole_test_files(rows, test_files))).items()):
        units.append(whole_file_row(f, c, why, lines_of(f) or []))
        place.update({u: c for u in in_file.get(f, ())} | {f: c})
    follows = support_follows(refs, place, {r[0]: r[3] for r in rows if r[3]}, renames, {r[0] for r in rows}, test_files,
                              tier=tier)
    follows = [x for x in follows if x[0] not in kept]
    place.update({u: c for u, _now, c, _shape in follows})
    # Low tests follow the helper up (the owner, 2026-12-19): a helper whose lines break goes up, its low users' tests after
    # it, and what that frees, to a fixed point: however long the chain (tables on 354925d77 needed five rounds), and support
    # whose users all moved on the way follows them.
    follows, risen = list(follows), {}

    unit_of = {k: refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k) for k in refs}
    names = {r[0] for r in rows}
    mends = names | {u for k, u in unit_of.items() if _support(refs, k, names, test_files) or _off_hub_fixture(refs, k, gated)}

    def broken():
        """The up-references of the places so far, a pinned helper read where its row keeps it. The lines of a test and of
        test support are their own to mend wherever they stand: kept by a row, gone with a file or a type, or after
        users. What a pinned one reaches is judged by the plan's order alone, as its crate's Cargo.toml may name today a
        crate standing above it after the move (store: catalogue, discography)."""
        homes, kept = {r[0]: r[3] for r in rows if r[3]}, {}
        if public is not None:
            lands = cut_lands(with_file(rows, uses, refs, renames)[0], refs, renames)
            kept = {u: c for u, c, _n in support_pinned(refs, place, lands, renames, names, public, tier)}
        found = up_references(refs, place | kept, tier, homes, reach, renames)
        if kept:
            own = up_references(refs, place | kept, tier, homes, None, renames)
            found = [x for x in found if x[2] not in kept] + [x for x in own if x[2] in kept]
        # An impl goes with its type (file_runs.rs' Bare, catalogue's Folders): what its methods name, that type names.
        of_type = {x[2]: m[1] + m[2] + '#' for x in found if (m := re.match(r'(.*/)impl#\[(\w+)\][^/]*$', x[2]))}
        found = [(*x[:2], of_type[x[2]], *x[3:]) if of_type.get(x[2]) in mends else x for x in found]
        # A crate with no place in the plan's order (test-utils, every crate's dev-dependency) moves nobody.
        return [(*x[:5], 'stays') if x[2] in mends and x[4] in tier else x for x in found]

    for _ in range(len(refs) + 1):
        before = rows
        ups = [x for x in support_up(refs, broken(), tier, {r[0] for r in rows}, renames, test_files, gated)
               if place.get(x[0]) != x[2] and x[0] not in kept]
        place.update({u: c for u, _now, c, _shape in ups})
        risen.update({u: c for u, _now, c, _shape in ups})
        rows, uses = b0_follow(rows, uses, broken(), tier, helpers, stage)
        # One gone up goes no lower than what it names; one that followed users since back in its crate comes back too.
        more = [x for x in support_follows(refs, place, {r[0]: r[3] for r in rows if r[3]}, renames, {r[0] for r in rows},
                                           test_files, {x[0] for x in follows} - set(risen), tier)
                if place.get(x[0]) != x[2] and tier.get(x[2], -1) >= tier.get(risen.get(x[0]), -1) and x[0] not in kept]
        place.update({u: c for u, _now, c, _shape in more})
        follows += ups + more
        if not ups and not more and rows == before:
            break
    follows = list({x[0]: x for x in follows}.values())
    follow_units, follow_lifts, follow_calls = follow_rows(follows, refs, why)
    # Stuck on the places after the follow: lines a helper's placing or a whole file settles hold no test (tables 130).
    after = up_references(refs, place, tier, {r[0]: r[3] for r in rows if r[3]}, reach, renames)
    stuck = [s for s in stuck_tests(rows, after, tier, helpers) if any(x[2] == s[0] and x[5] == 'stays' for x in after)]
    rows, uses = with_file(rows, uses, refs, renames)
    lands = cut_lands(rows, refs, renames)
    shared = shared_support(refs, place, lands, renames, {r[0] for r in rows}, public)
    now_of = {r['file']: renames.get(r.get('crate', ''), r.get('crate', '')) for r in refs.values()}
    pinned = [(u, now_of.get(u.split('#')[0], c), c, n, f'{why}: public test support whose users part ways stays in {c}, '
               'reached through their dev-dependency') for u, c, n in support_pinned(refs, place, lands, renames,
                                                              {r[0] for r in rows}, public, tier) if u not in kept] if public is not None else []
    key_of = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs}
    pinned += [(u, now_of.get(u.split('#')[0], c), c, str(refs[key_of[u]]['span'][-1] - refs[key_of[u]]['span'][0] + 1),
                f'{why}: {said}') for u, (c, said) in sorted(kept.items()) if u in key_of and c != now_of.get(u.split('#')[0], c)]
    place = place | {u: c for u, _now, c, *_ in pinned}  # the checks after read a pinned one where its row keeps it
    return rows, uses, place, units + follow_units + pinned, follow_lifts, follow_calls, stuck, shared


def b0_kinds(units, traits, lifts, renames, uses):
    """b0-kinds.tsv's rows (kind, count, note): each kind of move B0 is to take, with its count, `missing` where none;
    and the forwarders kept-home calls below a trait need."""
    def row(kind, n):
        return (kind, str(n), 'taken' if n else 'missing')
    return [row('whole files', sum(1 for r in units if '#' not in r[0])), row('span cuts', sum(1 for r in units if '#' in r[0])),
            row('trait receiver', len(traits)), row('lifts', len(lifts)), row('renames by table', len(renames)),
            ('in_store forwarders', str(sum(1 for r in uses if r[6] == 'in_store')), 'kept-home calls below a trait')]


def b0_support(refs, rows, moves):
    """support.tsv's unit rows B0 needs (`rows`: the full plan's, unit first): those a moving test's lines reference
    (`moves`: B0's test-moves rows, helpers included), or a kept support item's, to a fixed point."""
    def desc(k):
        return k.split(' ', 4)[4] if k.count(' ') >= 4 else k

    key_of = {refs[k]['file'] + '#' + desc(k): k for k in refs}
    spans = [(refs[key_of[t]]['file'], *refs[key_of[t]]['span']) for t, _f, how, *_ in moves if how == 'move' and t in key_of]
    wanted = {r[0] for r in rows}
    kept = set()
    while True:
        more = set()
        for u in wanted - kept:
            k = key_of.get(u)
            for file, lines in (refs[k].get('refs', {}) if k else {}).items():
                if any(f == file and lo <= n <= hi for f, lo, hi in spans for n in lines):
                    more.add(u)
        if not more:
            break
        kept |= more
        spans += [(refs[key_of[u]]['file'], *refs[key_of[u]]['span']) for u in more]
    return [r for r in rows if r[0] in kept]


def renames_of(path):
    """renames.tsv as new name -> today's (rows `today's  new  why`)."""
    with open(path, encoding='utf-8') as f:
        return {r[1]: r[0] for r in (line.rstrip('\n').split('\t') for line in f if line.strip() and not line.startswith('#'))}


def _header(path):
    with open(path, encoding='utf-8') as f:
        return [line for line in f if line.startswith('#')][:1]


def renames_lines(path, renamed, why):
    """b0/renames.tsv's lines in rules/renames.tsv's form (`path`), as the mover reads both: its `#` header line as it is,
    then a row for each crate B0 renames in place (`renamed`: today's -> new), with B0's why."""
    return _header(path) + [f'{a}\t{b}\t{why}\n' for a, b in sorted(renamed.items())]


def header_differs(lines, path):
    """The finding where b0/renames.tsv's header (`lines`: its lines) is not rules/renames.tsv's (`path`)."""
    first = lines[0] if lines else ''
    return [] if [first] == _header(path) else [f"b0: renames.tsv's header is not rules/renames.tsv's: {first.rstrip(chr(10))}"]


def cut_rules(path, keep):
    """A rules file's lines cut to B0 (rules/places.tsv: the whole files B0 moves; rules/new-crates.tsv: the crates B0
    fills; `keep`: those first fields): its `#` header line as it is, then the rows whose first field B0 takes."""
    with open(path, encoding='utf-8') as f:
        rows = [line for line in f if line.strip() and not line.startswith('#')]
    return _header(path) + [r for r in rows if r.split('\t', 1)[0].rstrip('\n') in keep]


def rows_refused(lines, keep, name, what):
    """The findings for a B0 rules copy's rows (`lines`) whose first field B0 does not take (`keep`): `what` it names."""
    return [f'b0: {name} names {what}: {line.split(chr(9), 1)[0].rstrip(chr(10))}'
            for line in lines if line.strip() and not line.startswith('#') and line.split('\t', 1)[0].rstrip('\n') not in keep]


def methods_untraited(rows, traited):
    """The findings for B0 test-moves rows naming a method with no B0 traits row (`traited`: b0/traits.tsv's units)."""
    return [f'b0: test-moves names a method with no B0 traits row: {r[0]} calls {m}'
            for r in rows for m in r[4].split(',') if m and m not in traited]


def idle_traits(traits, uses):
    """The traits (by name) that move nothing in B0 (dry run 4): every method has a caller in the hub's crate (`uses`:
    trait-uses' rows, an `in_store` forwarder each), so each would come back to it. Their methods stay inherent where
    they are, and the owner's crate calls them as it does today."""
    held = {r[5] for r in uses if r[6] == 'in_store'}
    methods = {}
    for r in traits:
        methods.setdefault(r[1], set()).add(r[0])
    return {t for t, ms in methods.items() if ms <= held}


def drop_idle(traits, uses, units):
    """The rows without the traits that move nothing at this stage's end state ([`idle_traits`]): their traits rows,
    their methods' trait-uses rows and cuts (`units`: target-units' rows, unit first) go, and the methods kept home."""
    idle = idle_traits(traits, uses)
    home = {r[0] for r in traits if r[1] in idle}
    return ([r for r in traits if r[1] not in idle], [r for r in uses if r[5] not in home], [r for r in units if r[0] not in home],
            home)


def moved_by_dropped(rows, home):
    """The findings for moving tests (test-moves' rows) whose moved methods are all a dropped trait's (`home`, from
    [`drop_idle`]): decided before trait-uses, such a test would keep a move with no reason left. No re-decide for a
    case with none: it cannot pass silently, and a real one becomes the re-decide's red."""
    out = []
    for t, _file, how, _crate, methods, _why in rows:
        named = [m for m in methods.split(',') if m]
        if how == 'move' and named and all(m in home for m in named):
            out.append(f'test-moves: {t} moves only for {",".join(named)}, a method of a trait that moves nothing')
    return out


# A step: `const X: Step = Step { .., run: f }` or an `Opened` alike (the type by name or by its path), or
# `schema_step!(.., SCHEMA)`: its body.
STEP = re.compile(r'\bconst\s+[A-Z0-9_]+\s*:\s*(?:\w+::)*(?:Step|Opened)\s*='
                  r'\s*(?:(?:\w+::)*(?:Step|Opened)\s*\{.*\brun:\s*([a-z0-9_]+)'
                  r'|(?:\w+::)*schema_step!\(.*,\s*([A-Z0-9_]+)\s*\))')


def open_steps_moving(rows, text_of):
    """The findings for open steps moving (`rows`: (unit, from, to); `text_of(unit)`: its declaration's line): the open
    steps stay in store until 0.21 (the owner: the user data's 2026-12-18, every database's 2026-12-19), so a `Step` const
    or what it runs (its fn, or the schema const its macro names) going anywhere is named, whether or not the rules list it."""
    runs = {}
    for u, *_ in rows:
        m = STEP.search(text_of(u) or '')
        if m:
            runs[u[:u.rfind('/') + 1] + (m.group(1) + '().' if m.group(1) else m.group(2) + '.')] = u
    out = []
    for u, src, to, *_ in rows:
        if to == src:
            continue
        if u in runs:
            out.append(f'open steps: {u} (the run of {runs[u]}) moves to {to}; the open steps stay in store until 0.21')
        elif STEP.search(text_of(u) or ''):
            out.append(f'open steps: {u} moves to {to}; the open steps stay in store until 0.21')
    return out
