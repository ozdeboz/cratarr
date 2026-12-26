"""Methods and trait impls the 0.20 target places away from their type (decision 0115). Rust's rule (the Reference, Implementations): an inherent impl lives in its type's crate; a trait impl
in the trait's crate or the type's (the orphan rule). The simulation (target.py) moves methods as free units, so every
method it places away from its type needs a treatment. This resolves each impl's type through the compiler's index
(refs.json: the type referenced from the method's file at or before the method), then sorts the away-placed ones:

  lift      its verdict lifts it to a unit of work at the top (app, api, server): becomes a free function
  follows   the type itself moves with most of its methods elsewhere: the method's verdict is stale
  other     a verdict of its own away from its type: to decide
and for each, what it would need from its type in another crate: private fields read (by `self.x` in the method's
lines), private methods called. Trait impls placed in neither the trait's crate nor the type's are illegal.

Usage: python -I methods_check.py [commit of the index, default index-commit.txt]   -> methods-away.tsv + a summary.
"""
import collections, contextlib, io, json, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from method_kinds import kind as method_kind, private_called  # noqa: E402
from impl_type import impl_header, resolve_at  # noqa: E402
from hub_data import held_types  # noqa: E402

HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
os.chdir(HERE)
SERVER = os.environ['CODE_SHAPE_SERVER']  # the tree the index was made of: its lines are the index's
COMMIT = os.environ['CODE_SHAPE_COMMIT']
ns = {'__file__': os.path.join(STEPS, 'target.py'), '__name__': 'target'}
sys.argv = [ns['__file__']]
with contextlib.redirect_stdout(io.StringIO()):
    exec(compile(open(ns['__file__'], encoding='utf-8').read(), ns['__file__'], 'exec'), ns)
place = ns['place']
refs = json.load(open('refs.json', encoding='utf-8'))

_src = {}
def line_of(path, n):
    if path not in _src:
        full = os.path.join(SERVER, path)
        _src[path] = open(full, encoding='utf-8', errors='replace').read().split('\n') if os.path.exists(full) else []
    s = _src[path]
    return s[n] if 0 <= n < len(s) else ''

def desc(k): return k.split(' ', 4)[4] if k.count(' ') >= 4 else k
def unit(k): return refs[k]['file'] + '#' + desc(k)
def tgt(name): return place(name)[0]
def is_pub(k):
    r = refs[k]; return bool(re.match(r'\s*pub\s', line_of(r['file'], r['line'])))  # plain pub: pub(crate) is private to another crate

# types by simple name: keys whose descriptor ends with Name# (struct, enum, trait)
by_name = collections.defaultdict(list)
for k in refs:
    m = re.search(r'(?:^|/)([A-Za-z_][A-Za-z0-9_]*)#$', desc(k))
    if m: by_name[m.group(1)].append(k)
# members of a type: Type#field. and impl#[Type]method().
fields_of = collections.defaultdict(list)
for k in refs:
    m = re.match(r'(.*#)([a-z_][a-z0-9_]*)\.$', k)
    if m and '(' not in k: fields_of[m.group(1)].append(k)
methods_of = collections.defaultdict(list)
for k in refs:
    m = re.search(r'impl#\[`?([A-Za-z_][A-Za-z0-9_]*)[^\]]*\]([a-z_][a-z0-9_]*)\(\)\.$', desc(k))
    if m: methods_of[m.group(1)].append(k)

HOW = collections.Counter()  # how each impl's type was found: by its header, by the nearest reference, the only one, none
def resolve(name, file, line):
    """The type named `name` the compiler saw on the header of the impl holding `line` (steps/impl_type.py); else the one
    referenced from `file` nearest before `line`; else the only one."""
    line_of(file, 0)
    header = impl_header(_src.get(file, []), line, name)
    if header is not None:
        k = resolve_at({c: refs[c]['refs'] for c in by_name.get(name, [])}, file, header)
        if k: HOW['header'] += 1; return k
    best = None
    for k in by_name.get(name, []):
        ls = [l for l in refs[k]['refs'].get(file, []) if l <= line]
        if refs[k]['file'] == file and refs[k]['line'] <= line: ls.append(refs[k]['line'])
        if ls and (best is None or max(ls) > best[1]): best = (k, max(ls))
    if best: HOW['nearest'] += 1; return best[0]
    c = by_name.get(name, [])
    HOW['only' if len(c) == 1 else 'none'] += 1
    return c[0] if len(c) == 1 else None

_type_of = {}
def type_of(o, tname):
    # the type a method of `tname` belongs to, by the compiler's index (cached: a hub type has hundreds of methods)
    if o not in _type_of: _type_of[o] = resolve(tname, refs[o]['file'], refs[o]['line'])
    return _type_of[o]

