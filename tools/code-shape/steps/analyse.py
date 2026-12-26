"""Sizing from the compiler's index (refs.json, scip_refs.py) on the tree the index was built from (tree-<commit>/server).

1. Crate edges: for each pair A -> B of our crates, the references from A's code to symbols B defines, split production / test
   (a test file, or a line inside a #[cfg(test)] module), and by kind (function, type, other). Edges in the manifests with no
   production reference are test-only or unused. The tower height over manifest edges and over production-used edges.
2. Store functions: each production function store defines, its owner (its SQL tables by owners.rs' claims, as
   store_split.py judges), and its production callers by crate. Moving it to its owner's crate is plain when every caller
   outside store can depend on that owner without a cycle and no store code left behind calls it; otherwise it needs a seam.
Usage: python -I analyse.py <tree/server>"""
import json, os, re, sys, collections
S = sys.argv[1]
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
R = json.load(open(os.path.join(HERE, 'refs.json')))

# --- crates: dir -> package name, and manifest production edges -------------------------------------------------------------
pkg_of_dir, deps = {}, {}
def manifest(path):
    t = open(path, encoding='utf-8').read()
    name = re.search(r'^name\s*=\s*"([^"]+)"', t, re.M).group(1)
    m = re.search(r'^\[dependencies\]\n(.*?)(?=^\[|\Z)', t, re.M | re.S)
    d = set(re.findall(r'^(cratarr-[a-z0-9-]+)\s*[.=]', m.group(1), re.M)) if m else set()
    return name, d
for d in sorted(os.listdir(os.path.join(S, 'crates'))):
    p = os.path.join(S, 'crates', d, 'Cargo.toml')
    if os.path.exists(p):
        n, dd = manifest(p); pkg_of_dir[d] = n; deps[n] = dd
n, dd = manifest(os.path.join(S, 'Cargo.toml')); pkg_of_dir['server'] = n; deps[n] = dd
if os.path.exists(os.path.join(S, 'rules', 'Cargo.toml')):
    n, dd = manifest(os.path.join(S, 'rules', 'Cargo.toml')); pkg_of_dir['rules'] = n; deps[n] = dd
for k in deps:
    deps[k] = {x for x in deps[k] if x in deps}

# --- test lines: files that are tests, and each file's #[cfg(test)] module spans ------------------------------------------------
CUT = re.compile(r'^\s*#\[cfg\((?:any\()?test[^\]]*\]\s*\n(?:\s*#\[[^\]]*\]\s*\n)*\s*(?:pub(?:\([a-z]+\))? )?mod \w+\s*\{', re.M)
# Test modules from the index: a module (a symbol ending in '/') whose definition has #[cfg(test)] or
# #[cfg(any(test, ...))] among the attributes just above it; its extent is the index's, exact.
_spans = collections.defaultdict(list)
_CFG = re.compile(r'#\[cfg\((?:any\()?test\b')
def _src(path):
    full = os.path.join(S, path)
    return open(full, encoding='utf-8', errors='replace').read().split('\n') if os.path.exists(full) else []
_cache = {}
for _sym, _v in R.items():
    if not _sym.endswith('/') or not _v.get('span'): continue
    a, b = _v['span']
    if b <= a: continue  # `mod x;` pointing at its own file: that file's own module is judged by its declaration below
    ls = _cache.setdefault(_v['file'], _src(_v['file']))
    k = _v['line'] - 1
    while k >= 0 and (ls[k].strip().startswith('#[') or ls[k].strip().startswith('///') or ls[k].strip().startswith('//')):
        if _CFG.search(ls[k]):
            _spans[_v['file']].append((a, b)); break
        k -= 1
# whole files that are test modules: declared `#[cfg(test)] mod x;` beside them
def _declared_test_files():
    out = set()
    for r, _, fs in os.walk(os.path.join(S, 'crates')):
        for f in fs:
            if not f.endswith('.rs'): continue
            p = os.path.join(r, f); rel = os.path.relpath(p, S).replace(os.sep, '/')
            t = open(p, encoding='utf-8', errors='replace').read()
            for m in re.finditer(r'#\[cfg\((?:any\()?test\b[^\n]*\n(?:\s*#\[[^\n]*\n)*\s*(?:pub(?:\([a-z]+\))? )?mod (\w+);', t):
                d = os.path.dirname(rel) if f in ('mod.rs', 'lib.rs', 'main.rs') else rel[:-3]
                for cand in (f'{d}/{m.group(1)}.rs', f'{d}/{m.group(1)}/mod.rs'):
                    if os.path.exists(os.path.join(S, cand)): out.add(cand)
    return out
_test_files = _declared_test_files()
def test_spans(path):
    return _spans.get(path, [])
