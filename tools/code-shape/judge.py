"""The code shape's verdict on one run (0.20, decision 0114 point 3: the moves by machine, nothing edited by hand). Pure: it
reads only what it is handed, the chain's results and the rules, and names every finding. The run passes when there are none.

Findings:
- a reference breaking the tiers (target.py's violations): an edge the moves leave pointing up or across;
- a target crate OWN-1's tiers name nowhere (target.py's untiered), which no tier check could judge;
- a reference a residue verdict's placing breaks (a `with-type` method or impl judged from its type's crate);
- a unit left for a ruling (target.py's across: two owners' data, or a caller below its owner), placed by no rule;
- a method placed away from its type with no verdict of its own (methods_check.py's `other`), and the private fields the
  hubs' methods read with no decision (one rule for all of them);
- a trait impl placed in neither the trait's crate nor the type's, with no verdict;
- a rule that matches nothing: a move whose prefix or pattern names no unit or file, a move given twice (the later wins, so the
  earlier is dead), a cut no reference crosses, a verdict naming no method or impl the run found;
- a port no longer needed: a cut through base (0115 point 6, bridging a call that points up or across) every reference of
  which points down (or stays in one crate) once both ends are placed, so the rulings since it was written left no seam to
  build. An end deleted, an end no rule places, or a crate on no tier keeps it needed; so does every other cut (a notice,
  a hook, a host, a code step), a ruling on how owners meet and not only on which way a call points.

What a placement's meaning needs (the owner, 2026-12-14, by question, after `incoming` was found holding 0092's runs, the Library
page, the analyses and records' work only because they were in its crate today):
- a crate renamed (rules/renames.tsv) that names no crate today, or is given twice;
- a move the plan names (rules/plan-moves.tsv) the rules do not make;
- a move made for named users (moves.tsv's fourth column) whose users in the target are others;
- a helper that took its only caller's owner (patterns' adoption) with no user left in that owner's crate in the target;
- an owner standing for a caller (rules/owner-crates.tsv naming api, server, or app for anything but the mixed);
- a file of an owner's tier staying in its crate only because it is there today, with no verdict (rules/stays.tsv)."""
import re
from dataclasses import dataclass, field


@dataclass(frozen=True)
class Move:
    """A move rule (rules/moves.tsv): a unit or file prefix, or `re:` and a pattern on an item's own name, to a crate; `users`,
    where its reason is who uses it, the crates whose use it is placed for."""
    key: str
    crate: str
    users: tuple = ()


@dataclass(frozen=True)
class Rename:
    """A crate renamed (rules/renames.tsv): today's crate, its name after the move."""
    old: str
    new: str


@dataclass(frozen=True)
class PlanMove:
    """A move the plan names (rules/plan-moves.tsv): what lies under `key` is placed in `crate`."""
    key: str
    crate: str


@dataclass(frozen=True)
class Cut:
    """A cut (rules/cuts.tsv): references from units under `using` to units under `used` go through an interface in `via`."""
    using: str
    used: str
    via: str


@dataclass(frozen=True)
class Away:
    """A method placed away from its type (methods-away.tsv): its unit, its kind (lift, hub, other), its private fields read,
    the private methods of its type it calls."""
    method: str
    kind: str
    private_fields: tuple = ()
    private_methods: tuple = ()


@dataclass
class Residue:
    """The verdicts (rules/residue.tsv): each `other` method's treatment, why an illegal impl waits (the finding stays: the
    mover reads no verdict), and the one decision for
    the hubs' private field reads (empty while undecided)."""
    methods: dict = field(default_factory=dict)
    impls: dict = field(default_factory=dict)
    fields: str = ''
    calls: str = ''


@dataclass
class Run:
    """What the chain made of one index: the units and files, the references between units, the target's violations, the
    methods away, the illegal impls and the units left for a ruling."""
    names: frozenset
    edges: frozenset
    violations: tuple
    away: tuple
    illegal: tuple
    across: tuple = ()
    placed: dict = field(default_factory=dict)
    adopted: dict = field(default_factory=dict)
    inherited: tuple = ()
    deleted_used: tuple = ()  # (unit, uses, using crates): a deleted item code that stays still uses, nothing replacing it
    deleted_tested: tuple = ()  # (unit, uses, test files): a deleted item that tests staying still use (steps/deletion.tested)
    untiered: tuple = ()  # (crate, lines): a target crate OWN-1's tiers name nowhere
    verdict_breaks: tuple = ()  # (from crate, to crate, unit, other): a reference a residue verdict's placing breaks
    tiers: dict = field(default_factory=dict)  # OWN-1's tiers (tiers_of): crate to tier, 0 the lowest


