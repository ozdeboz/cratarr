"""How the store crate's production lines divide by owner: each function's SQL tables looked up in owners.rs' CLAIMS (bare
names, and `file.table` names by the table alone, where every file's owner agrees). A function naming one owner's tables
goes to that owner; several owners' is `mixed`; none is `no table` (helpers, types, wiring). Lines outside any function
(types, consts, imports) go to `no table` too. Tests left out. Usage: python -I store_split.py <server> [crate-dir]"""
import os, re, sys, json, collections
S = sys.argv[1]
CRATE = sys.argv[2] if len(sys.argv) > 2 else 'store'
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
# The claims: this tree's owners.rs plus any other owners.rs given in OWNERS (os.pathsep-separated), for claims made on
# another branch. Names every file has (meta, step_receipts) and names in two files (artists, events) say nothing of a function's
# owner by their name alone, so they are left out.
SHARED = {'meta', 'step_receipts', 'artists', 'events'}
owner_of = collections.defaultdict(set)
for path in [os.path.join(S, 'crates/domain/src/owners.rs')] + [x for x in os.environ.get('OWNERS', '').split(os.pathsep) if x]:
    own = open(path, encoding='utf-8').read()
    claims_src = own[own.index('pub const CLAIMS'):]
    claims_src = claims_src[:claims_src.index('reads:')]
    for m in re.finditer(r'Owner::(\w+),\s*&\[(.*?)\]', claims_src, re.S):
        for t in re.findall(r'"([^"]+)"', m.group(2)):
            if t.split('.')[-1].lower() not in SHARED:
                owner_of[t.split('.')[-1].lower()].add(m.group(1))
KW = re.compile(r'\b(?:FROM|INTO|UPDATE(?:\s+OR\s+\w+)?|JOIN|TABLE(?: IF NOT EXISTS)?)\s+[\\"]*([A-Za-z_][A-Za-z0-9_]*)', re.I)
FN = re.compile(r'^\s*(?:pub(?:\([a-z:]+\))? )?(?:const )?(?:async )?(?:unsafe )?fn ([a-z_0-9]+)')
CUT = re.compile(r'#\[cfg\((?:any\()?test[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))? )?mod ')
lines_by = collections.Counter()
files_by = collections.defaultdict(collections.Counter)
mixed = []
root = os.path.join(S, 'crates', CRATE, 'src')
for r, _, fs in os.walk(root):
    for f in fs:
        if not f.endswith('.rs') or f.endswith('_tests.rs'):
            continue
        p = os.path.join(r, f)
        rel = os.path.relpath(p, root).replace(os.sep, '/')
        t = open(p, encoding='utf-8', errors='replace').read()
        m = CUT.search(t)
        if m:
            t = t[:m.start()]
        ls = t.split('\n')
        # function spans: from an fn line to the next fn line (good enough for attribution)
        starts = [i for i, l in enumerate(ls) if FN.match(l)]
        spans = [(0, starts[0] if starts else len(ls), None)]
        for k, s0 in enumerate(starts):
            spans.append((s0, starts[k + 1] if k + 1 < len(starts) else len(ls), FN.match(ls[s0]).group(1)))
        for a, b, name in spans:
            body = '\n'.join(ls[a:b])
            owners = set()
            for tm in KW.finditer(body):
                owners |= owner_of.get(tm.group(1).lower(), set())
            n = b - a
            if name is None or not owners:
                key = 'no table'
            elif len(owners) == 1:
                key = next(iter(owners))
            else:
                key = 'mixed'
                mixed.append((rel, name, sorted(owners), n))
            lines_by[key] += n
            files_by[key][rel] += n
total = sum(lines_by.values())
print(f'{CRATE}: {total} production lines (tests left out)')
for k, v in lines_by.most_common():
    top = ', '.join(f'{f} {n}' for f, n in files_by[k].most_common(3))
    print(f'  {k:12} {v:6}  {100 * v / total:4.1f}%   e.g. {top}')
print(f'mixed functions: {len(mixed)}; the largest:')
for rel, name, ow, n in sorted(mixed, key=lambda x: -x[3])[:12]:
    print(f'  {n:5}  {rel} {name}: {" ".join(ow)}')
json.dump({'lines': lines_by, 'mixed': mixed}, open(os.path.join(HERE, f'split-{CRATE}.json'), 'w'), indent=1)
