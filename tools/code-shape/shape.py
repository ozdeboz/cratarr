"""The code shape, one command (0.20, decision 0114 point 3; decision 0115): the compiler's index of one commit, the rules
beside this file (rules/), the simulation over them, and the judge's verdict. Exit 0 only when nothing is left to a hand.

  python -I tools/code-shape/shape.py check --commit <commit> --index <index.scip> [--work <folder>] [--handle-pass]
  python -I tools/code-shape/shape.py check --commit <commit> --refs <refs.json> [--work <folder>] [--handle-pass]

The index is rust-analyzer's SCIP of that commit's server (`rust-analyzer scip .` in its server folder); --refs reuses a run's
refs.json instead. Every step reads the tree the index was made of: the commit's server unpacked into the run's folder, or
--server where an index was made of a tree of its own. The run works in --work (a new folder by default, printed and kept):
each step's tables (steps/: scip_refs, unit_edges, file_edges, patterns, target, methods_check), and the mover's
tables beside the plan (steps/mover_tables: traits.tsv, trait-uses.tsv, b1b-owners.tsv, lifts.tsv, lifts-calls.tsv; and the
handle pass's handles.tsv, hubs.tsv, calls.tsv). The hubs' and the call sites' findings count only with --handle-pass
(B1b): B1a's mover reads neither table."""
import argparse
import csv
import io
import json
import os
import re
import shutil
import subprocess
import sys
import collections
import tarfile
import tempfile

TOOL = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TOOL)
from judge import Away, Cut, Move, PlanMove, Rename, Residue, Run, judge, less_code_steps, less_trait_placed, tiers_of  # noqa: E402

STEPS = os.path.join(TOOL, 'steps')
RULES = os.path.join(TOOL, 'rules')


def rows(path):
    """A rule file's rows: tab-separated, blank lines and `#` lines left out."""
    with open(path, encoding='utf-8') as f:
        return [l.rstrip('\n').split('\t') for l in f if l.strip() and not l.startswith('#')]