def tiers_of(spec: str) -> dict:
    """OWN-1's tiers from the server's spec (one home, as crate_edges.rs reads them): each crate to its tier, 0 the lowest.
    The sentence "... stands on one of <n> tiers: a and b; c; .... A crate uses only lower tiers."; any other shape, or an
    empty tier or name, is an error naming it, so a sentence the tool cannot read never passes as no tiers."""
    flat = re.sub(r'\s+', ' ', spec)
    m = re.search(r'stands on one of \w+ tiers: (.*?)\. A crate uses only lower tiers', flat)
    if not m:
        raise ValueError("OWN-1's tiers: no sentence 'stands on one of ... tiers: ... A crate uses only lower tiers'")
    tiers = {}
    for i, part in enumerate(m.group(1).split(';')):
        names = [n.strip() for n in re.split(r',|\band\b', part)]
        if not part.strip() or any(not n for n in names):
            raise ValueError(f"OWN-1's tiers: tier {i} unreadable: {part.strip()!r}")
        for n in names:
            tiers[n] = i
    return tiers


def points_down(run: Run, using: str, used: str) -> bool:
    """Whether a reference needs no seam once placed: both ends placed, in one crate or the used one on a lower tier. An end
    deleted ('-') is a code step still to make (its users change, as Serve's dissolving into the top), an end no rule placed
    or a crate on no tier is not known to point down: each keeps the cut needed."""
    a, b = run.placed.get(using, (None, ''))[0], run.placed.get(used, (None, ''))[0]
    if a is None or b is None or '-' in (a, b):
        return False
    a, b = a.rstrip('^'), b.rstrip('^')
    return a == b or (a in run.tiers and b in run.tiers and run.tiers[b] < run.tiers[a])


def own_name(name: str) -> str:
    """An item's own name, as a pattern move reads it: the last segment of its symbol (none for a file)."""
    return name.split('#', 1)[1].split('/')[-1] if '#' in name else ''


def matches(move: Move, names) -> bool:
    """Whether a move names any unit or file: a pattern on an item's own name (the pure core's items aside, as target.py
    places them), else a prefix of the unit's name or the file's path."""
    if move.key.startswith('re:'):
        rx = re.compile(move.key[3:])
        return any(rx.search(own_name(n)) for n in names if not n.startswith(('rules/', 'crates/domain/')))
    return any(n == move.key or n.startswith(move.key) for n in names)


def judge(run: Run, moves: list, cuts: list, residue: Residue, renames=(), plan=(), owners=(), stays=None) -> list:
    """Every finding, sorted; none where the shape holds."""
    found = [f'breaks the tiers: {a} -> {b} ({n} references)' for a, b, n in run.violations]
    found += [f'no tier: {c} ({n:,} lines; OWN-1 names it on no tier)' for c, n in run.untiered]
    found += [f'breaks the tiers by its verdict: {a} -> {b} ({u} uses {v})' for a, b, u, v in run.verdict_breaks]
    found += [f'left for a ruling: {u}' for u in run.across]
    seen = set()
    for m in moves:
        if m.key in seen:
            found.append(f'given twice: move {m.key} (the later wins)')
            continue
        seen.add(m.key)
        if not matches(m, run.names):
            found.append(f'matches nothing: move {m.key}')
    for c in cuts:
        crossing = [(a, b) for a, b in run.edges if a.startswith(c.using) and b.startswith(c.used)]
        if not crossing:
            found.append(f'matches nothing: cut {c.using} -> {c.used}')
        elif c.via == 'base' and run.tiers and all(points_down(run, a, b) for a, b in crossing):
            found.append(f'not needed: cut {c.using} -> {c.used} (every reference it matches points down once placed)')
    away = {a.method for a in run.away}
    # A method with no unit of its own (under a test cfg) goes with its type in the mover's cut: no verdict to ask.
    found += [f'no verdict: method {a.method}' for a in run.away
              if a.kind == 'other' and a.method in run.names and not residue.methods.get(a.method)]
    found += [f'an impl Rust refuses where it is placed: {i} (a row with its type or its trait, or a code step first)' for i in run.illegal]
    reading = sum(1 for a in run.away if a.private_fields)  # every kind: a lift or a method of its own verdict reads across too
    if reading and not residue.fields:
        many = reading != 1
        found.append(f'no verdict: the private fields {reading} method{"s" if many else ""} read{"" if many else "s"} (one decision for all)')
    calling = sum(1 for a in run.away if a.private_methods)
    if calling and not residue.calls:
        many = calling != 1
        found.append(f'no verdict: the private methods {calling} method{"s" if many else ""} call{"" if many else "s"} (one decision for all)')
    found += [f'matches nothing: verdict for {m}' for m in residue.methods if m not in away]
    found += [f'matches nothing: verdict for {i}' for i in residue.impls if i not in set(run.illegal)]
    found += meaning(run, moves, renames, plan, owners, stays)
    return sorted(found)


