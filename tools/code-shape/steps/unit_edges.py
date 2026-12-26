"""Unit-to-unit production references, for simulating moves finer than a file (the store's files mix owners). A unit is
a production item with a span in the compiler's index: a function or method, or a type (with its fields, its impl
blocks' non-method lines left to the file); a field a move rule names is its own (steps/units.py). A reference
belongs to the innermost unit whose span holds its line, else to its file; a used symbol is the unit itself, else the
innermost unit holding its definition (a field: its type), else its file. Writes units.tsv (unit, file, crate, first
line, lines) and unit-edges.tsv (using, used, references); a unit is named `file#symbol`, a file's own lines `file`.
Usage: python -I unit_edges.py <tree/server>"""
import json, os, re, sys, bisect, collections
S = sys.argv[1]
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
sys.path.insert(0, STEPS)
# A file's test lines, as file_edges reads them, and the files of its test modules.
from cfg_test import test_floor, test_mod_files, test_ranges as ranges_in  # noqa: E402
from impl_type import header_body  # noqa: E402
from uses import assoc_owner, path_only as names_only, reexport as reexport_at  # noqa: E402  (a private use or a mod names; a re-export uses)
R = json.load(open(os.path.join(HERE, 'refs.json'), encoding='utf-8'))
def crate_of(p):
    m = re.match(r'(?:server/)?crates/([^/]+)/', p)
    if m: return m.group(1)
    if p.startswith('rules/'): return 'rules'
    if p.startswith('src/'): return 'server'
    return None
cut, src = {}, {}
def test_from(p):
    if p not in cut:
        n = None
        try:
            src[p] = open(os.path.join(S, p), encoding='utf-8', errors='replace').read().split('\n')
            n = test_floor(src[p])
        except OSError: src[p] = []
        cut[p] = n
    return cut[p]
def path_only(p, line):  # a private `use` or a `mod` line: a path, not a use (steps/uses.py; a re-export is a use of its own)
    test_from(p); return names_only(src[p], line)
TEST_MODS = set()  # files of modules declared under #[cfg(test)] (`#[cfg(test)] mod x;` or `#[cfg(test)]\n#[path = ..] mod x;`)
for d, _, fs in os.walk(S):
    for n in fs:
        if not n.endswith('.rs'): continue
        p = os.path.join(d, n)
        try: ls = open(p, encoding='utf-8', errors='replace').read().split('\n')
        except OSError: continue
        TEST_MODS.update(test_mod_files(os.path.relpath(p, S).replace(os.sep, '/'), ls))  # cfg_test's reading, #[path] too
print(len(TEST_MODS), 'test-only module files', file=sys.stderr)
open(os.path.join(HERE, 'test-mods.txt'), 'w', encoding='utf-8').write(''.join(t + chr(10) for t in sorted(TEST_MODS)))
def is_test_file(p):
    if p in TEST_MODS or any(p.startswith(t[:-len('mod.rs')]) for t in TEST_MODS if t.endswith('/mod.rs')): return True
    return p.endswith(('_tests.rs', '/tests.rs')) or p.startswith('tests/') or '/tests/' in p or '/benches/' in p or crate_of(p) == 'test-utils' or p.endswith('/moved_tests.rs')
ranges = {}
def test_ranges(p):  # each item under a test attribute: its lines, by its braces (cfg_test)
    if p not in ranges:
        test_from(p); ranges[p] = ranges_in(src[p])
    return ranges[p]
def is_test(p, line):
    if is_test_file(p): return True
    t = test_from(p)  # the tests' module: everything from it on is tests (a floor); an earlier test item, its own lines
    if t is not None and line >= t: return True
    return any(a <= line <= b for a, b in test_ranges(p))
from units import bare, unit_kind  # noqa: E402  (a field a move rule names is a unit of its own)
RULED = frozenset(r.split('\t', 1)[0] for r in open(os.path.join(RULES, 'moves.tsv'), encoding='utf-8').read().split('\n')
                  if r and not r.startswith('#'))
# units per file: (start, end, name), innermost first by smallest span
units = collections.defaultdict(list)
for sym, v in R.items():
    f = v['file']
    if crate_of(f) is None or is_test_file(f) or 'span' not in v: continue
    a, b = v['span'][0], v['span'][-1] if len(v['span']) > 1 else v['span'][0]
    if is_test(f, a) or not unit_kind(sym, f, RULED): continue
    units[f].append((a, b, bare(sym)))
def holder(f, line):
    best = None
    for a, b, s in units.get(f, ()):
        if a <= line <= b and (best is None or b - a < best[1] - best[0]): best = (a, b, s)
    return f'{f}#{best[2]}' if best else f
E = collections.Counter(); RE = collections.Counter()
TE = collections.Counter()  # (file, unit): test code's uses, those of an item under a test cfg (a testing helper) among them
for sym, v in R.items():
    df = v['file']
    if crate_of(df) is None or is_test_file(df) or sym.endswith('/'): continue
    if is_test(df, v.get('line', 0)):
        for f, lines in v['refs'].items():
            TE[(f, f'{df}#{bare(sym)}')] += sum(1 for l in lines if not path_only(f, l))
        continue
    own = assoc_owner(bare(sym))  # an impl block's const or type is its type's, not its file's
    if any(s == bare(sym) for _, _, s in units.get(df, ())): used = f'{df}#{bare(sym)}'
    elif own and any(s == own for _, _, s in units.get(df, ())): used = f'{df}#{own}'
    else: used = holder(df, v.get('line', 0))
    for f, lines in v['refs'].items():
        if crate_of(f) is None and not is_test_file(f): continue
        for l in lines:
            if path_only(f, l): continue
            if is_test(f, l): TE[(f, used)] += 1; continue
            u = holder(f, l)
            if u == f:  # an impl's header stands outside its methods: it goes with its block (impl_type.header_body)
                b = header_body(src[f], l, {a for a, _, _ in units.get(f, ())})
                if b is not None: u = holder(f, b)
            if u == used: continue
            if reexport_at(src[f], l): RE[(u, used)] += 1  # judged apart (target.py): kept only with an item that stays
            else: E[(u, used)] += 1
with open(os.path.join(HERE, 'units.tsv'), 'w', encoding='utf-8') as w:
    w.write('unit\tfile\tcrate\tline\tlines\n')
    for f, us in sorted(units.items()):
        for a, b, s in sorted(us):
            w.write(f'{f}#{s}\t{f}\t{crate_of(f)}\t{a + 1}\t{b - a + 1}\n')
with open(os.path.join(HERE, 'test-uses.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('file\tunit\treferences\n')
    w.writelines(f'{f}\t{b}\t{n}\n' for (f, b), n in sorted(TE.items()) if n)
with open(os.path.join(HERE, 'unit-edges.tsv'), 'w', encoding='utf-8') as w:
    w.write('using\tused\treferences\n')
    for (a, b), n in sorted(E.items()): w.write(f'{a}\t{b}\t{n}\n')
with open(os.path.join(HERE, 'reexport-edges.tsv'), 'w', encoding='utf-8') as w:
    w.write('using\tused\treferences\n')
    for (a, b), n in sorted(RE.items()): w.write(f'{a}\t{b}\t{n}\n')
print(sum(len(u) for u in units.values()), 'units in', len(units), 'files;', len(E), 'unit edges', file=sys.stderr)
