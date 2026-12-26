"""0.20's target crate graph, simulated on units (decision 0115: tiers of peers; the store moved function by function).
Reads (beside this script):
  units.tsv, unit-edges.tsv, files.tsv  (unit_edges.py, file_edges.py: production references, from the compiler's index)
  the tiers        OWN-1's sentence in docs/reference/spec/server.md (judge.tiers_of): a crate uses only crates of a
                   lower tier; peers in one tier never use each other
  moves.tsv        prefix <tab> target crate [<tab> why]: matched against a unit's name `file#symbol` and a file's path; the
                   longest matching prefix wins
  owner-crates.tsv owner <tab> crate: where a store function goes by the owner of its tables (patterns.csv), where no move
                   rule matches it; an owner not listed (none, mixed) stays in the store
Prints each target crate's tier and lines, the target's height (longest chain), and every edge breaking the tiers with the
unit pairs it is made of (the work list). Writes target-violations.tsv and target-units.tsv (unit, from, to, lines, why).
Usage: python -I target.py [unit pairs printed per edge, default 6] [only edges into or out of this crate]"""
import csv, functools, os, sys, collections
HERE = os.environ['CODE_SHAPE_WORK']  # the run's generated files (shape.py)
STEPS = os.path.dirname(os.path.abspath(__file__))
RULES = os.path.join(os.path.dirname(STEPS), 'rules')
K = int(sys.argv[1]) if len(sys.argv) > 1 else 6
ONLY = sys.argv[2] if len(sys.argv) > 2 else None
RULE_FILES = {'moves.tsv', 'owner-crates.tsv', 'cuts.tsv', 'renames.tsv', 'replaced.tsv'}
sys.path.insert(0, os.path.dirname(STEPS))
from judge import tiers_of  # noqa: E402
sys.path.insert(0, STEPS)
from adoption import follow  # noqa: E402
from ctor import makers  # noqa: E402
from deletion import files_kept, gone, replacing, tested  # noqa: E402
from hub_data import split_hints, with_its_type  # noqa: E402
from locals import holders, namesake  # noqa: E402
from stays import kept_alone  # noqa: E402
from uses import reexport_counts  # noqa: E402
SPEC = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(STEPS))), 'docs', 'reference', 'spec', 'server.md')
def tsv(name):
    with open(os.path.join(RULES if name in RULE_FILES else HERE, name), encoding='utf-8') as f:
        return [l.rstrip('\n').split('\t') for l in f if l.strip() and not l.startswith('#')]
_tm = set(l.strip() for l in open(os.path.join(HERE, 'test-mods.txt'), encoding='utf-8')) if os.path.exists(os.path.join(HERE, 'test-mods.txt')) else set()
def _tmod(f): return f in _tm or any(f.startswith(t[:-len('mod.rs')]) for t in _tm if t.endswith('/mod.rs'))
files = {r[0]: (r[1], int(r[2])) for r in tsv('files.tsv')[1:] if not _tmod(r[0])}  # test-only modules (unit_edges.py) left out
units = {r[0]: (r[1], r[2], int(r[4])) for r in tsv('units.tsv')[1:]}
# A crate renamed in the move (renames.tsv: today's crate, its name after): what is in it today is the renamed crate's.
RN = {r[0]: r[1] for r in tsv('renames.tsv')} if os.path.exists(os.path.join(RULES, 'renames.tsv')) else {}
files = {f: (RN.get(c, c), n) for f, (c, n) in files.items()}
units = {u: (f, RN.get(c, c), n) for u, (f, c, n) in units.items()}
tier = tiers_of(open(SPEC, encoding='utf-8').read())
_m = {}
for r in tsv('moves.tsv'): _m[r[0]] = (r[0], r[1], r[2] if len(r) > 2 else '')  # a prefix given again: the last verdict wins
moves = sorted(_m.values(), key=lambda m: -len(m[0]))
oc = {r[0]: r[1] for r in tsv('owner-crates.tsv')} if os.path.exists(os.path.join(RULES, 'owner-crates.tsv')) else {}
def tier_of(c): return tier.get(c.rstrip('^'), 99)
owner, access, adopted = {}, {}, set()
for r in csv.DictReader(open(os.path.join(HERE, 'patterns.csv'), encoding='utf-8')):
    o = r['owner']
    # A function reading several owners' tables and writing none (rule 8: an owner reads those below it) is the highest one's.
    if o == 'mixed' and r['access'] == 'read' and r['owners']:
        cs = [oc.get(x) for x in r['owners'].split('|') if oc.get(x)]
        if cs and len(cs) == len(r['owners'].split('|')):
            o = 'read:' + max(cs, key=lambda c: tier_of(c))
    owner[f"{r['file']}#{r['symbol']}"] = o; access[f"{r['file']}#{r['symbol']}"] = r['access']
    if r.get('adopted') == 'yes': adopted.add(f"{r['file']}#{r['symbol']}")