def is_test(path, line):
    if path in _test_files or any(path.startswith(t[:-len('mod.rs')]) for t in _test_files if t.endswith('/mod.rs')):
        return True
    if path.endswith('_tests.rs') or '/tests/' in path or path.startswith('tests/') or '/benches/' in path or path.startswith('benches/'):
        return True
    return any(a <= line <= b for a, b in test_spans(path))

def crate(path):
    m = re.match(r'crates/([^/]+)/', path)
    if m: return pkg_of_dir.get(m.group(1))
    if path.startswith(('src/', 'tests/', 'benches/')): return pkg_of_dir['server']
    if path.startswith('rules/'): return pkg_of_dir.get('rules')
    return None

def kind(sym):
    if sym.endswith(').'): return 'fn'
    if sym.endswith('#'): return 'type'
    if sym.endswith('!'): return 'macro'
    return 'other'

# --- 1. edges ---------------------------------------------------------------------------------------------------------------------
edge = collections.defaultdict(lambda: collections.Counter())
for sym, v in R.items():
    b = crate(v['file'])
    if b is None: continue
    for path, lines in v['refs'].items():
        a = crate(path)
        if a is None or a == b: continue
        for ln in lines:
            t = 'test' if is_test(path, ln) else 'prod'
            edge[(a, b)][t] += 1
            edge[(a, b)][f'{t}:{kind(sym)}'] += 1

def height(g):
    memo = {}
    def h(n):
        if n not in memo: memo[n] = 1 + max([h(d) for d in g.get(n, ())] or [0])
        return memo[n]
    return max(h(n) for n in g)

used = {a: {b for b in deps[a] if edge[(a, b)]['prod'] > 0} for a in deps}
print(f'crates {len(deps)}; manifest production edges {sum(len(v) for v in deps.values())}; '
      f'with production references {sum(len(v) for v in used.values())}')
print(f'tower height: manifests {height(deps)}, production-used edges {height(used)}')
print('\nmanifest edges with no production reference:')
for a in sorted(deps):
    for b in sorted(deps[a] - used[a]):
        e = edge[(a, b)]
        print(f'  {a} -> {b}: test refs {e["test"]}' + ('  (unused)' if not e['test'] else '  (test-only)'))
extra = [(a, b) for (a, b), e in edge.items() if e['prod'] and b not in deps.get(a, ())]
if extra:
    print('\nproduction references with no manifest edge (re-exports, or as the index reads them):')
    for a, b in sorted(extra): print(f'  {a} -> {b}: {edge[(a, b)]["prod"]}')
print('\nthe thinnest production edges (<= 5 production references): a move or a seam removes them')
thin = sorted(((e['prod'], a, b) for (a, b), e in edge.items() if 0 < e['prod'] <= 5 and b in deps.get(a, ())))
for n, a, b in thin:
    e = edge[(a, b)]
    print(f'  {n:3}  {a} -> {b}  (fn {e["prod:fn"]}, type {e["prod:type"]}, other {e["prod:other"] + e["prod:macro"]})')

# --- 2. store functions ---------------------------------------------------------------------------------------------------------
OWNER_CRATE = {'Core': 'cratarr-core', 'Media': 'cratarr-media', 'Catalogue': 'cratarr-catalogue', 'Store': 'cratarr-store',
               'Runner': 'cratarr-runner', 'Served': 'cratarr-library', 'Base': 'cratarr-base', 'Listening': 'cratarr-listening',
               'Records': 'cratarr-discography', 'Playlists': 'cratarr-playlists', 'Crates': 'cratarr-crates',
               'Playing': 'cratarr-playing', 'Requests': 'cratarr-requests', 'Incoming': 'cratarr-incoming', 'Api': 'cratarr-api'}
sys.argv = ['store_split.py', S]
import importlib.util, io, contextlib
spec = importlib.util.spec_from_file_location('ss', os.path.join(STEPS, 'store_split.py'))
ss = importlib.util.module_from_spec(spec)
with contextlib.redirect_stdout(io.StringIO()):
    spec.loader.exec_module(ss)
# per store file: function spans (start line 0-based, end, name, owner) as store_split judges them
root = os.path.join(S, 'crates', 'store', 'src')
fn_owner = {}  # (rel path from S, start line) -> owner key
for r, _, fs in os.walk(root):
    for f in fs:
        if not f.endswith('.rs') or f.endswith('_tests.rs'): continue
        p = os.path.join(r, f); rel = os.path.relpath(p, S).replace(os.sep, '/')
        t = open(p, encoding='utf-8', errors='replace').read()
        m = ss.CUT.search(t)
        if m: t = t[:m.start()]
        ls = t.split('\n')
        starts = [i for i, l in enumerate(ls) if ss.FN.match(l)]
        for k, s0 in enumerate(starts):
            body = '\n'.join(ls[s0:(starts[k + 1] if k + 1 < len(starts) else len(ls))])
            owners = set()
            for tm in ss.KW.finditer(body): owners |= ss.owner_of.get(tm.group(1).lower(), set())
            fn_owner[(rel, s0)] = ('no table' if not owners else next(iter(owners)) if len(owners) == 1 else 'mixed')