def table(path):
    """A generated table's rows as dicts, by its header."""
    with open(path, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def residue(path):
    """The verdicts: `method <unit> <treatment>`, `impl <unit> <treatment>`, `fields <treatment>`, `calls <treatment>`, each with an optional why."""
    out = Residue()
    for r in rows(path) if os.path.exists(path) else []:
        if r[0] == 'method':
            out.methods[r[1]] = r[2]
        elif r[0] == 'impl':
            out.impls[r[1]] = r[2]
        elif r[0] == 'fields':
            out.fields = r[1]
        elif r[0] == 'calls':
            out.calls = r[1]
        else:
            sys.exit(f'!! residue.tsv: no such verdict kind {r[0]!r}')
    return out


def simulated(w, verdicts):
    """The residue verdicts placed (steps/verdicts.py): each `with-type` method or impl in its type's crate, judged from there."""
    sys.path.insert(0, os.path.join(TOOL, 'steps'))
    from verdicts import verdict_breaks
    from judge import tiers_of
    type_crate = {r['method']: r['type placed in'] for r in table(w('methods-away.tsv'))}
    type_crate.update({r['method']: r['type placed in'] for r in table(w('illegal-impls.tsv'))})
    moved = {u: type_crate[u] for kind in (verdicts.methods, verdicts.impls) for u, t in kind.items() if t == 'with-type' and u in type_crate}
    outs, ins = collections.defaultdict(list), collections.defaultdict(list)
    for r in table(w('unit-edges.tsv')):
        outs[r['using']].append(r['used']); ins[r['used']].append(r['using'])
    placed = {r['unit']: r['crate'] for r in table(w('target-placed.tsv'))}
    tier = tiers_of(open(os.path.join(repo_root(), 'docs', 'reference', 'spec', 'server.md'), encoding='utf-8').read())
    return tuple(verdict_breaks(moved, outs, ins, placed, tier))


def handle_tables(w, refs, away, placed, line_of):
    """The handle pass's tables: handles.tsv (each crate's owner handle), hubs.tsv (the hubs it holds) and calls.tsv (its
    methods' call sites). The findings of each, apart: the check counts them by pass."""
    from mover_tables import handles, hubs, sites_of
    found, findings = handles(placed)
    rows, hub_findings = hubs(away, found)
    calls, call_findings = sites_of(refs, away, found, placed, line_of)
    with open(w('handles.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write("# Each crate's handle: the crate, its struct's unit, why.\n")
        f.writelines(f"{c}\t{u}\tS10's handle of {c}\n" for c, u in sorted(found.items()))
    with open(w('hubs.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write("# Each handle's hubs: the handle's crate, the hub's unit, the field holding it, why.\n")
        f.writelines(f"{c}\t{u}\t{field}\tits moved methods reach the hub\n" for c, u, field in rows)
    with open(w('calls.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('file\tline\tcol\tend_line\tend_col\ttext\twhy\n')
        f.writelines('\t'.join(map(str, r)) + '\n' for r in calls)
    return findings, hub_findings, call_findings


def mover_tables(w, server, handle_pass):
    """The mover's tables beside the plan (steps/mover_tables.py), written in the run's folder in the mover's formats:
    traits.tsv, b1b-owners.tsv, trait-uses.tsv (the extension traits; texts read from `server`, the tree the index was made of),
    lifts.tsv (each method becoming a free function where it is placed) and lifts-calls.tsv (each call of one). Their
    findings the check counts: the hubs' and the call sites' only in the handle pass (`handle_pass`, B1b), as B1a's
    mover reads neither table (steps/mover_tables: pass_findings)."""
    sys.path.insert(0, STEPS)
    from mover_tables import (dev_features, free_methods, gated_support, homes, lift_rows, pass_findings, promote, public_modules, public_testing, support_changes,
                              export_rules, lift_places, marked_tests, module_public, open_test_crates, private_places, promoted_in_test_crates, support_places, test_exports, test_fns, test_only_crates, test_moves, trait_uses, traits, unnamed)
    lines = {}

    def line_of(file, n):
        if file not in lines:
            path = os.path.join(server, file)
            lines[file] = open(path, encoding='utf-8', errors='replace').read().split('\n') if os.path.exists(path) else []
        return lines[file][n] if 0 <= n < len(lines[file]) else ''

    with open(w('refs.json'), encoding='utf-8') as f:
        refs = json.load(f)
    # A fn a const or static names by a field shorthand: the index records the field, not the fn (the Studio, 2026-12-22).
    from cycles import shorthand_refs
    refs = shorthand_refs(refs, line_of)
    placed = {r['unit']: r['crate'] for r in table(w('target-placed.tsv'))}
    # The owner's verdicts making a value type's method a free function where it is placed (rules/residue.tsv).
    free = frozenset(u for u, t in residue(os.path.join(RULES, 'residue.tsv')).methods.items() if t == 'free')
    away = table(w('methods-away.tsv'))
    handle_findings, hub_findings, call_findings = handle_tables(w, refs, away, placed, line_of)
    becoming_free = free_methods(refs, away, free, line_of)
    with open(w('lifts.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('unit\tcrate\twhy\n')
        f.writelines('\t'.join(r) + '\n' for r in becoming_free[0])
    lifts, lift_findings = lift_rows(refs, away, free, line_of)
    with open(w('lifts-calls.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('file\tline\tcol\tend_line\tend_col\tunit\twhy\n')
        f.writelines('\t'.join(map(str, r)) + '\n' for r in lifts)
    # The extension traits (the owner, 2026-12-17): what becomes a free function, or a finding as one, is no trait's.
    tier = tiers_of(open(os.path.join(repo_root(), 'docs', 'reference', 'spec', 'server.md'), encoding='utf-8').read())
    no_trait = frozenset(r[0] for r in becoming_free[0]) | frozenset(f.split(': ', 1)[0] for f in becoming_free[1])
    from b0 import renames_of
    crate_today = renames_of(os.path.join(RULES, 'renames.tsv'))
    rows, below = traits(away, no_trait, tier, homes(placed, crate_today), crate_today)
    with open(w('traits.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('unit\ttrait\tcrate\tfile\twhy\n')
        f.writelines('\t'.join(r) + '\n' for r in rows)
    with open(w('b1b-owners.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('unit\tcrate\ttype crate\twhy\n')
        f.writelines('\t'.join(r) + '\n' for r in below)
    # Where each test goes (the owner, 2026-12-18): the fixtures and the raw db access on the store's hubs are test support,
    # plain pub; a hub's field a trait's method reads gets an accessor, so a test may read it too.
    support = frozenset(u for u, c in placed.items()
                        if c == 'store' and re.search(r'impl#\[(Catalogue|UserData)\](db|[a-z_0-9]*_for_tests)\(\)\.$', u))
    in_trait = {r[0] for r in rows}
    accessors = {a['type unit'] + f + '.' for a in away if a['method'] in in_trait for f in a['private fields read'].split(',') if f}
    # The pub fns of the pub test-utils modules are test support already (the codebase's own pattern, the owner's rule 1).
    def lines_of(file):
        line_of(file, 0)
        return lines[file] or None

    # The test fns as the source has them: the index marks tests by file alone, and the cut refuses a test with no row.
    marked = marked_tests(refs, line_of)
    for k in refs:
        if k.endswith(').'):
            refs[k]['test'] = k in marked
    testing = public_testing(refs, line_of, lines_of)
    # A test-only crate's pub fns (cratarr-test-utils, named in dev-dependencies alone) are test support as they are.
    crates_dir = os.path.join(server, 'crates')
    manifests = {c: open(os.path.join(crates_dir, c, 'Cargo.toml'), encoding='utf-8').read()
                 for c in sorted(os.listdir(crates_dir)) if os.path.exists(os.path.join(crates_dir, c, 'Cargo.toml'))}
    test_crates = test_only_crates(manifests)
    testing = testing | frozenset(refs[k]['file'] + '#' + k.split(' ', 4)[4] for k in refs if k.endswith(').') and k.count(' ') >= 4
                                  and refs[k].get('crate') in test_crates and re.match(r'\s*pub\s', line_of(refs[k]['file'], refs[k]['line'])))
    # The private items exported for tests (the owner, 2026-12-18, by question): a forwarder each, production visibility kept.
    path = os.path.join(RULES, 'test-exports.tsv')
    exports = export_rules(path)
    modules = public_modules(refs, line_of, lines_of)
    # The private test helpers holding tests back are promoted to that support (the owner, 2026-12-18: "promote now, in B1a").
    # One depending on no crate (cratarr-test-utils) is seen from every crate: its dev-dependency closes no loop.
    open_crates = open_test_crates(manifests)
    moves, promoted = promote(lambda t: test_moves(refs, rows, placed, tier, line_of, accessors, support, t, frozenset(exports),
                                                   open_crates), refs,
                              testing, line_of, modules)
    reachable = support | testing | frozenset(r[0] for r in promoted) | frozenset(exports)

    def cargo_of(crate):
        path = os.path.join(server, 'crates', crate, 'Cargo.toml')
        return open(path, encoding='utf-8').read() if os.path.exists(path) else None

    # The cut reads test fns only, and refuses a test with no row by name: the table against the workspace's test fns.
    named_rows = test_fns(refs, moves)
    # A moves row naming a test fn sends it there: what it needs at run time no name shows (the Studio, 2026-12-22).
    from b0 import ruled_tests
    test_names = {r[0] for r in named_rows}
    with open(os.path.join(RULES, 'moves.tsv'), encoding='utf-8') as f:
        named_rows = ruled_tests(named_rows, {r[0]: (r[1], r[2]) for r in (line.rstrip('\n').split('\t') for line in f)
                                              if len(r) > 2 and r[0] in test_names})
    no_row, no_test = unnamed(refs, named_rows)
    with open(w('test-moves-unnamed.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('unit\tproblem\n')
        f.writelines(f'{u}\ta test fn with no row\n' for u in no_row)
        f.writelines(f'{u}\ta row naming no test fn\n' for u in no_test)
    print(f'test-moves: {len(named_rows)} rows, {sum(1 for k in refs if refs[k].get("test") and k.endswith(")."))} test fns; '
          f'{len(no_row)} test fns with no row, {len(no_test)} rows naming no test fn')
    lift_findings = lift_findings + [f'test-moves: a test fn with no row: {u}' for u in no_row] \
        + [f'test-moves: a row naming no test fn: {u}' for u in no_test]
    # B1a compiles on its own (the owner's phasing): each test goes with what it reaches, through its helpers, b1b ones too
    # (the owner's test rule, adopted in B1a); whole test files; test support follows (follow_stage). B0 keeps its inputs.
    from b0 import follow_stage, held_low, less_followed, test_only_files
    from up_references import today_reach
    plan_renames = {today: new for new, today in crate_today.items()}
    plan_tests = test_only_files({r['file'] for r in refs.values()}, open(w('test-mods.txt'), encoding='utf-8').read().split())
    how_of = {r[0]: (r[2], r[3]) for r in named_rows}
    held = held_low(trait_uses(refs, rows, placed, tier, how_of), named_rows, refs, {r[0]: r[2] for r in rows}, placed)
    gated = gated_support(refs, line_of)
    with open(os.path.join(RULES, 'moves.tsv'), encoding='utf-8') as f:  # the placing leaves the test-only files out
        move_rows = [line.rstrip('\n').split('\t') for line in f if line.strip() and not line.startswith('#')]
    ruled = {r[0]: r[1] for r in move_rows if r[0] in plan_tests}
    # Test support is no unit, so target never reads a row naming it: the follow stage places it by the row.
    unit_names = {r['unit'] for r in table(w('units.tsv'))}
    kept = {r[0]: (r[1], r[2]) for r in move_rows if len(r) > 2 and r[0] in testing | gated and r[0] not in unit_names}
    named_rows, _uses, plan_placed, plan_units, plan_lifts, plan_calls, plan_stuck, plan_shared = follow_stage(
        refs, named_rows, how_of, placed, tier,
        today_reach(sorted({r.get('crate', '') for r in refs.values()} - {''}), cargo_of), plan_renames, plan_tests, lines_of,
        "B1a (the owner's phasing)", 'B1a', public=modules, held=held, gated=gated, ruled=ruled, kept=kept)
    followed = {r[0]: r for r in named_rows}
    moves_after = [followed.get(r[0], r) for r in moves]
    lift_findings = lift_findings + [f'stuck: {t} reaches {", ".join(cs)}: no crate sees them all' for t, cs in plan_stuck]
    from mover_tables import lifts_building, unsplittable
    lift_findings = lift_findings + unsplittable(named_rows, refs, line_of) + lifts_building(plan_lifts, refs, line_of)
    for name, out in (('lifts.tsv', plan_lifts), ('lifts-calls.tsv', plan_calls)):
        with open(w(name), 'a', encoding='utf-8', newline='\n') as f:
            f.writelines('\t'.join(map(str, r)) + '\n' for r in out)
    with open(w('test-moves.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('test\tfile\thow\tcrate\tmethods\twhy\n')
        f.writelines('\t'.join(r) + '\n' for r in named_rows)
    # A testing place under a private module is out of other crates' reach: it goes up to the nearest pub one.
    def public(crate, segs):
        return module_public(lines_of, crate, segs)

    # A tests helper whose users land in two crates is promoted (the owner's promotion ruling; dry run 8b).
    from mover_tables import _desc as desc_of, promoted_row
    key_all = {refs[k]['file'] + '#' + desc_of(k): k for k in refs if desc_of(k)}

    def promote_rows(shared, have=frozenset()):
        return lift_places([promoted_row(u, key_all[u], t, refs, line_of, modules, ', shared by tests landing in two crates')
                            for u, _c, t in shared if u in key_all and u not in have], public)

    support_rows = lift_places(support_changes(refs, support, placed, line_of) + promoted
                               + test_exports(refs, exports, placed, line_of, modules), public)
    support_rows = support_rows + promote_rows(plan_shared, frozenset(r[0] for r in support_rows))
    plan_dev = dev_features(refs, moves_after, reachable | gated, cargo_of, test_crates, crate_today)
    with open(w('support.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('unit\tcrate\tnow\tafter\twhy\tkind\tplace\n')
        f.writelines('\t'.join(r) + '\n' for r in support_rows + plan_dev)
    # A trait whose every method keeps a caller in the hub's crate after the whole move moves nothing at any stage: its rows
    # go, and its methods stay inherent where they are (one rule, judged per stage against that stage's end state).
    from b0 import drop_idle, moved_by_dropped
    rows = less_followed(rows, plan_units, plan_lifts)
    units_full = less_followed([tuple(r.values()) for r in table(w('target-units.tsv'))], plan_units, plan_lifts) + plan_units
    rows, uses_full, units_full, home_full = drop_idle(
        rows, trait_uses(refs, rows, plan_placed, tier, {r[0]: (r[2], r[3]) for r in moves_after}), units_full)
    for name, header, out in (('traits.tsv', 'unit\ttrait\tcrate\tfile\twhy', rows),
                              ('trait-uses.tsv', 'file\tline\tcol\tend_line\tend_col\tunit\thow\twhy', uses_full),
                              ('target-units.tsv', 'unit\tfrom\tto\tlines\twhy', units_full)):
        with open(w(name), 'w', encoding='utf-8', newline='\n') as f:
            f.write(header + '\n')
            f.writelines('\t'.join(map(str, r)) + '\n' for r in out)
    lift_findings = lift_findings + moved_by_dropped(moves_after, home_full)
    from b0 import methods_away
    lift_findings = lift_findings + methods_away(units_full, plan_placed, {r[0] for r in rows},
                                                 {r['unit'] for r in table(w('lifts.tsv'))} | {r[0] for r in plan_lifts})
    # An inherent method ending in another crate than its type, with no trait and no lift to carry it (the finished plan).
    from mover_tables import ends_in, uncovered
    today = {r['file']: plan_renames.get(r['crate'], r['crate']) for r in refs.values() if r.get('crate')}
    final = ends_in(units_full, {u: c for u, c in plan_placed.items() if u not in home_full}, today)
    lift_findings = lift_findings + uncovered([(r['method'], r['type unit']) for r in table(w('method-types.tsv'))], final,
                                              frozenset(r[0] for r in rows) | frozenset(r['unit'] for r in table(w('lifts.tsv'))),
                                              units=frozenset(r['unit'] for r in table(w('units.tsv'))))
    # Two files the move lands at one path, which the mover refuses (a place row names them apart).
    from mover_tables import clashing_files
    with open(os.path.join(RULES, 'places.tsv'), encoding='utf-8') as f:
        placed_files = {r[0]: r[1] for r in (l.rstrip('\n').split('\t') for l in f if l.strip() and not l.startswith('#'))}
    lift_findings = lift_findings + clashing_files(units_full, placed_files, crate_today)
    # The crate cycles the plan closes, which cargo and the mover refuse (steps/cycles): judged where the mover leaves each
    # body, a trait's method called from below it (`in_store`) and one of a dropped trait in their hub's crate.
    from cycles import crate_cycles
    hub_of = {r['method']: plan_placed.get(r['type unit']) for r in table(w('method-types.tsv'))}
    in_hub = {r[5]: hub_of[r[5]] for r in uses_full if r[6] == 'in_store' and hub_of.get(r[5])}
    # A fn's own item goes with its fn, and two fns' may share one name in the index: a reference to one crosses no crate.
    from locals import holders
    own = holders({r['unit']: (r['file'], int(r['line']), int(r['lines'])) for r in table(w('units.tsv'))})
    # Test fns and `pub use` lines are no units, yet the mover places them: a test where test-moves sends it (B1b's with its
    # file), a tests' helper where its callers go, a re-export with its file.
    # Test-only code built with the test-utils feature where it stands: test support the plan pins, a cfg'd statement in
    # its function.
    from cycles import (code_steps, crates_of_tests, gated_statements, helper_spans, outer_edges, placed_holders, pub_use_lines,
                        support_spans, test_spans)
    unit_rows = table(w('units.tsv'))
    tests = test_spans(refs, named_rows)
    cycle_placed = plan_placed | {u: hub_of[u] for u in home_full if hub_of.get(u)}
    cycle_placed |= {t: c for t, c in crates_of_tests(named_rows, cycle_placed).items() if t in tests}
    tests |= placed_holders(refs, cycle_placed, frozenset(r['unit'] for r in unit_rows), tests)
    # Public test support stays in its file unless placed, whoever calls it: read there, never a tests' helper.
    support_at = support_spans(refs, testing | gated, cycle_placed, tests)
    tests |= {u: (f, a, b) for u, (f, a, b, _c) in support_at.items()}
    cycle_placed |= {u: c for u, (*_s, c) in support_at.items()}
    helpers = helper_spans(refs, tests, cycle_placed, frozenset(r['unit'] for r in unit_rows) | frozenset(tests))
    tests |= {h: (f, a, b) for h, (f, a, b, _c) in helpers.items()}
    cycle_placed |= {h: c for h, (*_s, c) in helpers.items()}
    unit_spans = {}
    for r in unit_rows:
        unit_spans.setdefault(r['file'], []).append((int(r['lines']), int(r['line']), r['unit']))
    for f, spans in unit_spans.items():
        for first, last in gated_statements('\n'.join(lines_of(f) or [])):
            holder = min(((n, u) for n, a, u in spans if a <= first < a + n), default=(0, None))[1]
            if holder and cycle_placed.get(holder):
                tests[f'{holder}@{first}'] = (f, first - 1, last - 1)
                cycle_placed[f'{holder}@{first}'] = cycle_placed[holder]
    pub_uses = {f: pub_use_lines('\n'.join(lines_of(f) or [])) for f in sorted({r['file'] for r in refs.values()})}
    # A code step before the move (a cut to the user's own crate) takes its references away first, and is named.
    with open(os.path.join(RULES, 'cuts.tsv'), encoding='utf-8') as f:
        cut_rows = [tuple(l.rstrip('\n').split('\t')[:4]) for l in f if l.strip() and not l.startswith('#')]
    cycle_edges, step_found = code_steps([(r['using'], r['used'], int(r['references'])) for r in table(w('unit-edges.tsv')) if r['used'] not in own]
                                    + outer_edges(refs, tests, pub_uses, cycle_placed, tier), cut_rows, cycle_placed)
    cycles = crate_cycles(cycle_edges, cycle_placed, in_hub, tier)
    with open(w('target-cycles.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('using_crate\tused_crate\tusing\tused\treferences\n')
        f.writelines(f'{a}\t{b}\t{using}\t{used}\t{n}\n' for a, b, _n, _way, pairs in cycles for using, used, n in pairs)
    lift_findings = lift_findings + [f'closes a crate cycle: {a} -> {b} ({n} references, target-cycles.tsv; back by {" > ".join(way)})'
                                     for a, b, n, way, _pairs in cycles]
    lift_findings = lift_findings + step_found
    # An in_store body stays in its hub's crate: an item it names placed above that crate is a finding of its own.
    from cycles import in_store_reaches
    lift_findings = lift_findings + in_store_reaches(
        in_hub, refs, cycle_placed | {r['unit']: r['crate'] for r in table(w('traits.tsv'))} | {r[0]: r[2] for r in units_full}, tier)
    # A pure crate (rules/pure-crates.tsv) reads only what it is handed: an item placed there using more is a finding.
    from cycles import impure_in
    with open(os.path.join(RULES, 'pure-crates.tsv'), encoding='utf-8') as f:
        pure = {c: set(may.split()) for c, may, *_w in (line.rstrip('\n').split('\t') for line in f if line.strip() and not line.startswith('#'))}
    lift_findings = lift_findings + impure_in(
        cycle_placed | {r['unit']: r['crate'] for r in table(w('traits.tsv'))} | {r[0]: r[2] for r in units_full}, refs, line_of, pure)
    # B0, one owner first (the owner, 2026-12-18, by question): only the chosen owners move, and the chosen crates are
    # renamed in place; the B0 set beside the plan's, in b0/.
    lift_findings = lift_findings + private_places(support_rows, public)
    lift_findings = lift_findings + support_places(support_rows + plan_dev)
    lift_findings = lift_findings + promoted_in_test_crates(support_rows, test_crates)
    # What the mover would refuse of the test support: an impl parted from its trait, a private helper to make public first.
    from mover_tables import tests_impl_apart, to_promote
    lift_findings = lift_findings + to_promote(support_rows) + tests_impl_apart(
        rows, {r[0] for r in units_full} | {r['unit'] for r in table(w('units.tsv'))}, refs, plan_placed, tier)
    lift_findings = lift_findings + b0_set(w, refs, placed, rows, tier, becoming_free[0], lifts, moves, support_rows,
                                           cargo_of, test_crates, lines_of, promote_rows)
    # The open steps stay in store until 0.21 (the owner, 2026-12-18): named wherever one would move, in the plan or in B0.
    from b0 import open_steps_moving
    from mover_tables import _desc
    key_of = {refs[k]['file'] + '#' + _desc(k): k for k in refs if _desc(k)}

    def text_of(u):
        k = key_of.get(u)
        return line_of(refs[k]['file'], refs[k]['line']) if k else ''
    for name in ('target-units.tsv', os.path.join('b0', 'target-units.tsv')):
        if os.path.exists(w(name)):
            lift_findings += open_steps_moving([(r['unit'], r['from'], r['to'].rstrip('^')) for r in table(w(name))], text_of)
    # The up-reference check (the owner, 2026-12-19, by question): a reference out of its item's reach after the move, per
    # stage; a staying item's is a finding (a dry run waits for none), a moving item's is the plan's own violations.
    from b0 import renames_of
    from up_references import fixture_users, lines as up_lines, today_reach, up_references
    deps = today_reach(sorted({r.get('crate', '') for r in refs.values()} - {''}), cargo_of)
    stages = [('', plan_placed, 'test-moves.tsv', plan_renames)]
    if os.path.exists(w(os.path.join('b0', 'target-units.tsv'))):
        b0_renames = {today: new for new, today in renames_of(w(os.path.join('b0', 'renames.tsv'))).items()}
        stages.append(('b0', {r['unit']: r['to'] for r in table(w(os.path.join('b0', 'target-units.tsv')))}
                       | {r['unit']: r['crate'] for r in table(w(os.path.join('b0', 'lifts.tsv')))},
                       os.path.join('b0', 'test-moves.tsv'), b0_renames))
    for stage, places, tests, renames in stages:
        homes = {r['test']: r['crate'] for r in table(w(tests)) if r['crate']}
        uses = w(os.path.join(stage, 'trait-uses.tsv'))
        forwarded = {(r['file'], int(r['line']), r['unit']) for r in (table(uses) if os.path.exists(uses) else ()) if r['how'] == 'in_store'}
        found = up_references(refs, places, tier, homes, deps, renames, forwarded)
        with open(w(os.path.join(stage, 'up-references.tsv')), 'w', encoding='utf-8', newline='\n') as f:
            f.write('file\tline\titem\tnames\tplaced\thow\n')
            f.writelines('\t'.join(map(str, r)) + '\n' for r in found)
        stays = [r for r in found if r[5] == 'stays']
        with open(w(os.path.join(stage, 'fixture-users.tsv')), 'w', encoding='utf-8', newline='\n') as f:
            f.write('unit\tcrate\tusers\n')
            f.writelines('\t'.join(map(str, r)) + '\n' for r in fixture_users(refs, places, homes, renames, stays))
        print(f'up-references{" (" + stage + ")" if stage else ""}: {len(stays)} from staying items, '
              f'{len(found) - len(stays)} from moving ones')
        lift_findings += [f'up-reference{" (" + stage + ")" if stage else ""}: {x}' for x in up_lines(stays)]
    return pass_findings(handle_pass, handle_findings, hub_findings, call_findings, lift_findings)


def b0_set(w, refs, placed, traits_rows, tier, lifts, lift_calls, moves, support_rows, cargo_of, test_crates=frozenset(),
           lines_of=lambda f: None, promote_rows=lambda shared: []):
    """B0's tables in b0/ (rules/b0.tsv; the owner, 2026-12-18, by question): target-units, traits, lifts, lifts-calls
    and renames cut to the chosen owners and renamed crates; test-moves with every test fn named, the others kept where
    they are; trait-uses on B0's places (a kept-home call below a trait: a forwarder, in_store); support cut to what
    B0's moving tests reach; b0-kinds.tsv. Its findings: a unit left behind in a file that moves."""
    from b0 import (b0_kinds, b0_place, b0_rules, b0_support, b0_tests, cut_rules, header_differs, idle_traits,
                    left_behind, methods_untraited, moved_by_dropped, renames_lines, renames_of, rows_refused,
                    follow_stage, test_only_files)
    from mover_tables import dev_features, test_fns, trait_uses
    if not os.path.exists(os.path.join(RULES, 'b0.tsv')):
        return []
    crates, renamed, why = b0_rules(os.path.join(RULES, 'b0.tsv'), renames_of(os.path.join(RULES, 'renames.tsv')))
    today = {r['unit']: r['crate'] for r in table(w('units.tsv'))} | {r['file']: r['crate'] for r in table(w('files.tsv'))}
    file_of = {r['unit']: r['file'] for r in table(w('units.tsv'))}
    place = b0_place(placed, today, crates, renamed, file_of)
    os.makedirs(w('b0'), exist_ok=True)

    def write(name, header, out):
        with open(w(os.path.join('b0', name)), 'w', encoding='utf-8', newline='\n') as f:
            f.write(header + '\n')
            f.writelines('\t'.join(map(str, r)) + '\n' for r in out)
    units = [(r['unit'], r['from'], r['to'], r['lines'], r['why']) for r in table(w('target-units.tsv'))
             if r['to'].rstrip('^') in crates and place.get(r['unit']) == r['to'].rstrip('^')]
    traits_b0 = [r for r in traits_rows if r[2] in crates]
    # A trait whose every method is called in the hub's crate moves nothing: its methods stay inherent where they are.
    idle = idle_traits(traits_b0, trait_uses(refs, traits_b0, place, tier, b0_tests(moves, crates, lambda f: place.get(f, ''), why,
                                                                                  {r[0] for r in traits_b0})[1]))
    kept_home = {r[0] for r in traits_b0 if r[1] in idle}
    traits_b0 = [r for r in traits_b0 if r[1] not in idle]
    units = [r for r in units if r[0] not in kept_home]
    place = {u: (today.get(u, c) if u in kept_home else c) for u, c in place.items()}
    lifts_b0 = [r for r in lifts if r[1].rstrip('^') in crates]
    lifted = {r[0] for r in lifts_b0}
    renames = sorted(renamed.items())
    traited = {r[0] for r in traits_b0}
    test_rows, tests = b0_tests(moves, crates, lambda f: place.get(f, ''), why, traited)
    # Test fns only, as the cut reads them: a helper the index marks a test is no test row, so it holds no file back and is no
    # staying user of the support it calls (tables 128).
    test_rows = test_fns(refs, test_rows)
    # Each test goes with what it reaches, through its helpers; whole test files; test support follows (follow_stage).
    from up_references import today_reach
    reach = today_reach(sorted({r.get('crate', '') for r in refs.values()} - {''}), cargo_of)
    test_files = test_only_files({r['file'] for r in refs.values()}, open(w('test-mods.txt'), encoding='utf-8').read().split())
    test_rows, tests, place, follow_units, follow_lifts, follow_calls, stuck, shared = follow_stage(
        refs, test_rows, tests, place, tier, reach, renamed, test_files, lines_of, why, 'B0')
    units, lifts_b0 = units + follow_units, lifts_b0 + follow_lifts
    uses = [r[:7] + (r[7].replace("a test on B1b's list, in ", 'a test kept where it is for B0, in ').replace(' for now, sees', ', sees'),)
            for r in trait_uses(refs, traits_b0, place, tier, tests)]
    write('target-units.tsv', 'unit\tfrom\tto\tlines\twhy', units)
    write('traits.tsv', 'unit\ttrait\tcrate\tfile\twhy', traits_b0)
    write('lifts.tsv', 'unit\tcrate\twhy', lifts_b0)
    write('lifts-calls.tsv', 'file\tline\tcol\tend_line\tend_col\tunit\twhy',
          [r for r in lift_calls if r[5] in lifted] + follow_calls)
    # The rules the mover reads beside the tables, cut to B0: the whole files it places, the crates it makes.
    whole = {r[0] for r in units if '#' not in r[0]}
    filled = {r[2].rstrip('^') for r in units}
    cut = {'places.tsv': (whole, 'a file B0 does not move whole'), 'new-crates.tsv': (filled, 'a crate B0 does not fill')}
    for name, (keep, _what) in cut.items():
        with open(w(os.path.join('b0', name)), 'w', encoding='utf-8', newline='\n') as f:
            f.writelines(cut_rules(os.path.join(RULES, name), keep))
    lines = renames_lines(os.path.join(RULES, 'renames.tsv'), renamed, why)
    with open(w(os.path.join('b0', 'renames.tsv')), 'w', encoding='utf-8', newline='\n') as f:
        f.writelines(lines)
    write('test-moves.tsv', 'test\tfile\thow\tcrate\tmethods\twhy', test_fns(refs, test_rows))
    write('trait-uses.tsv', 'file\tline\tcol\tend_line\tend_col\tunit\thow\twhy', uses)
    kept = b0_support(refs, [r for r in support_rows if r[5] != 'dev-dependency'], test_rows)
    kept = kept + [r for r in promote_rows(shared) if r[0] not in {k[0] for k in kept}]
    write('support.tsv', 'unit\tcrate\tnow\tafter\twhy\tkind\tplace',
          kept + dev_features(refs, test_rows, {r[0] for r in kept}, cargo_of, test_crates,
                              renames_of(os.path.join(RULES, 'renames.tsv'))))
    write('b0-kinds.tsv', 'kind\tcount\tnote', b0_kinds(units, traits_b0, lifts_b0, renames, uses))
    with open(w(os.path.join('b0', 'renames.tsv')), encoding='utf-8') as f:
        found = left_behind(file_of, place, today, renamed) + header_differs(f.readlines(), os.path.join(RULES, 'renames.tsv'))
    for name, (keep, what) in cut.items():
        with open(w(os.path.join('b0', name)), encoding='utf-8') as f:
            found += rows_refused(f.readlines(), keep, name, what)
    found += methods_untraited(test_fns(refs, test_rows), traited)
    found += moved_by_dropped([r for r in moves if r[3] in crates], kept_home)
    found += [f'stuck (b0): {t} reaches {", ".join(cs)}: no crate sees them all' for t, cs in stuck]
    print(f'b0: {len(units)} target-units rows ({sum(int(r[3]) for r in units):,} lines), {len(traits_b0)} traits, '
          f'{len(lifts_b0)} lifts, {len(renames)} renames; tests: '
          + ', '.join(f'{n} {h}' for h, n in sorted(collections.Counter(r[2] for r in test_fns(refs, test_rows)).items()))
          + f'; {sum(1 for r in uses if r[6] == "in_store")} in_store; {len(found)} left behind')
    return found


def repo_root():
    return subprocess.run(['git', 'rev-parse', '--show-toplevel'], cwd=TOOL, capture_output=True, text=True, check=True).stdout.strip()


def unpack(repo, commit, into):
    """The commit's server folder, as the index was made of it."""
    tar = subprocess.run(['git', '-C', repo, 'archive', commit, 'server'], capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(tar)) as t:
        t.extractall(into, filter='data')
    return os.path.join(into, 'server')


def step(name, *args, env):
    print(f'== {name}', flush=True)
    r = subprocess.run([sys.executable, '-I', os.path.join(STEPS, name), *args], env=env)
    if r.returncode:
        sys.exit(f'!! {name} failed ({r.returncode})')


def check(a):
    repo = repo_root()
    commit = subprocess.run(['git', '-C', repo, 'rev-parse', '--short', a.commit], capture_output=True, text=True, check=True).stdout.strip()
    work = a.work or tempfile.mkdtemp(prefix=f'code-shape-{commit}-')
    os.makedirs(work, exist_ok=True)
    print(f'work: {work}')
    server = os.path.abspath(a.server) if a.server else unpack(repo, commit, work)
    env = {**os.environ, 'CODE_SHAPE_WORK': work, 'CODE_SHAPE_SERVER': server, 'CODE_SHAPE_COMMIT': commit}
    if a.refs:
        shutil.copyfile(a.refs, os.path.join(work, 'refs.json'))
    else:
        step('scip_refs.py', a.index, server, env=env)
    for name in ('unit_edges.py', 'file_edges.py', 'patterns.py'):
        step(name, server, env=env)
    step('target.py', env=env)
    step('methods_check.py', env=env)

    w = lambda n: os.path.join(work, n)  # noqa: E731
    for n in ('renames.tsv', 'places.tsv', 'new-crates.tsv'):  # the rules the mover reads beside the plan, in one folder with it
        shutil.copyfile(os.path.join(RULES, n), w(n))
    names = {r['unit'] for r in table(w('units.tsv'))} | {r['file'] for r in table(w('files.tsv'))}
    edges = {(r['using'], r['used']) for r in table(w('unit-edges.tsv'))}
    by_pair = {}
    for r in table(w('target-violations.tsv')):
        key = (r['using_crate'], r['used_crate'])
        by_pair[key] = by_pair.get(key, 0) + int(r['references'])
    away = tuple(Away(r['method'], r['kind'], tuple(f for f in r['private fields read'].split(',') if f),
                      tuple(m for m in r['private methods called'].split(',') if m)) for r in table(w('methods-away.tsv')))
    illegal = tuple(r['method'] for r in table(w('illegal-impls.tsv')))
    across = tuple(r['unit'] for r in table(w('target-across.tsv')))
    rule = lambda n: rows(os.path.join(RULES, n)) if os.path.exists(os.path.join(RULES, n)) else []  # noqa: E731
    owners = [(r[0], r[1]) for r in rule('owner-crates.tsv')]
    owner_crate = {o: c for o, c in owners if not c.endswith('^')}
    with open(w('patterns.csv'), encoding='utf-8', newline='') as f:
        adopted = {f"{r['file']}#{r['symbol']}": owner_crate[r['owner']] for r in csv.DictReader(f)
                   if r['adopted'] == 'yes' and r['owner'] in owner_crate}
    run = Run(names=frozenset(names), edges=frozenset(edges), violations=tuple((a_, b, n) for (a_, b), n in sorted(by_pair.items())),
              away=away, illegal=illegal, across=across,
              placed={r['unit']: (r['crate'], r['why']) for r in table(w('target-placed.tsv'))}, adopted=adopted,
              inherited=tuple((r['file'], r['crate'], int(r['lines'])) for r in table(w('target-inherited.tsv'))),
              deleted_used=tuple((r['unit'], int(r['uses']), tuple(r['crates'].split(','))) for r in table(w('target-deleted-used.tsv'))),
              deleted_tested=tuple((r['unit'], int(r['uses']), tuple(r['files'].split(','))) for r in table(w('target-deleted-tested.tsv'))),
              untiered=tuple((r['crate'], int(r['lines'])) for r in table(w('target-untiered.tsv'))),
              verdict_breaks=simulated(w, residue(os.path.join(RULES, 'residue.tsv'))),
              tiers=tiers_of(open(os.path.join(repo, 'docs', 'reference', 'spec', 'server.md'), encoding='utf-8').read()))
    moves = [Move(r[0], r[1], tuple(u for u in r[3].split(',') if u) if len(r) > 3 else ()) for r in rule('moves.tsv')]
    cuts = [Cut(r[0], r[1], r[2]) for r in rule('cuts.tsv')]
    found = judge(run, moves, cuts, residue(os.path.join(RULES, 'residue.tsv')), renames=[Rename(r[0], r[1]) for r in rule('renames.tsv')],
                  plan=[PlanMove(r[0], r[1]) for r in rule('plan-moves.tsv')], owners=owners,
                  stays={r[0]: r[1] for r in rule('stays.tsv')})
    sys.path.insert(0, STEPS)
    from locals import holders, local_rows
    held_by = holders({r['unit']: (r['file'], int(r['line']), int(r['lines'])) for r in table(w('units.tsv'))})
    found += local_rows([(r['unit'],) for r in table(w('target-units.tsv'))], held_by)
    found += mover_tables(w, server, a.handle_pass)
    # A row the mover's own tables place is used: a trait's test method, test support placed by its row.
    found = less_code_steps(less_trait_placed(found, {r['unit'] for r in table(w('traits.tsv'))}
                                              | {r['unit'] for r in table(w('target-units.tsv'))}
                                              | {r['test'] for r in table(w('test-moves.tsv'))}))
    print(f'\n{commit}: {len(found)} finding{"" if len(found) == 1 else "s"}')
    for f in found:
        print('  ' + f)
    return 1 if found else 0


def splits(a):
    """`split-files`: each file the move splits, with the crates its items end in; of `files` alone, whether one is."""
    sys.path.insert(0, STEPS)
    from split_files import split_files
    def rows_of(name, *columns):
        return [tuple(r[c] for c in columns) for r in table(os.path.join(a.run, name))]
    with open(os.path.join(a.run, 'renames.tsv'), encoding='utf-8') as f:
        renames = dict(line.rstrip('\n').split('\t')[:2] for line in f if line.strip() and not line.startswith('#'))
    found = split_files(rows_of('units.tsv', 'unit', 'file', 'crate'), rows_of('target-units.tsv', 'unit', 'from', 'to'),
                        rows_of('test-moves.tsv', 'test', 'file', 'how', 'crate'), renames)
    asked = {f.removeprefix('server/') for f in a.files}
    found = {f: cs for f, cs in found.items() if not asked or f in asked}
    for f, cs in found.items():
        print(f, *cs, sep='\t')
    return 1 if asked and found else 0


def main():
    p = argparse.ArgumentParser(description='The code shape: the moves by machine, judged.')
    sub = p.add_subparsers(dest='command', required=True)
    c = sub.add_parser('check', help='simulate the rules on a commit and judge the run')
    c.add_argument('--commit', required=True)
    src = c.add_mutually_exclusive_group(required=True)
    src.add_argument('--index', help="rust-analyzer's SCIP index of the commit's server")
    src.add_argument('--refs', help="a run's refs.json, in place of the index")
    c.add_argument('--server', help='the tree the index was made of, where it is not the commit as git has it')
    c.add_argument('--work', help='the run\'s folder (a new one by default)')
    c.add_argument('--handle-pass', action='store_true',
                   help='judge the handle pass (B1b): count the hubs\' and the call sites\' findings, which B1a leaves out')
    s = sub.add_parser('split-files', help='list the files the move splits (their items end in two crates or more), from a run\'s tables')
    s.add_argument('run', help="the run's folder")
    s.add_argument('files', nargs='*', help='only these; exit 1 where one of them is split')
    a = p.parse_args()
    sys.exit(check(a) if a.command == 'check' else splits(a))


if __name__ == '__main__':
    main()
