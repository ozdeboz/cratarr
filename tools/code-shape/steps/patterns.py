"""Pattern map of the store crate's production functions, for scripting 0.20's moves (decision 0115: mapped by category and
dimension). One row per function, from the compiler's index (refs.json: exact
extents and references) and the function's own text:

  shape      where it lives: a method of which type (inherent or a trait's), or a free fn; receiver; async; visibility; lines
  data       its tables' owners (owners.rs' claims), read or write, how its SQL names a table (literal / built / a variable),
             how it reaches the database (self's connection, a passed Connection, a transaction, Store::read/write)
  marks      owned::acting::<Mark>() / acting_for(..) in its body
  callers    production callers outside store by crate, judged against the owner's crate (none / the owner's / above it /
             below it); store callers by their own owner (same / another above / another below / thin store)
  needs      what its body refers to: store items by kind and owner, other crates

Writes patterns.csv (one row each) and prints the clusters: rows grouped by the dimensions a script would branch on.
Usage: python -I patterns.py <tree/server>"""
import csv, json, os, re, sys, collections
S = sys.argv[1]
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
R = json.load(open(os.path.join(HERE, 'refs.json')))
sys.argv = ['analyse.py', S]
import importlib.util, io, contextlib
spec = importlib.util.spec_from_file_location('an', os.path.join(STEPS, 'analyse.py'))
an = importlib.util.module_from_spec(spec)
with contextlib.redirect_stdout(io.StringIO()):
    spec.loader.exec_module(an)
crate, is_test, kind, down, OWNER_CRATE, ss = an.crate, an.is_test, an.kind, an.down, an.OWNER_CRATE, an.ss
STORE = an.STORE
# Owners with a crate below the store (the SE2 brief: catalogue, library, discography, media, core) and above it.
LOWER = {'Core': 'cratarr-core', 'Media': 'cratarr-media', 'Catalogue': 'cratarr-catalogue', 'Served': 'cratarr-library',
         'Records': 'cratarr-discography'}
UPPER = {'Runner': 'cratarr-runner', 'Served': 'cratarr-served', 'Base': 'cratarr-base', 'Listening': 'cratarr-listening',
         'Records': 'cratarr-records', 'Playlists': 'cratarr-playlists', 'Crates': 'cratarr-crates', 'Playing': 'cratarr-playing',
         'Requests': 'cratarr-requests', 'Incoming': 'cratarr-incoming', 'Api': 'cratarr-api'}
assert all(c in down(STORE) for c in LOWER.values()), [c for c in LOWER.values() if c not in down(STORE)]
assert not any(STORE in [] or c in down(STORE) for c in UPPER.values()), [c for c in UPPER.values() if c in down(STORE)]

src = {}
def lines_of(path):
    if path not in src:
        src[path] = open(os.path.join(S, path), encoding='utf-8', errors='replace').read().split('\n')
    return src[path]

# store items: every symbol store defines, with its extent; fns get an owner below
store_defs = {sym: v for sym, v in R.items() if v['file'].startswith('crates/store/') and v.get('span')}
# references inside store files, by (path, line): which symbols
at = collections.defaultdict(list)
for sym, v in R.items():
    for path, ls in v['refs'].items():
        if path.startswith('crates/store/'):
            for ln in ls: at[path].append((ln, sym))
for p in at: at[p].sort()

WRITE = re.compile(r'\b(INSERT|UPDATE|DELETE|REPLACE|CREATE|ALTER|DROP)\b')
BUILT = re.compile(r'format!\s*\(\s*r?#*"[^"]*\b(SELECT|INSERT|UPDATE|DELETE|FROM|INTO|JOIN)\b[^"]*\{', re.S)
VARTAB = re.compile(r'(?:FROM|INTO|UPDATE|JOIN|TABLE)\s+\\?"?\{[a-z_]*\}')

def owner_of_body(body):
    owners, tables = set(), set()
    for tm in ss.KW.finditer(body):
        t = tm.group(1).lower()
        o = ss.owner_of.get(t, set())
        if o: tables.add(t)
        owners |= o
    return owners, tables

fns = {}
for sym, v in store_defs.items():
    if kind(sym) != 'fn' or v['test']: continue
    a, b = v['span']
    if is_test(v['file'], a): continue
    body = '\n'.join(lines_of(v['file'])[a:b + 1])
    owners, tables = owner_of_body(body)
    fns[sym] = dict(v=v, body=body, owners=owners, tables=tables,
                    owner='none' if not owners else next(iter(owners)) if len(owners) == 1 else 'mixed')

def enclosing_fn(path, line):
    best = None
    for sym, f in fns.items():
        if f['v']['file'] == path:
            a, b = f['v']['span']
            if a <= line <= b and (best is None or a >= fns[best]['v']['span'][0]): best = sym
    return best
_enc = {}
def enc(path, line):
    k = (path, line)
    if k not in _enc: _enc[k] = enclosing_fn(path, line)
    return _enc[k]