def less_trait_placed(found: list, methods) -> list:
    """The findings without the moves that place a trait's method (`methods`: the units of traits.tsv's rows): one of a
    test-only impl is no unit, but its trait's row reads the rule."""
    held = {f'matches nothing: move {m}' for m in methods}
    return [f for f in found if f not in held]


def under(key: str, names) -> list:
    """The units and files a prefix names."""
    return [n for n in names if n == key or n.startswith(key)]


def meaning(run: Run, moves, renames, plan, owners, stays) -> list:
    """The findings of a placement's meaning (the module's second list)."""
    found, olds = [], []
    for r in renames:
        if r.old in olds:
            found.append(f'given twice: rename {r.old} (the later wins)')
            continue
        olds.append(r.old)
        if not any(n.startswith(f'crates/{r.old}/') for n in run.names):
            found.append(f'matches nothing: rename {r.old}')
    crate = lambda u: run.placed.get(u, (None, ''))[0]  # noqa: E731
    for p in plan:
        units = under(p.key, run.placed)
        if not units:
            found.append(f'matches nothing: plan move {p.key}')
        elif off := [u for u in units if crate(u) != p.crate]:
            found.append(f'not made: plan move {p.key} -> {p.crate} ({len(off)} of {len(units)} elsewhere)')
    callers = {}
    for a, b in run.edges:
        callers.setdefault(b, set()).add(a)
    users_of = lambda units: {crate(a) for u in units for a in callers.get(u, ()) if crate(a)}  # noqa: E731
    for m in moves:
        if not m.users or m.key.startswith('re:'):
            continue
        mine = [u for u in under(m.key, run.placed) if crate(u) == m.crate]
        users = users_of(mine) - {m.crate}
        if users - set(m.users):
            found.append(f"reason no longer holds: move {m.key} -> {m.crate} is for {', '.join(m.users)}'s use; "
                         f"used by {', '.join(sorted(users))}")
    for u, owner_crate in run.adopted.items():  # a helper below several users stays below them all (steps/adoption.py);
        users = users_of([u])                    # one a rule placed is judged by its rule's reason
        if crate(u) == owner_crate and run.placed.get(u, (None, ''))[1].startswith('owner') and owner_crate not in users and len(users) < 2:
            found.append(f'adopted with no user left: {u} in {owner_crate}')
    gone = sorted((m.key for m in moves if m.crate == '-' and not m.key.startswith('re:')), key=len, reverse=True)
    def by_rule(rows):  # by the rule that deletes it, so one rule is one finding
        used = {}
        for u, n, users in rows:
            key = next((k for k in gone if u == k or u.startswith(k)), u)
            was = used.get(key, (0, set()))
            used[key] = (was[0] + n, was[1] | set(users))
        return sorted(used.items())
    found += [f"deleted, still used: {k} ({n} uses from {', '.join(sorted(cs))}; say what replaces it)" for k, (n, cs) in by_rule(run.deleted_used)]
    found += [f"deleted, still used by tests: {k} ({n} uses in {', '.join(sorted(fs))}; the move would delete those tests with it)"
              for k, (n, fs) in by_rule(run.deleted_tested)]
    for owner, c in owners:
        if c.rstrip('^') in ('api', 'server') or (c.rstrip('^') == 'app' and owner != 'mixed'):
            found.append(f'an owner by its caller: {owner} -> {c}')
    if stays is not None:
        left = {(f, c) for f, c, _n in run.inherited}
        found += [f'no verdict: {f} stays in {c} by its crate today ({n} lines)' for f, c, n in run.inherited if stays.get(f) != c]
        found += [f'matches nothing: stays {f}' for f, c in stays.items() if (f, c) not in left]
    return found


def less_code_steps(found: list) -> list:
    """The findings without a code step's cut said to match nothing: its references are test code's (the cycle check's
    edges, not the units'), and the step's own finding names it."""
    steps = {m.group(1) for m in (re.match(r'a code step before the move: (.*?) \(\d+ references?\): ', f) for f in found) if m}
    return [f for f in found if not (f.startswith('matches nothing: cut ') and f[len('matches nothing: cut '):] in steps)]