rows, illegal, unresolved, types = [], [], 0, []
for k, r in refs.items():
    if r.get('test'): continue
    d = desc(k)
    m = re.search(r'impl#\[`?([A-Za-z_][A-Za-z0-9_]*)[^\]]*\](?:\[([A-Za-z_][A-Za-z0-9_]*)[^\]]*\])?([a-z_][a-z0-9_]*)\(\)\.$', d)
    if not m: continue
    tname, trait, meth = m.groups()
    tk = resolve(tname, r['file'], r['line'])
    if not tk: unresolved += 1; continue
    mt, tt = tgt(unit(k)), tgt(unit(tk))
    if not trait: types.append((unit(k), unit(tk)))
    if not mt or not tt or mt == tt or '-' in (mt, tt): continue
    if trait:
        trk = resolve(trait, r['file'], r['line'])
        trt = tgt(unit(trk)) if trk else None
        if mt != trt: illegal.append((unit(k), tname, trait, tt, trt, mt))
        continue
    lo, hi = r['span'][0], r['span'][1]
    tprefix = desc(tk)
    privf = sorted({desc(f).rsplit('#', 1)[1].rstrip('.') for f in fields_of.get(tk, []) if not is_pub(f)
                    and any(lo <= l <= hi for l in refs[f]['refs'].get(r['file'], []))})
    others = [(re.sub(r'\(\)\.$', '', desc(o).split(']')[-1]), is_pub(o), tgt(unit(o)) == tt, refs[o]['refs'].get(r['file'], []))
              for o in methods_of.get(tname, []) if o != k and type_of(o, tname) == tk]
    privm = private_called(lo, hi, others)
    why = place(unit(k))[1]
    kind = method_kind(mt, why)
    rows.append([unit(k), tname, tt, mt, hi - lo + 1, kind, ','.join(privf), why, ','.join(privm), unit(tk)])

# 'follows': the type's methods mostly go one place other than the type
dest = collections.defaultdict(collections.Counter)
for row in rows: dest[(row[1], row[2])][row[3]] += 1
for row in rows:
    if row[5] == 'other' and sum(dest[(row[1], row[2])].values()) >= 5: row[5] = 'hub'
# A type a hub's field holds is the hub's data (hub_data; the owner, 2026-12-18): it stays with the hub in B1a, and its methods
# away are its owners' traits' too, however few.
tk_of = {unit(k): k for ks in by_name.values() for k in ks}
for _name, crate, tu in sorted({(r[1], r[2], r[9]) for r in rows if r[5] == 'hub'}):
    held = held_types([line_of(refs[f]['file'], refs[f]['line']) for f in fields_of.get(tk_of.get(tu), [])],
                      {r[1] for r in rows if r[2] == crate})
    for row in rows:
        if row[5] == 'other' and row[1] in held and row[2] == crate: row[5] = 'hub'
# Each inherent method and its type, wherever the two go: the check asks where the finished plan leaves each
# (mover_tables.uncovered), a type the rules dissolve too.
with open('method-types.tsv', 'w', encoding='utf-8', newline='\n') as w:
    w.write('method\ttype unit\n')
    w.writelines('\t'.join(r) + '\n' for r in sorted(types))
with open('methods-away.tsv', 'w', encoding='utf-8', newline='\n') as w:
    w.write('method\ttype\ttype placed in\tmethod placed in\tlines\tkind\tprivate fields read\twhy\tprivate methods called\ttype unit\n')
    for row in sorted(rows, key=lambda x: (x[5], x[1], x[0])): w.write('\t'.join(map(str, row)) + '\n')
print(f'index {COMMIT}; unresolved impl methods: {unresolved}; types found ' + ', '.join(f'{k} {v}' for k, v in HOW.most_common()))
print(f'inherent methods away from their type: {len(rows)}, {sum(r[4] for r in rows):,} lines')
for kind in ('lift', 'hub', 'other'):
    rs = [r for r in rows if r[5] == kind]
    print(f'  {kind:9} {len(rs):4} methods, {sum(r[4] for r in rs):6,} lines; reading private fields: {sum(1 for r in rs if r[6])}; calling private methods left behind: {sum(1 for r in rs if r[8])}')
    fc = collections.Counter(f for r in rs for f in r[6].split(',') if f); print('            fields read most: ' + ', '.join(f'{f} {n}' for f, n in fc.most_common(6)))
print('by type (methods away, where the type goes -> where they go):')
for (t, tt), c in sorted(dest.items(), key=lambda kv: -sum(kv[1].values()))[:14]:
    print(f'  {t:22} type in {tt:12} {sum(c.values()):4} away: ' + ', '.join(f'{d} {n}' for d, n in c.most_common(4)))
# The judge's input (shape.py): each impl placed in neither its trait's crate nor its type's.
with open('illegal-impls.tsv', 'w', encoding='utf-8', newline='\n') as w:
    w.write('method\ttype\ttrait\ttype placed in\ttrait placed in\tmethod placed in\n')
    for row in sorted(illegal, key=str): w.write('\t'.join(map(str, row)) + '\n')
print(f'illegal trait impls (in neither the trait\'s crate nor the type\'s): {len(illegal)}')
for u, t, tr, tt, trt, mt in illegal[:20]: print(f'  impl {tr} for {t}: type in {tt}, trait in {trt}, placed in {mt}   ({u.split("/src/")[-1][:70]})')
