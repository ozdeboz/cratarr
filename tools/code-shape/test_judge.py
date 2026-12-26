"""The judge's vectors: each finding it must name, and a run it must pass. Run: python -I tools/code-shape/test_judge.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from judge import Away, Cut, Move, PlanMove, Rename, Residue, Run, judge, less_code_steps, less_trait_placed, tiers_of  # noqa: E402

NAMES = frozenset({
    'crates/store/src/a.rs',
    'crates/store/src/a.rs#Hub#',
    'crates/store/src/a.rs#impl#[Hub]read_rows().',
    'crates/store/src/a.rs#impl#[Hub]odd_one().',
    'crates/base/src/ports.rs#impl#[Disk][Files]trash().',
    'crates/media/src/step_017.rs#run_step_017().',
})
EDGES = frozenset({('crates/store/src/a.rs#impl#[Hub]read_rows().', 'crates/store/src/a.rs#Hub#')})
AWAY = (
    Away('crates/store/src/a.rs#impl#[Hub]read_rows().', 'hub', ('rows',)),
    Away('crates/store/src/a.rs#impl#[Hub]odd_one().', 'other'),
)
ILLEGAL = ('crates/base/src/ports.rs#impl#[Disk][Files]trash().',)
MOVES = [Move('crates/store/src/a.rs#impl#[Hub]', 'discography'), Move('re:^run_step_\\d+', '-')]
CUTS = [Cut('crates/store/src/a.rs#impl#[Hub]read_rows', 'crates/store/src/a.rs#Hub#', 'core')]
DECIDED = Residue(
    methods={'crates/store/src/a.rs#impl#[Hub]odd_one().': 'free function at the top'},
    fields='the handle reads them through accessors of its own crate',
    calls='the connections through the handles, the rest widened',
)


def run(violations=(), away=AWAY, illegal=(), across=(), names=NAMES, edges=EDGES, placed=None, adopted=None, inherited=(),
        deleted_used=(), deleted_tested=(), untiered=(), tiers=None):
    r = Run(names=names, edges=edges, violations=tuple(violations), away=tuple(away), illegal=tuple(illegal), across=tuple(across),
            placed=placed or {}, adopted=adopted or {}, inherited=tuple(inherited), deleted_used=tuple(deleted_used), deleted_tested=tuple(deleted_tested),
            untiered=tuple(untiered))
    r.tiers = tiers or {}
    return r


# A helper and its two callers, as the target places them (unit -> (crate, why)): the helper was placed for Incoming's use.
HELPER = 'crates/requests/src/app/matching.rs#app/matching/fixes().'
CALLERS = ('crates/incoming/src/app/fixes.rs#app/fixes/of_album().', 'crates/incoming/src/app/fix_plans.rs#app/fix_plans/proposal().')
USED = NAMES | {HELPER, *CALLERS}
USES = EDGES | {(c, HELPER) for c in CALLERS}
MATCHING = Move('crates/requests/src/app/matching.rs', 'incoming', ('incoming',))


def placed(helper='incoming', callers=('health', 'app'), why='rule crates/requests/src/app/matching.rs'):
    return {HELPER: (helper, why), CALLERS[0]: (callers[0], 'rule'), CALLERS[1]: (callers[1], 'rule')}


class Judge(unittest.TestCase):
    def test_a_decided_run_with_no_violation_passes(self):
        self.assertEqual(judge(run(), MOVES, CUTS, DECIDED), [])

    def test_a_code_steps_cut_on_test_code_matches(self):
        """A code step's cut on test code matches no unit's edge, but the cycle check's: its own finding stands for it."""
        found = ['a code step before the move: s.rs#f(). -> crates/c/ (2 references): split', 'matches nothing: cut s.rs#f(). -> crates/c/',
                 'matches nothing: cut s.rs#g(). -> crates/c/']
        self.assertEqual(less_code_steps(found), [found[0], found[2]])

    def test_a_move_placing_a_traits_test_method_is_used(self):
        """A method of a test-only impl is no unit, but its trait's row reads the rule: the move that places it is used."""
        found = ['matches nothing: move crates/a.rs#impl#[Hub]read_for_tests().', 'matches nothing: move crates/gone/', 'no tier: x']
        self.assertEqual(less_trait_placed(found, {'crates/a.rs#impl#[Hub]read_for_tests().'}), found[1:])
        self.assertEqual(less_trait_placed(found, set()), found)

    def test_a_reference_breaking_the_tiers_is_named(self):
        found = judge(run(violations=[('records', 'requests', 3)]), MOVES, CUTS, DECIDED)
        self.assertEqual(found, ['breaks the tiers: records -> requests (3 references)'])

    def test_a_unit_left_for_a_ruling_is_named(self):
        found = judge(run(across=['crates/store/src/a.rs#mixed_rows().']), MOVES, CUTS, DECIDED)
        self.assertEqual(found, ['left for a ruling: crates/store/src/a.rs#mixed_rows().'])

    def test_a_method_away_from_its_type_with_no_verdict_is_named(self):
        found = judge(run(), MOVES, CUTS, Residue(impls=DECIDED.impls, fields=DECIDED.fields))
        self.assertEqual(found, ['no verdict: method crates/store/src/a.rs#impl#[Hub]odd_one().'])

    def test_a_method_with_no_unit_of_its_own_asks_no_verdict(self):
        """A method under a test cfg is no unit: the mover's cut takes its impl where its self type goes, so it is never
        away from its type and no verdict is asked (dry run on 95a0ab328: CopiedBy's on_disk)."""
        gated = Away('crates/gate/src/ports.rs#ports/impl#[`CopiedBy<C>`]on_disk().', 'other')
        self.assertEqual(judge(run(away=AWAY + (gated,)), MOVES, CUTS, DECIDED), [])

    def test_the_hubs_private_field_reads_need_their_one_decision(self):
        found = judge(run(), MOVES, CUTS, Residue(methods=DECIDED.methods, impls=DECIDED.impls))
        self.assertEqual(found, ['no verdict: the private fields 1 method reads (one decision for all)'])

    def test_a_trait_impl_placed_where_rust_forbids_it_is_named_whatever_its_verdict(self):
        """The mover refuses an impl in neither its type's crate nor its trait's, and reads no verdict: one said to stay with
        its type, or to wait for a code step, still needs its row or its step (the six of 2026-12-21)."""
        said = ['an impl Rust refuses where it is placed: crates/base/src/ports.rs#impl#[Disk][Files]trash(). (a row with its '
                'type or its trait, or a code step first)']
        for verdict in ('with-type', 'code-step'):
            residue = Residue(methods=DECIDED.methods, impls={ILLEGAL[0]: verdict}, fields=DECIDED.fields, calls=DECIDED.calls)
            self.assertEqual(judge(run(illegal=ILLEGAL), MOVES, CUTS, residue), said)

    def test_a_move_matching_nothing_is_named(self):
        found = judge(run(), MOVES + [Move('crates/gone/src/', 'records'), Move('re:^never_\\w+', 'app')], CUTS, DECIDED)
        self.assertEqual(found, ['matches nothing: move crates/gone/src/', 'matches nothing: move re:^never_\\w+'])

    def test_a_move_given_twice_is_named(self):
        found = judge(run(), MOVES + [Move('crates/store/src/a.rs#impl#[Hub]', 'catalogue')], CUTS, DECIDED)
        self.assertEqual(found, ['given twice: move crates/store/src/a.rs#impl#[Hub] (the later wins)'])

    def test_a_cut_no_reference_crosses_is_named(self):
        found = judge(run(), MOVES, CUTS + [Cut('crates/store/src/a.rs#impl#[Hub]odd', 'crates/base/', 'core')], DECIDED)
        self.assertEqual(found, ['matches nothing: cut crates/store/src/a.rs#impl#[Hub]odd -> crates/base/'])

    def test_a_port_whose_references_all_point_down_once_placed_is_named(self):
        # A port in base (0115 point 6) bridges a call that points up or across. The rulings since it was written can place its
        # ends so that no reference it matches still does: the port is then no seam to build, and a row kept would send a batch
        # after nothing.
        port = [Cut(CUTS[0].using, CUTS[0].used, 'base')]
        down = {CUTS[0].using + '().': ('discography', 'rule'), CUTS[0].used: ('core', 'rule')}
        found = judge(run(placed=down, tiers={'core': 2, 'discography': 5}), MOVES, port, DECIDED)
        self.assertEqual(found, ['not needed: cut crates/store/src/a.rs#impl#[Hub]read_rows -> crates/store/src/a.rs#Hub# '
                                 '(every reference it matches points down once placed)'])
        same = {CUTS[0].using + '().': ('core', 'rule'), CUTS[0].used: ('core', 'rule')}
        self.assertEqual(judge(run(placed=same, tiers={'core': 2}), MOVES, port, DECIDED), found, 'both ends in one crate')

    def test_a_port_still_up_or_across_unplaced_or_deleted_and_every_other_cut_stay_needed(self):
        port = [Cut(CUTS[0].using, CUTS[0].used, 'base')]
        tiers = {'core': 2, 'discography': 5, 'records': 6}
        up = {CUTS[0].using + '().': ('discography', 'rule'), CUTS[0].used: ('records', 'rule')}
        self.assertEqual(judge(run(placed=up, tiers=tiers), MOVES, port, DECIDED), [])
        self.assertEqual(judge(run(placed={}, tiers=tiers), MOVES, port, DECIDED), [], 'an end no rule placed')
        gone = {CUTS[0].using + '().': ('discography', 'rule'), CUTS[0].used: ('-', 'rule')}
        self.assertEqual(judge(run(placed=gone, tiers=tiers), MOVES, port, DECIDED), [], 'a deleted end: a code step')
        # A notice through core, a hook, a host or a code step is a ruling on how owners meet (0115), not only on which way a
        # call points: placement alone never makes one needless.
        down = {CUTS[0].using + '().': ('discography', 'rule'), CUTS[0].used: ('core', 'rule')}
        self.assertEqual(judge(run(placed=down, tiers=tiers), MOVES, CUTS, DECIDED), [], 'a notice through core')

    def test_a_verdict_naming_nothing_the_run_found_is_named(self):
        extra = Residue(methods={**DECIDED.methods, 'crates/x.rs#impl#[Y]z().': 'stays'}, impls=DECIDED.impls, fields=DECIDED.fields)
        self.assertEqual(judge(run(), MOVES, CUTS, extra), ['matches nothing: verdict for crates/x.rs#impl#[Y]z().'])