def crate_now(name):
    f = name.split('#', 1)[0]
    return files[f][0] if f in files else units[name][1] if name in units else None
import re as _re
REGEX = [(_re.compile(p[3:]), c, why) for p, c, why in moves if p.startswith('re:')]
moves = [m for m in moves if not m[0].startswith('re:')]
@functools.lru_cache(maxsize=None)  # the rules' own verdict: what it reads is fixed by here, and each fixed point below asks it again
def place(name):
    last = name.split('#', 1)[1].split('/')[-1] if '#' in name else ''
    if not name.startswith(('rules/', 'crates/domain/')):
        for rx, c, why in REGEX:  # a pattern on the item's own name wins over prefixes (the upgrade steps, wherever they lie)
            if rx.search(last): return c, why
    for p, c, why in moves:
        if name == p or name.startswith(p):
            if c.startswith('~'):  # this prefix's default: a unit with its own owner verdict keeps it
                o = owner.get(name)
                if o and o.startswith('read:'): return o[5:], 'reads lower owners, writes none: the highest'
                if o in oc: return oc[o], 'owner ' + o
                return c[1:], why or 'rule ' + p
            return c, why or 'rule ' + p
    o = owner.get(name)
    if o and o.startswith('read:'): return o[5:], 'reads lower owners, writes none: the highest'
    if o in oc: return oc[o], 'owner ' + o
    return crate_now(name), ''
# Cuts: a use replaced by an interface (cuts.tsv: using prefix, used prefix, the crate holding the interface, why): the edge
# from the user goes to that crate instead, and the implementing side keeps its own edge down to it.
cuts = [r for r in tsv('cuts.tsv')] if os.path.exists(os.path.join(RULES, 'cuts.tsv')) else []
def cut_of(a, b):
    for ua, ub, via, why in cuts:
        if a.startswith(ua) and b.startswith(ub): return via
    return None
# Pull-up (crates being dissolved, DISSOLVE): a unit of one, with no rule of its own, that uses higher or peer crates follows
# them where it uses one alone and every unit using it may use that crate (a higher tier, or the crate itself); repeated to a
# fixed point. A unit using two such crates is work across owners (0115 point 4: one unit of work at the top), left and listed.
DISSOLVE = {'store', 'base'}
FIXED = {'rules', 'domain', 'core', 'app', 'api', 'server'}  # pull-up: every other crate's units without a verdict of their own
# A reference to a local item from outside its holder names a namesake, the referrer's own local (locals.namesake): no edge.
_locals = holders({r[0]: (r[1], int(r[3]), int(r[4])) for r in tsv('units.tsv')[1:]})
EDGE_ROWS = [r for r in tsv('unit-edges.tsv')[1:] if not namesake(r[0], r[1], _locals)]
EDGES = [(a, b, int(n)) for a, b, n in EDGE_ROWS]
outs, ins = collections.defaultdict(collections.Counter), collections.defaultdict(set)
for a, b, n in EDGES: outs[a][b] += n; ins[b].add(a)
ins_all = ins
pulled, across, held = {}, {}, set()
_place = place
def place(name):
    if name in pulled: return pulled[name], 'pulled up: uses ' + pulled[name] + ' alone'
    c, why = _place(name)
    if c and c.endswith('^'):  # to the top as far as its users allow: a unit used from below stays where it is
        if name in held: return crate_now(name), 'held down: used below; ' + why
        return c[:-1], why
    return c, why
HOLD = False  # 0115 point 4: a unit of work across owners goes to the top; what calls it from below follows it (pull-up), or is listed
for _ in range(30 if HOLD else 0):  # (off) hold down, to a fixed point, the `^` units a lower crate uses
    grew = False
    for u in units:
        c, why = _place(u)
        if not (c and c.endswith('^')) or u in held: continue
        t = tier.get(c[:-1], 99)
        if any(tier.get(place(w)[0], 99) < t for w in ins_all.get(u, ())): held.add(u); grew = True
    if not grew: break
