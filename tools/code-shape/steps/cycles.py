"""The crate cycles a move would make: cargo refuses one, and the mover before it writes a file, so a plan with one never
runs, whatever pass clears its tier edges. Pure: the references between units, their places and OWN-1's tiers in, the
edges closing a cycle out. A cut (rules/cuts.tsv) is an interface still to build, so a reference it bridges counts as it is."""

import re

# An item's first line: a statement under a cfg is none (gated_statements).
_ITEM = re.compile(r'\s*(pub(\([^)]*\))?\s+)?(async\s+|unsafe\s+|const\s+)*(fn|struct|enum|const|static|type|trait|mod|impl|use|macro_rules!)\b')


def _way(out, start, end):
    """The shortest way from one crate to another by the crates' edges (`out`: crate -> crates it uses), or None."""
    ways, seen = [(start,)], {start}
    for way in ways:  # grows as it is read: breadth first
        if way[-1] == end:
            return way
        for c in sorted(out.get(way[-1], set()) - seen):
            seen.add(c)
            ways.append((*way, c))
    return None


def crate_cycles(edges, placed, kept, tier):
    """The crate edges that break the tiers and close a cycle: (using crate, used crate, references, the way back as crates,
    ((using unit, used unit, references), ...)), sorted. `edges`: (using, used, references); `placed`: a unit's or a file's
    crate after the move, a unit with none its file's; `kept`: a method whose body the mover leaves in its hub's crate
    (trait-uses' `in_store`) -> that crate, where it calls from, and where a caller not above its trait's crate reaches it."""
    def at(u):
        return (placed.get(u) or placed.get(u.split('#', 1)[0]) or '-').rstrip('^')

    pairs, out = {}, {}
    for using, used, n in edges:
        a, b = kept.get(using) or at(using), at(used)
        if used in kept and not tier.get(a, -1) > tier.get(b, 99) and a != b:
            b = kept[used]
        if a == b or '-' in (a, b):
            continue
        pairs.setdefault((a, b), []).append((using, used, n))
        out.setdefault(a, set()).add(b)
    found = []
    for (a, b), refs in sorted(pairs.items()):
        way = _way(out, b, a) if tier.get(b, 99) >= tier.get(a, 99) else None
        if way:
            found.append((a, b, sum(n for *_, n in refs), way, tuple(sorted(refs))))
    return found


def pub_use_lines(text):
    """The lines of a file's `pub use` items, each item's every line (`text`: the file's)."""
    out, open_at = set(), None
    for n, line in enumerate(text.split('\n'), 1):
        if open_at is None and line.lstrip().startswith('pub use '):
            open_at = n
        if open_at is not None:
            out.add(n)
            if ';' in line:
                open_at = None
    return out


def _placed_parent(name, placed):
    """An item with no place of its own (a field, a variant) stands with its nearest placed parent, its type: by its
    descriptor, one segment off at a time. One with none keeps its name (its file's place)."""
    file, _, d = name.partition('#')
    while d and f'{file}#{d}' not in placed:
        cut = max(d[:-1].rfind('#'), d[:-1].rfind('/'))
        d = d[:cut + 1] if cut >= 0 else ''
    return f'{file}#{d}' if d else name


def outer_edges(refs, tests, pub_uses, placed, tier):
    """The references from code that is no unit, which the mover places all the same: a test fn, where test-moves sends
    it, and a `pub use`, where its file goes. `refs`: the index's symbols (key -> file, and the lines naming it, by file);
    `tests`: each test fn (file#descriptor) -> (file, first line, last line), the index's lines (from 0); `pub_uses`: each
    file's `pub use` lines, the file's (from 1);
    `placed`: a unit's or a file's crate after the move. A `pub use` of an item placed above its file's crate is dropped
    with it (the mover's rule), so it is no edge. (using, used, references) out, sorted."""
    def at(u):
        return (placed.get(u) or placed.get(u.split('#', 1)[0]) or '-').rstrip('^')

    in_file = {}
    for t, (file, first, last) in tests.items():
        in_file.setdefault(file, []).append((first, last, t))
    count = {}
    for k, r in refs.items():
        used = r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k)
        if used.endswith('/'):
            continue  # a module is a path: where its file is cut, the path stands in each piece
        used = _placed_parent(used, placed)
        for file, lines in r.get('refs', {}).items():
            for n in lines:
                test = next(((t, first, last) for first, last, t in in_file.get(file, ()) if first <= n <= last), None)
                if test and r['file'] == file and test[1] <= r.get('line', -1) <= test[2]:
                    continue  # an item declared in its holder's own body goes with it
                test = test[0] if test else None
                if test:
                    key = (test, used)
                elif n + 1 in pub_uses.get(file, ()) and not tier.get(at(used), -1) > tier.get(at(file), 99):  # the file's from 1
                    key = (file, used)
                else:
                    continue
                count[key] = count.get(key, 0) + 1
    return sorted((a, b, n) for (a, b), n in count.items())