class Meaning(unittest.TestCase):
    """What a placement's meaning needs: each rule still true of the target, and no file of an owner's tier left where it is
    only because it is there today (the owner, 2026-12-14)."""

    def test_a_rename_naming_no_crate_today_is_named(self):
        found = judge(run(), MOVES, CUTS, DECIDED, renames=[Rename('store', 'tables'), Rename('gone', 'kept')])
        self.assertEqual(found, ['matches nothing: rename gone'])

    def test_a_rename_given_twice_is_named(self):
        found = judge(run(), MOVES, CUTS, DECIDED, renames=[Rename('store', 'tables'), Rename('store', 'rows')])
        self.assertEqual(found, ['given twice: rename store (the later wins)'])

    def test_a_plan_move_the_rules_do_not_make_is_named(self):
        where = {'crates/store/src/a.rs#Hub#': ('store', ''), 'crates/store/src/a.rs#impl#[Hub]read_rows().': ('discography', 'rule')}
        made, missed, gone = (PlanMove('crates/store/src/a.rs#impl#[Hub]read_rows', 'discography'),
                              PlanMove('crates/store/src/a.rs#Hub#', 'discography'), PlanMove('crates/gone/', 'records'))
        found = judge(run(placed=where), MOVES, CUTS, DECIDED, plan=[made, missed, gone])
        self.assertEqual(found, ['matches nothing: plan move crates/gone/',
                                 'not made: plan move crates/store/src/a.rs#Hub# -> discography (1 of 1 elsewhere)'])

    def test_a_move_for_named_users_whose_users_are_now_others_is_named(self):
        found = judge(run(names=USED, edges=USES, placed=placed()), MOVES + [MATCHING], CUTS, DECIDED)
        self.assertEqual(found, ["reason no longer holds: move crates/requests/src/app/matching.rs -> incoming is for incoming's use; "
                                 'used by app, health'])
        still = judge(run(names=USED, edges=USES, placed=placed(callers=('incoming', 'incoming'))), MOVES + [MATCHING], CUTS, DECIDED)
        self.assertEqual(still, [])

    def test_a_helper_adopted_with_no_user_left_in_its_owner_is_named(self):
        where = placed(helper='discography', callers=('app', 'app'), why='owner Records')
        found = judge(run(names=USED, edges=USES, placed=where, adopted={HELPER: 'discography'}), MOVES, CUTS, DECIDED)
        self.assertEqual(found, [f'adopted with no user left: {HELPER} in discography'])
        kept = placed(helper='discography', callers=('discography', 'app'), why='owner Records')
        self.assertEqual(judge(run(names=USED, edges=USES, placed=kept, adopted={HELPER: 'discography'}), MOVES, CUTS, DECIDED), [])

    def test_a_helper_adopted_and_used_from_several_crates_is_not_named(self):
        two = {HELPER: ('discography', ''), 'crates/records/src/a.rs#a/one().': ('records', ''),
               'crates/search/src/b.rs#b/two().': ('search', '')}
        edges = EDGES | {('crates/records/src/a.rs#a/one().', HELPER), ('crates/search/src/b.rs#b/two().', HELPER)}
        found = judge(run(names=USED, edges=edges, placed=two, adopted={HELPER: 'discography'}), MOVES, CUTS, DECIDED)
        self.assertEqual(found, [], 'a helper below several users stays below them all')

    def test_a_helper_placed_by_a_rule_is_judged_by_its_rule_not_as_an_adoption(self):
        ruled = {HELPER: ('discography', 'the labels\' data is Records\''), **{c: ('app', '') for c in CALLERS}}
        found = judge(run(names=USED, edges=USES, placed=ruled, adopted={HELPER: 'discography'}), MOVES, CUTS, DECIDED)
        self.assertEqual(found, [])

    def test_a_deleted_item_still_used_by_code_that_stays_is_named(self):
        gone = MOVES + [Move('crates/store/src/a.rs#Hub#', '-')]
        used = (('crates/store/src/a.rs#Hub#', 12, ('api', 'app')),)
        self.assertEqual(judge(run(deleted_used=used), gone, CUTS, DECIDED),
                         ['deleted, still used: crates/store/src/a.rs#Hub# (12 uses from api, app; say what replaces it)'])
        self.assertEqual(judge(run(), gone, CUTS, DECIDED), [])

    def test_a_deleted_item_tests_still_use_is_named(self):
        gone = MOVES + [Move('crates/store/src/a.rs#Hub#', '-')]
        used = (('crates/store/src/a.rs#Hub#', 3, ('crates/app/src/t.rs', 'tests/e2e.rs')),)
        self.assertEqual(judge(run(deleted_tested=used), gone, CUTS, DECIDED),
                         ['deleted, still used by tests: crates/store/src/a.rs#Hub# (3 uses in crates/app/src/t.rs, tests/e2e.rs; '
                          'the move would delete those tests with it)'])

    def test_private_fields_read_by_a_method_of_any_kind_wait_for_the_one_decision(self):
        lifted = (Away('crates/store/src/a.rs#impl#[Hub]read_rows().', 'lift', ('rows',)),)
        undecided = Residue(methods={}, impls=DECIDED.impls, fields='')
        self.assertEqual(judge(run(away=lifted), MOVES, CUTS, undecided),
                         ['no verdict: the private fields 1 method reads (one decision for all)'])

    def test_private_methods_called_by_a_method_away_wait_for_the_one_decision(self):
        calling = (Away('crates/store/src/a.rs#impl#[Hub]read_rows().', 'hub', (), ('db',)),)
        undecided = Residue(methods={}, impls=DECIDED.impls, fields=DECIDED.fields)
        self.assertEqual(judge(run(away=calling), MOVES, CUTS, undecided),
                         ['no verdict: the private methods 1 method calls (one decision for all)'])

    def test_a_crate_no_tier_names_is_named(self):
        self.assertEqual(judge(run(untiered=(('players', 1200),)), MOVES, CUTS, DECIDED),
                         ['no tier: players (1,200 lines; OWN-1 names it on no tier)'])

    def test_an_owner_standing_for_a_caller_is_named(self):
        owners = [('Records', 'discography'), ('Api', 'api'), ('mixed', 'app^'), ('Wiring', 'app'), ('Main', 'server')]
        found = judge(run(), MOVES, CUTS, DECIDED, owners=owners)
        self.assertEqual(found, ['an owner by its caller: Api -> api', 'an owner by its caller: Main -> server',
                                 'an owner by its caller: Wiring -> app'])

    def test_a_file_staying_by_its_crate_alone_needs_a_verdict(self):
        staying = run(inherited=[('crates/store/src/a.rs', 'store', 40)])
        self.assertEqual(judge(staying, MOVES, CUTS, DECIDED, stays={}),
                         ['no verdict: crates/store/src/a.rs stays in store by its crate today (40 lines)'])
        self.assertEqual(judge(staying, MOVES, CUTS, DECIDED, stays={'crates/store/src/a.rs': 'store'}), [])

    def test_a_stays_verdict_naming_no_file_left_by_its_crate_is_named(self):
        found = judge(run(), MOVES, CUTS, DECIDED, stays={'crates/store/src/b.rs': 'store'})
        self.assertEqual(found, ['matches nothing: stays crates/store/src/b.rs'])