for _ in range(30):
    changed = False
    for u in units:
        c, why = place(u)
        if c in FIXED or c in (None, '-'): continue
        if why and not why.startswith(('pulled', 'owner', 'reads lower')): continue  # an explicit verdict stands
        if why.startswith('owner') and access.get(u) == 'write': continue  # an owner's own write stands
        up = collections.Counter()
        for v, n in outs[u].items():
            t = cut_of(u, v) or place(v)[0]
            if t not in (None, '-', c) and tier.get(t, 99) >= tier.get(c, 99): up[t] += n
        if not up: continue
        if len(up) > 1: across[u] = dict(up); continue
        (t, _n), = up.items()
        if all(place(w)[0] in (t, '-') or tier.get(place(w)[0], 99) > tier.get(t, 99) for w in ins[u]):
            if pulled.get(u) != t: pulled[u] = t; across.pop(u, None); changed = True
        else: across[u] = {t: _n, 'callers below': 1}
    if not changed: break
# An adoption follows its users (adoption.follow; the owner, 2026-12-14): a unit placed by the owner that adopted it goes to its
# callers' crate once they all stand in one crate above; repeated to a fixed point, as callers follow too.
followed = {}
_before_follow = place
def place(name):
    if name in followed: return followed[name], 'adopted, follows its users: ' + followed[name]
    return _before_follow(name)
for _ in range(30):
    changed = False
    for u in adopted:
        if u not in units: continue
        c, why = _before_follow(u)
        if not why.startswith('owner'): continue  # a rule or a pull-up stands
        t = follow(c, [place(w)[0] for w in ins[u] if w != u], tier)
        if t != c and followed.get(u) != t: followed[u] = t; changed = True
        elif t == c and u in followed: del followed[u]; changed = True
    if not changed: break
# A method building or returning its own type stays with its type, as a method (C-CTOR, ctor.makers; the owner, 2026-12-17):
# it goes where its type goes. Its text is read from the tree the index was made of.
SERVER = os.environ.get('CODE_SHAPE_SERVER', '')
_src = {}
def _text(f, first, n):
    if f not in _src:
        p = os.path.join(SERVER, f)
        _src[f] = open(p, encoding='utf-8').read().split('\n') if SERVER and os.path.exists(p) else []
    return '\n'.join(_src[f][first - 1:first - 1 + n])
made_by = makers({r[0]: (r[1], r[2], int(r[3]), int(r[4])) for r in tsv('units.tsv')[1:]}, _text)
_before_ctor = place
def place(name):
    t = made_by.get(name)
    if t is None: return _before_ctor(name)
    c = _before_ctor(t)[0]
    if c in (None, '-'): return _before_ctor(name)  # a type deleted or replaced: its makers keep their own verdicts
    return c, 'makes its own type: it stays with it, as a method (the owner, 2026-12-17)'
# A local item (a const, a type, a helper fn in a function's body) goes where the function holding it goes: the mover holds it
# there (locals.holders).
held_by = holders({r[0]: (r[1], int(r[3]), int(r[4])) for r in tsv('units.tsv')[1:]})
_before_hold = place
def place(name):
    h = held_by.get(name)
    if h is None: return _before_hold(name)
    c, _why = place(h)
    return c, 'a local item of ' + h.split('#', 1)[-1] + ', where it goes'
# A field goes with its type (hub_data; the owner, 2026-12-18): a hub's data stays whole in B1a, its owners reading it through
# accessors. A rule sending a field apart is a data-split hint for B1b (data-split.tsv, b1b-input).
_before_fields = place
def place(name):
    return with_its_type(name, _before_fields)