below = {}  # crate -> every crate it depends on, transitively (manifest edges)
def down(n):
    if n not in below:
        s = set()
        for d in deps.get(n, ()): s |= {d} | down(d)
        below[n] = s
    return below[n]

STORE = pkg_of_dir['store']
stats = collections.Counter(); lines_by = collections.Counter(); seams = []; thin_calls = []
starts_of = collections.defaultdict(list)
for (rel, s0), o in fn_owner.items(): starts_of[rel].append((s0, o))
for rel in starts_of: starts_of[rel].sort()
def enclosing(path, line):
    """The owner of the store function a line sits in (None: before the first fn, types and consts)."""
    best = None
    for s0, o in starts_of.get(path, ()):
        if s0 <= line: best = o
        else: break
    return best
for sym, v in R.items():
    if crate(v['file']) != STORE or kind(sym) != 'fn' or v['test']: continue
    key = (v['file'], v['line'])
    if key not in fn_owner: continue  # a method in an impl at another indent, or a test fn
    owner = fn_owner[key]
    callers = collections.Counter()
    store_owners = collections.Counter()  # the owners of the store functions that call it
    for path, ls in v['refs'].items():
        c = crate(path)
        for ln in ls:
            if is_test(path, ln): continue
            if c == STORE: store_owners[enclosing(path, ln)] += 1
            elif c: callers[c] += 1
    if owner in ('no table', 'mixed'):
        stats[owner] += 1; continue
    O = OWNER_CRATE.get(owner)
    bad = [c for c in callers if c != O and (c in down(O))]  # O sits above c: c cannot depend on O
    # store callers: the same owner moves with it; another owner's crate may call it when it sits above O, not below;
    # code that stays in the thin store (no table, mixed, outside any fn) sits below every owner, so it cannot.
    stays = sum(n for o, n in store_owners.items() if o in ('no table', 'mixed', None))
    below_owner = [o for o in store_owners if o not in ('no table', 'mixed', None) and o != owner
                   and OWNER_CRATE.get(o) in down(O)]
    if bad:
        stats['seam: a caller below its owner'] += 1; seams.append((owner, v['file'], sym.split(' ')[-1], sorted(bad)))
    elif below_owner:
        stats['seam: a lower owner\'s store code calls it'] += 1
    elif stays:
        stats['seam: thin-store code calls it'] += 1; thin_calls.append((owner, sym.split(' ')[-1], stays))
    else:
        stats['plain move'] += 1
print(f'\nstore production functions by what moving them takes ({sum(stats.values())} counted):')
for k, n in stats.most_common(): print(f'  {k:34} {n}')
by_owner = collections.Counter(o for o, *_ in seams)
print('seams from a caller below the owner, by owner:', ', '.join(f'{k} {n}' for k, n in by_owner.most_common()))
for o, f, s, bad in seams[:15]: print(f'  {o:10} {s[:70]:70} called from {", ".join(b.replace("cratarr-", "") for b in bad)}')
json.dump({'edges': {f'{a}->{b}': dict(e) for (a, b), e in edge.items()}, 'seams': seams, 'stats': stats},
          open(os.path.join(HERE, 'analyse.json'), 'w'), indent=1)
tc = collections.Counter(o for o, *_ in thin_calls)
print('thin-store callers, by owner of the called fn:', ', '.join(f'{k} {n}' for k, n in tc.most_common()))
# the helpers: no-table production fns in store, by who calls them (one owner's code only -> it follows that owner)
follow = collections.Counter()
for sym, v in R.items():
    if crate(v['file']) != STORE or kind(sym) != 'fn' or v['test']: continue
    if fn_owner.get((v['file'], v['line'])) != 'no table': continue
    users = set()
    for path, ls in v['refs'].items():
        for ln in ls:
            if is_test(path, ln): continue
            c = crate(path)
            users.add(('store:' + str(enclosing(path, ln))) if c == STORE else c)
    owners = {u for u in users if u and not u.startswith('store:None') and not u.startswith('store:no table') and not u.startswith('store:mixed')}
    follow['unused in production' if not users else 'one user: follows it' if len(owners) <= 1 else 'shared: stays thin'] += 1
print('no-table store functions:', ', '.join(f'{k} {n}' for k, n in follow.most_common()))
