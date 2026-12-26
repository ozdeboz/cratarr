"""File-to-file production references across the whole server workspace, from the compiler's index (refs.json), for
simulating moves: a file's crate can change, so references inside a crate count too. A reference counts when its line is
production code (not a test file, not a test item nor at or after the file's tests' module: cfg_test); a symbol counts
when it is defined in production code. Writes file-edges.tsv (using file, used file, references) and files.tsv (file, crate, product lines).
Usage: python -I file_edges.py <tree/server>"""
import json, os, re, sys, collections
S = sys.argv[1]
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
R = json.load(open(os.path.join(HERE, 'refs.json'), encoding='utf-8'))
sys.path.insert(0, STEPS)
from cfg_test import TestLines  # noqa: E402  (a file's test lines, as unit_edges reads them)
def crate_of(p):
    m = re.match(r'(?:server/)?crates/([^/]+)/', p)
    if m: return m.group(1)
    if p.startswith('rules/'): return 'rules'
    if p.startswith('src/'): return 'server'
    return None
cut, size = {}, {}
def scan(p):  # a file's test lines, and its product lines: up to its tests' module
    if p not in cut:
        try: lines = open(os.path.join(S, p), encoding='utf-8', errors='replace').read().split('\n')
        except OSError: lines = []
        cut[p] = TestLines(lines)
        size[p] = cut[p].floor if cut[p].floor is not None else len(lines) - (lines[-1:] == [''])
    return cut[p]
def is_test_file(p):
    return p.endswith('_tests.rs') or '/tests/' in p or '/benches/' in p or crate_of(p) == 'test-utils' or p.endswith('/moved_tests.rs')
def is_test(p, line):
    if is_test_file(p): return True
    return scan(p).is_test(line)
E = collections.Counter()
files = set()
for sym, v in R.items():
    df = v['file']
    if crate_of(df) is None or is_test_file(df): continue
    if is_test(df, v.get('line', 0)): continue
    files.add(df)
    for f, lines in v['refs'].items():
        if f == df or crate_of(f) is None or is_test_file(f): continue
        n = sum(1 for l in lines if not is_test(f, l))
        if n: E[(f, df)] += n; files.add(f)
with open(os.path.join(HERE, 'file-edges.tsv'), 'w', encoding='utf-8') as w:
    w.write('using\tused\treferences\n')
    for (a, b), n in sorted(E.items()): w.write(f'{a}\t{b}\t{n}\n')
for root, _, fs in os.walk(S):
    for f in fs:
        if f.endswith('.rs'):
            p = os.path.relpath(os.path.join(root, f), S).replace(os.sep, '/')
            if crate_of(p) and not is_test_file(p): files.add(p)
with open(os.path.join(HERE, 'files.tsv'), 'w', encoding='utf-8') as w:
    w.write('file\tcrate\tlines\n')
    for p in sorted(files):
        scan(p); w.write(f'{p}\t{crate_of(p)}\t{size[p]}\n')
print(len(E), 'file edges;', len(files), 'production files;', sum(size[p] for p in files), 'product lines', file=sys.stderr)