with open(os.path.join(HERE, 'data-split.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('field\ttype\tcrate\tnamed\thint\n')
    for r in split_hints(sorted(units), _before_fields): w.write('\t'.join(r) + '\n')
# lines: a file's lines go with the file's own placement, less its units' lines, which go with theirs
lines = collections.Counter(); moved = collections.Counter(); rows = []
unit_lines_in = collections.Counter()
for u, (f, c, n) in units.items(): unit_lines_in[f] += n
for f, (c, n) in files.items():
    t, why = place(f); lines[t] += max(n - unit_lines_in[f], 0)
    if t != c: rows.append((f, c, t, max(n - unit_lines_in[f], 0), why))
for u, (f, c, n) in units.items():
# A local item has no row of its own: the mover takes it inside its holder's body (locals.local_rows refuses one).
    t, why = place(u); lines[t] += n
    if t != c and u not in held_by: moved[t] += n; rows.append((u, c, t, n, why))
tier['-'] = -1
missing = sorted(c for c in lines if c.rstrip('^') not in tier and lines[c] > 0)
if missing: print('!! crates without a tier:', ', '.join(missing))
with open(os.path.join(HERE, 'target-untiered.tsv'), 'w', encoding='utf-8', newline='\n') as w:  # the judge's: each a finding
    w.write('crate\tlines\n')
    for c in missing: w.write(f'{c}\t{lines[c]}\n')
E = collections.Counter(); pairs = collections.defaultdict(collections.Counter)
REPLACED = [(r[0], r[1]) for r in tsv('replaced.tsv')] if os.path.exists(os.path.join(RULES, 'replaced.tsv')) else []
deleted_used = collections.defaultdict(collections.Counter)
REEXPORTS = tsv('reexport-edges.tsv')[1:] if os.path.exists(os.path.join(HERE, 'reexport-edges.tsv')) else []
def kept_reexport(a, b):  # a re-export of a deleted item goes with it: the mover's too
    ta, tb = place(a)[0], place(b)[0]
    return ta not in (None, '-') and tb not in (None, '-') and reexport_counts(ta.rstrip('^'), tb.rstrip('^'), tier)
rewritten = [(a, b, int(n)) for a, b, n in REEXPORTS if not kept_reexport(a, b)]
with open(os.path.join(HERE, 'target-reexports-rewritten.tsv'), 'w', encoding='utf-8', newline='\n') as w:  # the mover's paths
    w.write('re-exporting\titem\tto\treferences\n')
    for a, b, n in sorted(rewritten): w.write(f'{a}\t{b}\t{place(b)[0]}\t{n}\n')
for a, b, n in EDGE_ROWS + [r for r in REEXPORTS if kept_reexport(r[0], r[1])]:
    ta, tb = place(a)[0], place(b)[0]
    via = cut_of(a, b)
    if via: tb = via
    if tb == '-' and ta not in (None, '-'):  # a deleted item code that stays still uses: what replaces it, or a finding
        r = replacing(b, REPLACED)
        if r is None: deleted_used[b][ta] += int(n); continue
        tb = r
    if ta is None or tb is None or ta == tb or '-' in (ta, tb): continue  # `-`: the item goes (its uses with it)
    E[(ta, tb)] += int(n); pairs[(ta, tb)][(a, b)] += int(n)
with open(os.path.join(HERE, 'target-deleted-used.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('unit\tuses\tcrates\n')
    for b, by in sorted(deleted_used.items()): w.write(f"{b}\t{sum(by.values())}\t{','.join(sorted(by))}\n")
with open(os.path.join(HERE, 'target-deleted-tested.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('unit\tuses\tfiles\n')
    for u, n, fs in tested(tsv('test-uses.tsv')[1:], lambda u: gone(u, lambda n: place(n)[0], units)): w.write(f"{u}\t{n}\t{','.join(fs)}\n")
out = collections.defaultdict(set)
for a, b in E: out[a].add(b)
lv, cyc = {}, []
def L(n, path=()):
    if n in path: cyc.append(path[path.index(n):] + (n,)); return 0
    if n not in lv: lv[n] = 1 + max((L(m, path + (n,)) for m in out[n]), default=-1)
    return lv[n]
for c in list(lines): L(c)
print(f'target: {len([c for c in lines if lines[c]])} crates, {sum(lines.values()):,} product lines, {len(E)} crate edges, '
      f'height {max(lv.values())}' + (f'; CYCLES: {" | ".join(" > ".join(c) for c in cyc[:3])}' if cyc else ''))
for t in sorted(set(tier.values())):
    cs = sorted((c for c in lines if tier.get(c) == t and lines[c]), key=lambda c: -lines[c])
    if cs: print(f'  tier {t}: ' + ', '.join(f'{c} {lines[c]/1000:.1f}k' + (f' (+{moved[c]/1000:.1f}k in)' if moved[c] else '') for c in cs))
bad = sorted(((a, b) for a, b in E if tier.get(a, 99) <= tier.get(b, 99)), key=lambda e: -E[e])
print(f'\n{len(bad)} edges break the tiers, {sum(E[e] for e in bad)} references:')
def short(u):
    f, _, s = u.partition('#'); f = f.split('/src/')[-1]
    return f + ('#' + s if s else '')
with open(os.path.join(HERE, 'target-violations.tsv'), 'w', encoding='utf-8') as w:
    w.write('using_crate\tused_crate\tusing\tused\treferences\n')
    for a, b in bad:
        for (ua, ub), n in pairs[(a, b)].most_common(): w.write(f'{a}\t{b}\t{ua}\t{ub}\t{n}\n')
        if ONLY and ONLY not in (a, b): continue
        print(f'  {"peer" if tier.get(a) == tier.get(b) else "UP  "} {a} -> {b}: {E[(a, b)]} ({len(pairs[(a, b)])} pairs)')
        for (ua, ub), n in pairs[(a, b)].most_common(K):
            print(f'         {n:4}  {short(ua)[:70]:70} -> {short(ub)[:75]}')
print(f'\npulled up: {len(pulled)} units, {sum(units[u][2] for u in pulled):,} lines; '
      f'left for a ruling (two owners, or a caller below): {len(across)} units, {sum(units[u][2] for u in across):,} lines')
print(f'adopted, following their users: {len(followed)} units, {sum(units[u][2] for u in followed):,} lines')
print(f're-exports pointing up or across, the mover\'s paths: {len(rewritten)} ({sum(n for *_, n in rewritten)} references; target-reexports-rewritten.tsv)')
print(f'deleted, still used by code that stays: {len(deleted_used)} units, {sum(sum(v.values()) for v in deleted_used.values()):,} uses '
      f'(target-deleted-used.tsv)')
with open(os.path.join(HERE, 'target-across.tsv'), 'w', encoding='utf-8') as w:
    w.write('unit\tcrate now\tlines\tuses\n')
    for u, d in sorted(across.items(), key=lambda kv: -units[kv[0]][2]):
        w.write(f'{u}\t{units[u][1]}\t{units[u][2]}\t' + ' '.join(f'{k}:{v}' for k, v in d.items()) + '\n')
with open(os.path.join(HERE, 'target-units.tsv'), 'w', encoding='utf-8') as w:
    w.write('unit\tfrom\tto\tlines\twhy\n')
    staying = {f for u, (f, c, _n) in units.items() if place(u)[0] == c and u not in held_by}
    for r in sorted(files_kept(rows, staying)): w.write('\t'.join(map(str, r)) + '\n')
# Every unit's and file's place and its reason (the judge's placed), and the files an owner's tier keeps only because they are
# there today (no rule, no owner verdict, no pull-up: the reason empty), each needing a verdict (rules/stays.tsv).
with open(os.path.join(HERE, 'target-placed.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('unit\tcrate\twhy\n')
    for n in sorted(set(units) | set(files)):
        c, why = place(n); w.write(f'{n}\t{c}\t{why}\n')
kept = kept_alone([(f, c, *place(u), n) for u, (f, c, n) in units.items()]
                  + [(f, c, *place(f), max(n - unit_lines_in[f], 0)) for f, (c, n) in files.items()], tier)
with open(os.path.join(HERE, 'target-inherited.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('file\tcrate\tlines\n')
    for (f, c), n in sorted(kept.items()):
        if n: w.write(f'{f}\t{c}\t{n}\n')
print(f'kept by their crate alone, on every tier: {sum(1 for n in kept.values() if n)} files, {sum(kept.values()):,} lines')
# Types whose methods all went elsewhere (listed, not judged: the owner, 2026-12-14).
import re as _re2
meth = collections.defaultdict(set)
for u in units:
    m = _re2.match(r'([^#]+)#(.*?)impl#\[`?([A-Za-z0-9_]+)', u)
    if m and not u.endswith('#'): meth[f'{m.group(1)}#{m.group(2)}{m.group(3)}#'].add(place(u)[0])
left = sorted((t, place(t)[0], cs) for t, cs in meth.items() if t in units and place(t)[0] not in cs)
with open(os.path.join(HERE, 'target-types-left.tsv'), 'w', encoding='utf-8', newline='\n') as w:
    w.write('type\tcrate\tits methods in\n')
    for t, c, cs in left: w.write(f'{t}\t{c}\t{",".join(sorted(map(str, cs)))}\n')
print(f'types whose methods all went elsewhere: {len(left)} (target-types-left.tsv)')