class Tiers(unittest.TestCase):
    """OWN-1's sentence read strictly: the tiers in order, or an error that names what it could not read."""

    def test_the_sentence_gives_each_crate_its_tier(self):
        spec = ('### OWN-1 A crate uses only the crates below it\n\nEvery production function has one owner, and its crate '
                'stands on one of ten tiers: rules and assign; domain; store and\nmedia; runner, catalogue and library. '
                'A crate uses only lower tiers.')
        self.assertEqual(tiers_of(spec), {'rules': 0, 'assign': 0, 'domain': 1, 'store': 2, 'media': 2,
                                          'runner': 3, 'catalogue': 3, 'library': 3})

    def test_a_sentence_it_cannot_read_fails(self):
        for spec in ('no tiers here', 'stands on one of ten tiers: rules; ; domain. A crate uses only lower tiers.',
                     'stands on one of ten tiers: rules; domain'):
            with self.assertRaises(ValueError, msg=spec):
                tiers_of(spec)



class Rules(unittest.TestCase):
    """The rules beside the tool, as the run reads them: a move given twice is dead (the later wins), so none is."""

    def test_each_move_is_given_once(self):
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'rules', 'moves.tsv')
        with open(path, encoding='utf-8') as f:
            keys = [l.split('\t')[0] for l in f if l.strip() and not l.startswith('#')]
        self.assertEqual(sorted({k for k in keys if keys.count(k) > 1}), [])

    def test_the_owners_verdicts_are_there_each_unit_once(self):
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'rules', 'residue.tsv')
        self.assertTrue(os.path.exists(path), 'rules/residue.tsv: without it the run judges with no verdict at all')
        with open(path, encoding='utf-8') as f:
            rows = [l.rstrip('\n').split('\t') for l in f if l.strip() and not l.startswith('#')]
        self.assertEqual(sorted({r[0] for r in rows} - {'method', 'impl', 'fields', 'calls'}), [])
        self.assertEqual(sum(1 for r in rows if r[0] == 'fields'), 1, 'the private field reads: one decision')
        self.assertEqual(sum(1 for r in rows if r[0] == 'calls'), 1, 'the private methods called across: one decision')
        units = [r[1] for r in rows if r[0] not in ('fields', 'calls')]
        self.assertEqual(sorted({u for u in units if units.count(u) > 1}), [])

if __name__ == '__main__':
    unittest.main()