def test_spans(refs, rows):
    """Each test-moves row's test fn as the index has it: (file, first line, last line), the index's lines (from 0). The
    index marks tests by file alone, so the row, not that mark, says what is a test."""
    key = {refs[k]['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k): k for k in refs if refs[k].get('span')}
    return {r[0]: (refs[key[r[0]]]['file'], *refs[key[r[0]]]['span'][:2]) for r in rows if r[0] in key}


def crates_of_tests(rows, placed):
    """Where the mover puts each test of test-moves' `rows` (test, file, how, crate, ...): a moving or staying one at its
    row's crate; a B1b one, with no crate, at its file's home, as a staying one goes with its file (`placed`: a file's crate
    after the move)."""
    out = {}
    for r in rows:
        crate = r[3] or placed.get(r[1], '')
        if crate:
            out[r[0]] = crate.rstrip('^')
    return out


def helper_spans(refs, tests, at, units):
    """The tests' helper fns, which are no units: each goes where the tests (and helpers) calling it go, when they all go to
    one crate (the cut's rule; several is the cut's refusal, judged there). `tests`: each test fn -> (file, first, last), the
    index's lines; `at`: a test's crate; `units`: the plan's units. Each helper -> (file, first, last, crate)."""
    fns, by_file = {}, {}
    for k, r in refs.items():
        if k.endswith(').') and r.get('span'):
            u = r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k)
            by_file.setdefault(r['file'], []).append((r['span'][1] - r['span'][0], r['span'][0], r['span'][1], u))
            if u not in units and u not in tests:
                fns[u] = r
    for spans in by_file.values():
        spans.sort()
    crate = {t: at[t] for t in tests if t in at}
    out, outside = {}, set()
    while True:
        grew = False
        for u, r in fns.items():
            if u in out or u in outside:
                continue
            lands, waits = set(), False
            for file, lines in r.get('refs', {}).items():
                for n in lines:
                    holder = next((h for _s, a, b, h in by_file.get(file, ()) if a <= n <= b and h != u), None)
                    if holder in crate:
                        lands.add(crate[holder])
                    elif holder in fns and holder not in outside:
                        waits = True
                    else:
                        outside.add(u)  # called from code that is no test's: no tests' helper
            if u in outside or waits or len(lands) != 1:
                if len(lands) > 1:
                    outside.add(u)
                continue
            crate[u] = lands.pop()
            out[u] = (r['file'], *r['span'][:2], crate[u])
            grew = True
        if not grew:
            return out


def placed_holders(refs, placed, units, tests):
    """The fns the plan places that the units leave out (test support it pins, `for_tests()`), and so no edge reads: each
    -> (file, first, last), the index's lines. Test-only code all the same: cargo builds it with the test-utils feature."""
    out = {}
    for k, r in refs.items():
        if k.endswith(').') and r.get('span'):
            u = r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k)
            if u in placed and u not in units and u not in tests:
                out[u] = (r['file'], *r['span'][:2])
    return out


def gated_statements(text):
    """The statements under a test cfg inside a function's body (`#[cfg(any(test, feature = "test-utils"))] let _ = ..;`),
    as (first, last) lines of the file (from 1): its function's, built with the feature, read where it goes."""
    lines, out, i = text.split('\n'), [], 0
    while i < len(lines):
        if not re.match(r'\s*#\[cfg\((any\()?test\b', lines[i]):
            i += 1
            continue
        j = i + 1
        while j < len(lines) and lines[j].strip().startswith('#['):
            j += 1
        if j >= len(lines) or _ITEM.match(lines[j]):
            i = j
            continue
        depth, k = 0, j
        while k < len(lines):
            depth += sum(lines[k].count(o) for o in '([{') - sum(lines[k].count(c) for c in ')]}')
            if depth <= 0 and (';' in lines[k] or lines[k].rstrip().endswith('}')):
                break
            k += 1
        out.append((i + 1, min(k, len(lines) - 1) + 1))
        i = k + 1
    return out