# Helpers follow their only owner: a no-table fn whose production users (the store fns calling it, by their owner, and the
# outside crates, by the owner whose crate each is) are all one owner takes that owner; repeated until nothing changes, as
# a helper's helper follows in turn. Users that are no owner's crate (app, server, health, ...) don't block it.
CRATE_OWNER = {c: o for o, c in list(LOWER.items()) + list(UPPER.items())}
users = {}
for sym, f in fns.items():
    us_store, us_out = set(), set()
    for path, ls in f['v']['refs'].items():
        c = crate(path)
        for ln in ls:
            if is_test(path, ln): continue
            if c == STORE:
                e = enc(path, ln)
                us_store.add(e)
            elif c in CRATE_OWNER: us_out.add(CRATE_OWNER[c])
    users[sym] = (us_store, us_out)
for f in fns.values(): f['adopted'] = False
changed = True
while changed:
    changed = False
    for sym, f in fns.items():
        if f['owner'] != 'none': continue
        us_store, us_out = users[sym]
        owners = {fns[e]['owner'] for e in us_store if e} | us_out
        if None in us_store: owners.add('none')  # used outside any fn (a static, a const): stays thin
        if len(owners) == 1 and next(iter(owners)) not in ('none', 'mixed'):
            f['owner'] = next(iter(owners)); f['adopted'] = True; changed = True
print(f'helpers that follow their only owner: {sum(f["adopted"] for f in fns.values())} of '
      f'{sum(1 for f in fns.values() if f["adopted"] or f["owner"] == "none")} no-table fns')

rows = []
for sym, f in fns.items():
    v, body = f['v'], f['body']
    desc = sym.split(' ', 4)[-1]
    m = re.search(r'impl#\[([^\]]+)\](?:\[([^\]]+)\])?', desc)
    container = 'free fn' if not m else (f'trait {m.group(2)} for {m.group(1)}' if m.group(2) else f'impl {m.group(1)}')
    head = body[:body.find('{')] if '{' in body else body
    receiver = '&mut self' if '&mut self' in head else '&self' if '&self' in head else 'self' if re.search(r'\(\s*(mut )?self\b', head) else 'none'
    is_async = 'async' if re.search(r'\basync\s+fn\b', head) else 'sync'
    vis = 'pub' if re.search(r'^\s*pub\s+(async\s+)?fn', head, re.M) else 'pub(crate)' if 'pub(crate)' in head or 'pub(super)' in head else 'private'
    access = 'none' if not f['tables'] else 'write' if WRITE.search(body) else 'read'
    sqlform = 'none' if not f['tables'] and not ss.KW.search(body) else \
        'table in a variable' if VARTAB.search(body) or re.search(r'acting_for\(\s*[a-z_]', body) else \
        'built SQL' if BUILT.search(body) else 'literal'
    conn = []
    if re.search(r'self\.(conn|db|lock|with)\w*', body): conn.append('self')
    if re.search(r'\b(conn|c|tx|db)\s*:\s*&(mut )?(rusqlite::)?(Connection|Transaction)', head): conn.append('passed')
    if re.search(r'\.transaction\(|\bTransaction\b', body): conn.append('transaction')
    if re.search(r'\.(write|read)\(\s*(move\s*)?\|', body) or re.search(r'\.(write|read)\(.*\)\s*\.await', body): conn.append('store read/write')
    conn = '+'.join(conn) or 'none'
    marks = '+'.join(x for x, p in (('acting', r'acting::<'), ('acting_for', r'acting_for\(')) if re.search(p, body)) or 'none'
    # callers
    out_callers, store_callers = collections.Counter(), collections.Counter()
    for path, ls in v['refs'].items():
        c = crate(path)
        for ln in ls:
            if is_test(path, ln): continue
            if c == STORE:
                e = enc(path, ln)
                store_callers['thin' if e is None or fns[e]['owner'] in ('none', 'mixed') else fns[e]['owner']] += 1
            elif c: out_callers[c] += 1
    O = OWNER_CRATE.get(f['owner'])
    if not out_callers: cshape = 'no outside caller'
    elif O is None: cshape = 'outside callers (no single owner)'
    elif any(c in down(O) for c in out_callers if c != O): cshape = 'a caller below the owner'
    elif set(out_callers) == {O}: cshape = "only the owner's crate"
    else: cshape = "the owner's crate and above"
    if O is None: sshape = 'n/a'
    else:
        others = {o for o in store_callers if o not in ('thin', f['owner'])}
        sshape = ('thin store calls it' if store_callers.get('thin') else '') or \
                 ('a lower owner calls it' if any(OWNER_CRATE.get(o) in down(O) for o in others) else '') or \
                 ('other owners call it' if others else '') or ('own owner only' if store_callers else 'no store caller')
    # needs: what the body refers to
    needs_store = collections.Counter(); needs_crates = collections.Counter(); named = collections.Counter()
    a, b = v['span']
    for ln, s2 in at.get(v['file'], ()):
        if ln < a or ln > b or s2 == sym: continue
        d = R.get(s2)
        if not d: continue
        c = crate(d['file'])
        if c == STORE:
            if s2 in fns: needs_store['fn:' + ('thin' if fns[s2]['owner'] in ('none', 'mixed') else fns[s2]['owner'])] += 1
            else: needs_store[kind(s2)] += 1
            nm = s2.split(' ', 4)[-1]
            named[(kind(s2), nm if s2 not in fns else 'fn:' + ('thin' if fns[s2]['owner'] in ('none', 'mixed') else fns[s2]['owner']))] += 1
        elif c: needs_crates[c] += 1
    needs_store_items = sum(n for k, n in needs_store.items() if not (k.startswith('fn:') and k[3:] == f['owner']))
    # where it can go: below the store (its body needs nothing of store but its own owner's) or above it (no store code
    # left behind calls it, no outside caller below that crate)
    lo, hi = LOWER.get(f['owner']), UPPER.get(f['owner'])
    can_down = bool(lo) and needs_store_items == 0 and not any(c in down(lo) for c in out_callers if c != lo)
    thin_callers = store_callers.get('thin', 0)
    can_up = bool(hi) and thin_callers == 0 and not any(c in down(hi) for c in out_callers if c != hi)
    dest = 'n/a' if f['owner'] in ('none', 'mixed') else 'either' if can_down and can_up else 'down' if can_down else 'up' if can_up else 'neither: seam'
    other_fn_owners = sorted({k[3:] for k in needs_store if k.startswith('fn:') and k[3:] not in ('thin', f['owner'])})
    rows.append(dict(adopted='yes' if f['adopted'] else '', symbol=desc, file=v['file'], line=v['span'][0] + 1, lines=v['span'][1] - v['span'][0] + 1,
                     container=container, receiver=receiver, sync=is_async, vis=vis,
                     owner=f['owner'], owners='|'.join(sorted(f['owners'])), tables='|'.join(sorted(f['tables'])),
                     access=access, sql=sqlform, conn=conn, marks=marks,
                     callers=cshape, outside='|'.join(f'{k.replace("cratarr-", "")}:{n}' for k, n in out_callers.most_common()),
                     store_callers=sshape, dest=dest, needs='; '.join(f'{k[1]}' for k in sorted(named) if not k[1].startswith('fn:' + f['owner'])), needs_store_items=needs_store_items, needs_thin_fns=needs_store.get('fn:thin', 0),
                     needs_other_owner_fns='|'.join(other_fn_owners), needs_crates='|'.join(sorted(c.replace('cratarr-', '') for c in needs_crates))))