def shorthand_refs(refs, line_of):
    """`refs` with each fn a const or static names by a field's shorthand (`Kind { id, fields, connect }`) counted as a
    reference from that line: the index records the field there, not the fn (the Studio's compile of B1a's tree: KIND
    in core named fields() and connect(), placed in app). `line_of(file, n)`: a line of the tree, 0-based."""
    out = {k: dict(r) for k, r in refs.items()}
    for k, r in refs.items():
        desc = k.split(' ', 4)[-1]
        if not desc.endswith('.') or desc.endswith(').') or '#' in desc or not r.get('span'):
            continue
        lo, hi = r['span']
        text = ' '.join(line_of(r['file'], n) for n in range(lo, hi + 1))
        for name in re.findall(r'[{,]\s*([a-z_][a-z0-9_]*)\s*(?=[,}])', text.partition('=')[2]):
            fn = k[:len(k) - len(desc)] + desc.rsplit('/', 1)[0] + '/' + name + '().'
            if fn in out and r['line'] not in out[fn].get('refs', {}).get(r['file'], []):
                named = dict(out[fn].get('refs', {}))
                named[r['file']] = sorted(named.get(r['file'], []) + [r['line']])
                out[fn]['refs'] = named
    return out


def in_store_reaches(in_hub, refs, place, tier):
    """The findings for an `in_store` method (`in_hub`: unit -> its hub's crate, where the mover keeps its body) whose body
    names an item placed above that crate (`place`: unit or file -> crate after): the body cannot follow it, so in_store
    fits only a method whose body stays below (the whole check on run-179: store's preferences, artists and facts bodies
    named index's, discography's and app's items, a cycle through store)."""
    unit_of = {r['file'] + '#' + k.split(' ', 4)[-1]: k for k, r in refs.items() if r.get('file')}
    out = []
    for m, hub in sorted(in_hub.items()):
        r = refs.get(unit_of.get(m, ''), {})
        if not r.get('span'):
            continue
        (lo, hi), f = r['span'], r['file']
        for k, q in sorted(refs.items()):
            u = q.get('file', '') + '#' + k.split(' ', 4)[-1]
            if u == m or u.endswith('/') or not any(lo <= n <= hi for n in q.get('refs', {}).get(f, [])):
                continue
            at = (place.get(u) or place.get(q.get('file', '')) or '').rstrip('^')
            if at and tier.get(at, -1) > tier.get(hub, 99):
                out.append(f"an in_store body names an item placed above its hub's crate: {m} ({hub}) names {u} ({at})")
    return out


def code_steps(edges, cuts, placed):
    """The cuts whose interface is the user's own crate (rules/cuts.tsv: a code step before the move removes the reference):
    their references go before the mover runs, so no cycle reads them, and each is a finding naming the step. `edges`:
    (using, used, references); `cuts`: (using prefix, used prefix, crate, why); `placed`: a user's crate. The edges kept,
    and the findings."""
    kept, counts = [], {}
    for a, b, n in edges:
        cut = next((c for c in cuts if a.startswith(c[0]) and b.startswith(c[1])), None)
        if cut and (placed.get(a) or '').rstrip('^') == cut[2]:
            counts[cut] = counts.get(cut, 0) + n
            continue
        kept.append((a, b, n))
    return kept, [f'a code step before the move: {c[0]} -> {c[1]} ({counts[c]} reference{"" if counts[c] == 1 else "s"}): {c[3]}'
                  for c in cuts if c in counts]


def support_spans(refs, support, placed, tests):
    """Public test support (`support`: units, a pub test-utils module's items and a test-only crate's) stays in its file
    unless the plan places it, built with the test-utils feature there: each item, a const as a fn, -> (file, first, last,
    crate), the index's lines; none where its file has no place. `tests`: those read already."""
    out = {}
    for k, r in refs.items():
        u = r['file'] + '#' + (k.split(' ', 4)[4] if k.count(' ') >= 4 else k)
        of_type = re.match(r'(.*[/#])impl#\[`?([A-Za-z0-9_]+)', u)  # a method goes with its type
        crate = (placed.get(u) or (of_type and placed.get(of_type.group(1) + of_type.group(2) + '#')) or placed.get(r['file'])
                 or '').rstrip('^')
        if u in support and u not in tests and r.get('span') and crate:
            out[u] = (r['file'], *r['span'][:2], crate)
    return out