with open(os.path.join(HERE, 'patterns.csv'), 'w', newline='', encoding='utf-8') as fh:
    w = csv.DictWriter(fh, fieldnames=list(rows[0])); w.writeheader(); w.writerows(rows)

def table(title, key, rs=rows, top=40):
    c = collections.Counter(); ln = collections.Counter()
    for r in rs: k = key(r); c[k] += 1; ln[k] += r['lines']
    print(f'\n{title} ({len(rs)} fns, {sum(r["lines"] for r in rs)} lines)')
    for k, n in c.most_common(top): print(f'  {n:5} {ln[k]:6}  {k}')

table('by container', lambda r: r['container'] if not r['container'].startswith('impl ') else r['container'])
owned = [r for r in rows if r['owner'] not in ('none', 'mixed')]
table('owned fns by owner', lambda r: r['owner'], owned)
table('owned: data shape (access, sql, conn, marks)', lambda r: f"{r['access']:5} | {r['sql']:19} | {r['conn']:28} | {r['marks']}", owned)
table('owned: where it can go (down below store / up above it)', lambda r: f"{r['owner']:10} | {r['dest']}", owned, 40)
table('owned: call shape (outside callers / store callers)', lambda r: f"{r['callers']:28} | {r['store_callers']}", owned)
table('owned: what the body needs beyond its own', lambda r: ('thin fns ' if r['needs_thin_fns'] else '') + (('other owners: ' + r['needs_other_owner_fns']) if r['needs_other_owner_fns'] else '') or 'nothing else of store', owned, 12)
table('owned: the script key (container, receiver, async, call shape)', lambda r: f"{r['container'][:34]:34} | {r['receiver']:9} | {r['sync']:5} | {r['callers']:28} | {r['store_callers']}", owned, 30)
none = [r for r in rows if r['owner'] == 'none']
table('no-table fns: container and call shape', lambda r: f"{r['container'][:34]:34} | {r['callers']:28} | {r['outside'] and 'outside' or 'store only'}", none, 15)
mixed = [r for r in rows if r['owner'] == 'mixed']
table('mixed fns: owner sets', lambda r: r['owners'], mixed, 20)
table('mixed fns: access and conn', lambda r: f"{r['access']:5} | {r['conn']}", mixed, 10)