def impure_in(place, refs, line_of, pure):
    """The findings for an item placed in a pure crate (`pure`: crate -> the crates it may use; rules/pure-crates.tsv) that
    uses another crate, by a path or a name its file imports, or reads a file, the clock, the network, the environment or
    a process through std (`place`: unit -> crate after; `line_of(file, n)`: the tree's lines, 0-based). A crate of the
    workspace is the tiers' to judge, so only the others count here."""
    io = ('fs', 'net', 'env', 'process')
    plain = {'crate', 'self', 'super', 'std', 'core', 'alloc', 'u8', 'u16', 'u32', 'u64', 'u128', 'usize', 'i8', 'i16',
             'i32', 'i64', 'i128', 'isize', 'f32', 'f64', 'str', 'char', 'bool', 'clippy', 'rustfmt'}
    modules = {s for k in refs for s in k.split(' ', 4)[-1].split('/')[:-1] if re.fullmatch(r'[a-z_][a-z0-9_]*', s)}

    def code(file, lo, hi):
        return ' '.join(re.sub(r'//.*$', '', re.sub(r'"(?:[^"\\]|\\.)*"', '""', line_of(file, n))) for n in range(lo, hi + 1))

    imports = {}

    def own(text):
        """The names a `use` of the workspace's or std's own items gives (`said as undo_said`, `use std::fmt`)."""
        return {a or x for m in re.finditer(r'\buse\s+(?:crate|self|super|std|core|alloc)::([^;]*)', text)
                for x, a in re.findall(r'\b([A-Za-z_]\w*)\b(?:\s+as\s+(\w+))?', m.group(1))}

    def imported(file):
        if file not in imports:
            names, n = {}, 0
            while n < 400:
                line = re.sub(r'//.*$', '', line_of(file, n)).strip()
                n += 1
                m = re.match(r'(?:pub(?:\([a-z]+\))?\s+)?use\s+([a-z_][a-z0-9_]*)::(.*?);?$', line)
                if not m:
                    continue
                root, tail = m.groups()
                if root == 'std':
                    for mod in io:
                        if re.match(rf'{mod}\s*;?$', tail):
                            names[mod] = f'std::{mod}'
                        elif re.match(rf'{mod}::', tail):
                            for x in re.findall(r'\b([A-Za-z_]\w*)\b(?!\s*::)', tail[len(mod) + 2:]):
                                names[x] = f'std::{mod}'
                        elif tail.startswith('{') and re.search(rf'\b{mod}\b(?!\s*::)', tail):
                            names[mod] = f'std::{mod}'
                elif root not in plain and root not in modules and not root.startswith('cratarr_'):
                    for x, alias in re.findall(r'\b([A-Za-z_]\w*)\b(?:\s+as\s+(\w+))?(?!\s*::)', tail):
                        if (alias or x) != '_':
                            names[alias or x] = root
            imports[file] = names
        return imports[file]

    out, heads = set(), {}
    for k, r in refs.items():
        unit = r.get('file', '') + '#' + k.split(' ', 4)[-1]
        crate = place.get(unit)
        desc = k.split(' ', 4)[-1]
        if crate not in pure or not r.get('span') or r.get('test') or re.search(r'(^|/)(tests|[a-z_]+_tests)/', desc) \
                or re.match(r'crates/[^/]+/(tests|benches|examples)/', r['file']) or r.get('crate') == 'test-utils':
            continue
        text = code(r['file'], *r['span'])
        if r['file'] not in heads:
            heads[r['file']] = own(' '.join(line_of(r['file'], i) for i in range(0, 400)))
        mine = own(text) | heads[r['file']]
        what = set()
        for root in re.findall(r'(?<![\w:.])([a-z_][a-z0-9_]*)\s*::', text):
            if root not in plain | mine and root not in modules and not root.startswith('cratarr_') and root not in pure[crate]:
                what.add(root)
        what |= {f'std::{mod}' for mod in io if re.search(rf'\bstd::{mod}\b', text)}
        what |= {m.group(0) for m in re.finditer(r'(?<![\w:])(?:std::time::)?(?:SystemTime|Instant)::now\b', text)}
        for name, root in imported(r['file']).items():
            if root not in pure[crate] and re.search(rf'(?<![\w:]){re.escape(name)}\b', text):
                what.add(root)
        out |= {(unit, crate, w) for w in what}
    return [f'an item placed in a pure crate uses what it may not: {u} ({c}) uses {w}' for u, c, w in sorted(out)]
