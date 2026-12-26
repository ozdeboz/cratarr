"""The steps' vectors: which lines of a Rust file are tests (steps/cfg_test), where an adopted helper stands (steps/adoption),
the mover's tables (steps/mover_tables), what a move leaves of the doc examples (doc_examples). Run: python -I tools/code-shape/test_steps.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'steps'))
from adoption import follow  # noqa: E402
from deletion import files_kept, gone, replacing, tested  # noqa: E402
from method_kinds import kind, private_called  # noqa: E402
from stays import kept_alone  # noqa: E402
from uses import assoc_owner, path_only, reexport, reexport_counts  # noqa: E402
from impl_type import header_body, impl_header, resolve_at  # noqa: E402
from verdicts import verdict_breaks  # noqa: E402
from units import unit_kind  # noqa: E402
from cfg_test import TestLines  # noqa: E402

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from doc_examples import codes, examples, judge, key  # noqa: E402

# A production file as health.rs stands: a test-only import near its top, production after it, its tests' module last.
FILE = '''use std::sync::Arc;
#[cfg(test)]
use crate::helpers::label_of;

pub fn check(at: i64) -> i64 {
    at + 1
}

#[cfg(test)]
fn helper() -> i64 {
    1
}

pub fn later() {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks() {}
}
'''.split('\n')


def line_of(text):
    return next(i for i, l in enumerate(FILE) if text in l)


# A production file as playlists.rs stands: a tests' module in the middle, production after it, another tests' module last.
MIDDLE = '''pub fn first() {}

#[cfg(test)]
mod card_tests {
    #[test]
    fn card() {}
}

pub struct Service {
    n: i64,
}

impl Service {
    pub fn run(&self) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn runs() {}
}
'''.split('\n')


class Lines(unittest.TestCase):
    def setUp(self):
        self.t = TestLines(FILE)

    def test_an_early_test_item_is_its_own_lines_alone(self):
        self.assertTrue(self.t.is_test(line_of('use crate::helpers::label_of')))
        self.assertFalse(self.t.is_test(line_of('pub fn check')), 'production after a test-only import stays production')
        self.assertFalse(self.t.is_test(line_of('at + 1')))

    def test_a_test_helper_between_production_items_is_tests(self):
        self.assertTrue(self.t.is_test(line_of('fn helper')))
        self.assertTrue(self.t.is_test(line_of('    1')))
        self.assertFalse(self.t.is_test(line_of('pub fn later')), 'production after a test helper stays production')

    def test_the_tests_module_and_all_after_it_are_tests(self):
        self.assertTrue(self.t.is_test(line_of('mod tests')))
        self.assertTrue(self.t.is_test(line_of('fn checks')))
        self.assertTrue(self.t.is_test(len(FILE) - 1))



class Middle(unittest.TestCase):
    def setUp(self):
        self.t = TestLines(MIDDLE)

    def at(self, text):
        return next(i for i, l in enumerate(MIDDLE) if text in l)

    def test_production_after_a_tests_module_in_the_middle_stays_production(self):
        self.assertTrue(self.t.is_test(self.at('mod card_tests')))
        self.assertTrue(self.t.is_test(self.at('fn card')))
        self.assertFalse(self.t.is_test(self.at('pub struct Service')), 'a type after a tests module in the middle is production')
        self.assertFalse(self.t.is_test(self.at('impl Service')))
        self.assertFalse(self.t.is_test(self.at('pub fn run')))
        self.assertFalse(self.t.is_test(self.at('pub fn first')))

    def test_the_last_tests_module_and_all_after_it_are_tests(self):
        self.assertTrue(self.t.is_test(self.at('mod tests')))
        self.assertTrue(self.t.is_test(self.at('fn runs')))
        self.assertTrue(self.t.is_test(len(MIDDLE) - 1))

# A production file as the store's catalogue stands: test-only fields in a struct, in a struct literal and as an enum's variant,
# each its own line alone; the fields, the code and the impl after them production.
FIELDS = '''pub struct Catalogue {
    store: Store,
    #[cfg(any(test, feature = "test-utils"))]
    readers: AtomicUsize,
    signals: OnceLock<Arc<SignalsStore>>,
}

impl Catalogue {
    pub fn open(store: Store) -> Self {
        Catalogue {
            store,
            #[cfg(test)]
            readers: AtomicUsize::new(0),
            signals: OnceLock::new(),
        }
    }
}

pub enum Step {
    #[cfg(test)]
    Stand,
    Read,
}
'''.split('\n')


class HubData(unittest.TestCase):
    """B1a keeps a hub's data whole (the owner, 2026-12-18: the extension traits replaced the handles): a field goes with its
    type, whatever a rule says; a rule sending one apart is a data-split hint for B1b; a type a hub's field holds is the hub's
    data, its methods away its owners' traits."""
    H = 'crates/store/src/catalogue/mod.rs#catalogue/Catalogue#'
    WHY = "a field goes with its type: a hub's data stays whole in B1a (the owner, 2026-12-18)"

    def test_a_field_goes_with_its_type_whatever_a_rule_says(self):
        from hub_data import with_its_type
        m = 'crates/store/src/catalogue/mod.rs#catalogue/impl#[Catalogue]open().'
        place = {self.H: ('store', 'the hub'), self.H + 'signals.': ('analyses', 'a rule'), m: ('catalogue', 'its owner')}.get
        self.assertEqual(with_its_type(self.H + 'signals.', place), ('store', self.WHY))
        self.assertEqual(with_its_type(m, place), ('catalogue', 'its owner'), 'a method is no field')
        self.assertEqual(with_its_type(self.H, place), ('store', 'the hub'), 'nor is its type')

    def test_a_rule_sending_a_field_apart_is_a_data_split_hint(self):
        from hub_data import split_hints
        place = {self.H: ('store', ''), self.H + 'signals.': ('analyses', 'the signals'), self.H + 'id.': ('store', '')}.get
        self.assertEqual(split_hints([self.H + 'id.', self.H + 'signals.', self.H], place),
                         [(self.H + 'signals.', 'Catalogue', 'store', 'analyses', 'field of Catalogue read by analyses')])

    def test_the_types_a_hubs_fields_hold_are_its_data(self):
        from hub_data import held_types
        fields = ['    folders: Arc<RwLock<InUse>>,', '    facts: Mutex<Option<KeptFacts>>,', '    id: u64,',
                  '    signals: std::sync::OnceLock<Arc<signals::SignalsStore>>,', '    pub(crate) rules: RwLock<FolderRules>,']
        self.assertEqual(held_types(fields, {'InUse', 'KeptFacts', 'SignalsStore', 'FolderRules', 'Catalogue', 'Other'}),
                         {'InUse', 'KeptFacts', 'SignalsStore', 'FolderRules'})


class Fields(unittest.TestCase):
    def setUp(self):
        self.t = TestLines(FIELDS)

    def at(self, text, nth=0):
        return [i for i, l in enumerate(FIELDS) if text in l][nth]

    def test_a_test_only_field_is_its_own_line_alone(self):
        self.assertTrue(self.t.is_test(self.at('readers: AtomicUsize,')))
        self.assertFalse(self.t.is_test(self.at('signals: OnceLock<Arc')), "a field after a test-only one is the struct's")
        self.assertFalse(self.t.is_test(self.at('impl Catalogue')), 'the impl after the struct is production')
        self.assertFalse(self.t.is_test(self.at('pub fn open')))

    def test_a_test_only_field_in_a_struct_literal_is_its_own_line_alone(self):
        self.assertTrue(self.t.is_test(self.at('readers: AtomicUsize::new(0)')))
        self.assertFalse(self.t.is_test(self.at('signals: OnceLock::new()')))
        self.assertFalse(self.t.is_test(self.at('pub enum Step')), 'what follows the function is production')

    def test_a_test_only_variant_is_its_own_line_alone(self):
        self.assertTrue(self.t.is_test(self.at('Stand,')))
        self.assertFalse(self.t.is_test(self.at('Read,')))


# A test-utils module as requests' soulseek.rs stands: a raw string over two lines whose braces, read line by line, close the
# module early; a string over two lines opening a brace it never closes; a block comment over two lines holding one.
STRINGS = '''pub fn production() {}

#[cfg(any(test, feature = "test-utils"))]
pub mod tests {
    use super::*;

    #[test]
    fn reads_a_raw_string() {
        let raw = r#"{"a":1,
            "b":2}"#;
        assert!(!raw.is_empty());
    }

    /* braces in a comment: {
       never code */
    pub fn helper() -> u32 {
        1
    }

    #[test]
    fn reads_a_string() {
        let text = "first {
            second";
        assert!(!text.is_empty());
    }
}

pub fn after() {}
'''.split('\n')


class Strings(unittest.TestCase):
    def setUp(self):
        self.t = TestLines(STRINGS)

    def at(self, text):
        return next(i for i, l in enumerate(STRINGS) if text in l)

    def test_a_string_or_comment_over_lines_holds_no_brace_of_the_code(self):
        self.assertTrue(self.t.is_test(self.at('pub fn helper')), 'a raw string over lines does not close the module')
        self.assertTrue(self.t.is_test(self.at('fn reads_a_string')))
        self.assertFalse(self.t.is_test(self.at('pub fn after')), 'a string over lines does not keep the module open')
        self.assertFalse(self.t.is_test(self.at('pub fn production')))


TIERS = {'base': 5, 'discography': 5, 'records': 6, 'served': 6, 'incoming': 8, 'search': 8, 'app': 9}


class Follow(unittest.TestCase):
    def test_an_adopted_helper_follows_users_all_in_one_crate_above(self):
        self.assertEqual(follow('discography', ['records', 'records'], TIERS), 'records')

    def test_a_helper_with_a_user_in_its_own_crate_stays(self):
        self.assertEqual(follow('discography', ['discography', 'records'], TIERS), 'discography')

    def test_a_helper_used_from_several_crates_stays_below_them(self):
        self.assertEqual(follow('discography', ['records', 'search'], TIERS), 'discography')

    def test_a_helper_with_no_user_stays(self):
        self.assertEqual(follow('discography', [], TIERS), 'discography')

    def test_a_helper_follows_users_that_moved_below_it(self):
        self.assertEqual(follow('incoming', ['records', 'records'], TIERS), 'records')


class Replacing(unittest.TestCase):
    RULES = [('crates/served/src/serve/mod.rs#serve/Serve#', '-'), ('crates/served/src/serve/mod.rs#serve/impl#[Serve]catalogue', 'catalogue')]

    def test_a_deleted_unit_takes_its_rule_s_crate(self):
        self.assertEqual(replacing('crates/served/src/serve/mod.rs#serve/Serve#', self.RULES), '-')

    def test_the_longest_prefix_wins(self):
        rules = self.RULES + [('crates/served/src/serve/mod.rs', 'base')]
        self.assertEqual(replacing('crates/served/src/serve/mod.rs#serve/impl#[Serve]catalogue().', rules), 'catalogue')

    def test_a_unit_no_rule_names_has_none(self):
        self.assertIsNone(replacing('crates/store/src/lib.rs#Mark#', self.RULES))


class Tested(unittest.TestCase):
    def test_a_deleted_item_a_staying_test_uses_is_named_with_the_tests_files(self):
        """Whatever replaces it in the product, the mover deletes the test with it. A test going too (its file deleted),
        and a use of an item that stays, are none."""
        lib, e2e, own = 'crates/store/src/lib_ids.rs#ids/seed_for_tests().', 'tests/e2e.rs', 'crates/store/src/lib_ids.rs'
        deleted = lambda u: u == own or u.startswith(own + '#')  # noqa: E731
        self.assertEqual(tested([(e2e, lib, 1), ('crates/app/src/t.rs', lib, 2), (own, lib, 4),
                                 (e2e, 'crates/store/src/b.rs#b/open().', 3)], deleted),
                         [(lib, 3, ('crates/app/src/t.rs', 'tests/e2e.rs'))])

    def test_a_pattern_deletes_a_unit_and_no_tests_own_helper(self):
        """The mover reads rows of units alone: a private helper of tests a pattern on names matches (`journal_017`) stays with
        its file, and goes only with its file or its type."""
        a = 'crates/store/src/a.rs'
        units = {a + '#a/step_017().', a + '#a/Mark#', a + '#a/open().'}
        rules = {a + '#a/step_017().': '-', a + '#a/tests/journal_017().': '-', a + '#a/Mark#': '-', a + '#a/Mark#NAME.': '-',
                 'crates/store/src/old.rs': '-', 'crates/store/src/old.rs#old/seed_for_tests().': '-'}
        self.assertEqual([u for u in sorted(rules) if gone(u, lambda n: rules.get(n, 'store'), units)],
                         sorted(set(rules) - {a + '#a/tests/journal_017().'}))

    def test_a_file_the_rules_delete_with_a_unit_staying_loses_its_other_units_and_stays(self):
        """The mover takes away a file whose row says `-`, the piece staying in it too: that file's units go by rows of their
        own, and it has none. A file nothing stays in keeps its row."""
        ids, old = 'crates/store/src/ids.rs', 'crates/store/src/old.rs'
        rows = [(ids, 'store', '-', 9, 'w'), (ids + '#ids/is_id().', 'store', 'domain', 4, 'pure'), (ids + '#ids/step().', 'store', '-', 5, 'w'),
                (old, 'store', '-', 3, 'w'), ('crates/store/src/m.rs', 'store', 'media', 3, 'w')]
        self.assertEqual(files_kept(rows, {ids, 'crates/store/src/m.rs'}), rows[1:])


class MethodKind(unittest.TestCase):
    def test_a_method_placed_at_the_top_is_a_lift(self):
        self.assertEqual(kind('app', ''), 'lift')
        self.assertEqual(kind('app^', 'the one Undo'), 'lift')

    def test_a_reason_naming_the_top_does_not_lift_a_method_placed_below(self):
        self.assertEqual(kind('served', 'the build: the top settles records first, then asks Served'), 'other')


class PrivateCalled(unittest.TestCase):
    OTHERS = [('helper', False, True, [12]), ('open', True, True, [13]), ('far', False, True, [40]), ('gone', False, False, [14])]

    def test_a_private_method_left_with_the_type_and_called_inside_the_span_is_named(self):
        self.assertEqual(private_called(10, 20, self.OTHERS), ['helper'])

    def test_none_called_is_none(self):
        self.assertEqual(private_called(50, 60, self.OTHERS), [])


class KeptAlone(unittest.TestCase):
    TIER = {'rules': 0, 'store': 3, 'base': 5, 'records': 6, 'app': 9, 'server': 11}

    def test_a_file_kept_by_its_crate_alone_is_listed_on_every_tier(self):
        placed = [('a.rs', 'rules', 'rules', '', 10), ('b.rs', 'store', 'store', '', 20), ('c.rs', 'records', 'records', '', 30),
                  ('d.rs', 'app', 'app', '', 40), ('e.rs', 'server', 'server', '', 50)]
        self.assertEqual(kept_alone(placed, self.TIER), {('a.rs', 'rules'): 10, ('b.rs', 'store'): 20, ('c.rs', 'records'): 30,
                                                         ('d.rs', 'app'): 40, ('e.rs', 'server'): 50})

    def test_a_file_placed_by_a_reason_or_moved_is_not(self):
        placed = [('a.rs', 'store', 'store', 'rule: moves.tsv', 10), ('b.rs', 'store', 'records', '', 20), ('c.rs', 'store', 'store', '', 0)]
        self.assertEqual(kept_alone(placed, self.TIER), {})


class PathOnly(unittest.TestCase):
    FILE = ['use crate_b::Private;', 'pub use crate_b::Shown;', 'pub(crate) use crate_b::Inner;', 'pub use crate_b::{',
            '    One,', '    Two,', '};', 'mod parts;', 'pub mod open;', 'fn f() { crate_b::called(); }']

    def test_a_private_use_and_a_module_are_paths(self):
        self.assertEqual([path_only(self.FILE, i) for i in (0, 7, 8)], [True, True, True])

    def test_a_re_export_is_a_use_on_each_of_its_lines(self):
        self.assertEqual([path_only(self.FILE, i) for i in (1, 2, 4, 5)], [False, False, False, False])

    def test_a_call_is_a_use(self):
        self.assertFalse(path_only(self.FILE, 9))

    def test_a_re_export_is_told_on_each_of_its_lines(self):
        self.assertEqual([reexport(self.FILE, i) for i in range(10)], [False, True, True, True, True, True, False, False, False, False])

    def test_a_re_export_of_an_item_that_moves_is_the_movers_path(self):
        self.assertEqual([reexport_counts('store', 'store'), reexport_counts('store', 'catalogue')], [True, False])

    def test_a_re_export_pointing_up_is_the_movers_path_wherever_its_item_goes(self):
        tier = {'store': 3, 'catalogue': 4, 'records': 6}
        # the re-exporting file's crate in the target, its item's crate in the target: kept within a crate or pointing down
        self.assertEqual([reexport_counts('store', 'store', tier), reexport_counts('records', 'catalogue', tier),
                          reexport_counts('store', 'catalogue', tier)], [True, True, False])


class ImplType(unittest.TestCase):
    FILE = ['impl Kept {', '    fn a(&self) {}', '}', '', 'impl<T: Clone> Held<T> {', '    fn b(&self) {',
            '        let x = Kept::new();', '    }', '}', 'impl fmt::Display for Kept {', '    fn fmt(&self) {}', '}',
            'impl Kept', 'where', '    Self: Sized,', '{', '    fn c(&self) {}', '}']

    def test_the_header_of_the_impl_holding_a_method(self):
        self.assertEqual([impl_header(self.FILE, 1, 'Kept'), impl_header(self.FILE, 5, 'Held'),
                          impl_header(self.FILE, 10, 'Kept'), impl_header(self.FILE, 16, 'Kept')], [0, 4, 9, 12])

    def test_no_header_names_another_type(self):
        self.assertIsNone(impl_header(self.FILE, 5, 'Kept'))

    def test_the_type_the_compiler_saw_on_the_header(self):
        kept = {'crates/a/src/x.rs#Kept#': {'f.rs': [0, 6]}, 'crates/b/src/y.rs#Kept#': {'f.rs': [9]}}
        self.assertEqual([resolve_at(kept, 'f.rs', 0), resolve_at(kept, 'f.rs', 9), resolve_at(kept, 'f.rs', 3)],
                         ['crates/a/src/x.rs#Kept#', 'crates/b/src/y.rs#Kept#', None])


class VerdictBreaks(unittest.TestCase):
    TIER = {'store': 3, 'base': 5, 'records': 6, 'app': 9}

    def test_a_with_type_verdict_is_judged_from_its_types_crate(self):
        moved = {'impl': 'base'}
        outs = {'impl': ['row', 'view']}
        ins = {'impl': ['top', 'lower']}
        placed = {'row': 'store', 'view': 'records', 'top': 'app', 'lower': 'store'}
        self.assertEqual(sorted(verdict_breaks(moved, outs, ins, placed, self.TIER)),
                         [('base', 'records', 'impl', 'view'), ('store', 'base', 'lower', 'impl')])

    def test_a_verdict_within_the_tiers_breaks_nothing(self):
        self.assertEqual(verdict_breaks({'m': 'records'}, {'m': ['row']}, {'m': ['top']}, {'row': 'store', 'top': 'app'}, self.TIER), [])


class CrateCycles(unittest.TestCase):
    """The crate cycles a move would make, which cargo and the mover refuse: judged on real places, no cut taken as made."""
    TIER = {'core': 0, 'store': 1, 'media': 1, 'catalogue': 2, 'discography': 3, 'app': 5}

    def cycles(self, edges, placed, kept=None):
        from cycles import crate_cycles
        return crate_cycles(edges, placed, kept or {}, self.TIER)

    def test_an_edge_up_whose_crate_reaches_back_is_named_with_the_way_and_its_references(self):
        placed = {'open': 'store', 'create': 'catalogue', 'join': 'catalogue', 'merge': 'app', 'rows': 'store', 'top': 'app'}
        self.assertEqual(self.cycles([('open', 'create', 2), ('create', 'rows', 7)], placed),
                         [('store', 'catalogue', 2, ('catalogue', 'store'), (('open', 'create', 2),))])
        self.assertEqual(self.cycles([('join', 'merge', 1), ('top', 'rows', 1), ('rows', 'create', 1)], placed),
                         [('catalogue', 'app', 1, ('app', 'store', 'catalogue'), (('join', 'merge', 1),)),
                          ('store', 'catalogue', 1, ('catalogue', 'app', 'store'), (('rows', 'create', 1),))])

    def test_an_edge_across_a_tier_with_no_way_back_is_none(self):
        placed = {'blocks': 'store', 'loudness': 'media', 'sql': 'core'}
        self.assertEqual(self.cycles([('blocks', 'loudness', 5), ('loudness', 'sql', 1)], placed), [])

    def test_a_deleted_or_unplaced_end_and_one_crate_are_no_edge(self):
        placed = {'a': 'store', 'gone': '-', 'b': 'store', 'c': 'catalogue'}
        self.assertEqual(self.cycles([('a', 'gone', 1), ('gone', 'a', 1), ('a', 'b', 1), ('a', 'nowhere', 1), ('c', 'a', 1)], placed), [])

    def test_a_unit_with_no_place_of_its_own_stands_with_its_file(self):
        placed = {'s.rs': 'store', 'c.rs': 'catalogue^'}
        self.assertEqual(self.cycles([('s.rs#a().', 'c.rs#B#', 1), ('c.rs#B#', 's.rs#d().', 1)], placed),
                         [('store', 'catalogue', 1, ('catalogue', 'store'), (('s.rs#a().', 'c.rs#B#', 1),))])

    def test_a_body_kept_in_its_hubs_crate_calls_from_there(self):
        """trait-uses' `in_store`: the plan places the method with its trait, the mover leaves its body beside its hub. What
        the body names above the hub closes a cycle; a caller below the trait reaches the body and closes none."""
        placed = {'low': 'store', 'method': 'catalogue', 'helper': 'catalogue', 'rows': 'store', 'high': 'app'}
        edges = [('low', 'method', 1), ('method', 'helper', 3), ('helper', 'rows', 1), ('high', 'method', 1)]
        self.assertEqual(self.cycles(edges, placed, {'method': 'store'}),
                         [('store', 'catalogue', 3, ('catalogue', 'store'), (('method', 'helper', 3),))])
        self.assertEqual(self.cycles(edges[:1] + edges[2:], placed, {'method': 'store'}), [])


class OuterEdges(unittest.TestCase):
    """Test fns and `pub use` lines are no units, yet the mover places them and cargo reads what they name: a test kept
    below what it names, or a re-export left below its item, closes a cycle the units alone never show (B1a dry run on
    6f22f090b: store's tests of files moved up, and catalogue/mod.rs's `pub use` of record_glue's items moved to app)."""
    TIER = {'core': 0, 'store': 1, 'media': 1, 'catalogue': 2, 'app': 5}
    PRE = 'rust-analyzer cargo x 0.1.0 '

    def test_a_pub_use_items_every_line_is_its(self):
        from cycles import pub_use_lines
        text = 'use a::b;\npub use self::x::{One,\n    Two};\n    pub use y::Z;\npub(crate) use q::R;\nfn f() {}\n'
        self.assertEqual(pub_use_lines(text), {2, 3, 4})

    def test_test_support_the_plan_places_and_a_cfgd_statement_name_from_their_place(self):
        """Test support the plan pins is no unit, and a statement under a test cfg is test code to the units: both are
        built with the test-utils feature where they stand (95a0ab328: store's `for_tests()` naming catalogue's OPEN,
        identify.rs's cfg'd `Follow`, discography's)."""
        from cycles import gated_statements, placed_holders
        refs = {self.PRE + 'm/testing/for_tests().': {'file': 'm.rs', 'span': [8, 12]},
                self.PRE + 'm/unit().': {'file': 'm.rs', 'span': [20, 30]},
                self.PRE + 'm/tests/t().': {'file': 'm.rs', 'span': [40, 44]},
                self.PRE + 'm/tests/helper().': {'file': 'm.rs', 'span': [46, 48]}}
        placed = {'m.rs#m/testing/for_tests().': 'store', 'm.rs#m/unit().': 'store'}
        self.assertEqual(placed_holders(refs, placed, frozenset({'m.rs#m/unit().'}), {'m.rs#m/tests/t().': ('m.rs', 40, 44)}),
                         {'m.rs#m/testing/for_tests().': ('m.rs', 8, 12)})
        text = ('fn changed(&self) {\n    #[cfg(any(test, feature = "test-utils"))]\n    let _ = self.follow.get_or_init(||\n'
                '        Follow);\n    match x {}\n}\n#[cfg(test)]\nmod tests {}\n')
        self.assertEqual(gated_statements(text), [(2, 4)])
        # a statement may end with its block (moment.rs's `if let pinned @ 1.. = PINNED.load(..) { return pinned; }`)
        text = 'fn now() -> i64 {\n    #[cfg(test)]\n    if let p @ 1.. = load() {\n        return p;\n    }\n    clock()\n}\n'
        self.assertEqual(gated_statements(text), [(2, 5)])
        # an item declared in its holder's own body goes with it: no edge (beyond.rs's thread-local LISTED_TITLES)
        from cycles import outer_edges
        refs = {self.PRE + 'b/LISTED.': {'file': 'b.rs', 'line': 12, 'refs': {'b.rs': [13]}}}
        self.assertEqual(outer_edges(refs, {'b.rs#b/with().@11': ('b.rs', 10, 14)}, {}, {'b.rs': 'search', 'b.rs#b/with().@11': 'records'},
                                     self.TIER), [])

    def test_public_test_support_stays_in_its_file_and_names_from_there(self):
        """A pub test-utils module's items stay in their file unless placed, whoever calls them, a const too: what they
        name counts from there (95a0ab328: store's catalogue::testing::TAG_BATCH, forwarding catalogue's)."""
        from cycles import helper_spans, support_spans
        refs = {self.PRE + 'm/testing/TAG.': {'file': 'm.rs', 'span': [4, 5]},
                self.PRE + 'm/testing/music().': {'file': 'm.rs', 'span': [7, 9], 'refs': {'a.rs': [3]}},
                self.PRE + 'm/testing/pinned().': {'file': 'm.rs', 'span': [11, 12]},
                self.PRE + 'm/testing/read().': {'file': 'm.rs', 'span': [14, 15]},
                self.PRE + 'code/file().': {'file': 't.rs', 'span': [1, 3]}}
        support = frozenset({'m.rs#m/testing/TAG.', 'm.rs#m/testing/music().', 'm.rs#m/testing/pinned().', 'm.rs#m/testing/read().',
                             't.rs#code/file().'})
        placed = {'m.rs': 'store^', 'm.rs#m/testing/pinned().': 'app'}
        spans = support_spans(refs, support, placed, {'m.rs#m/testing/read().': ('m.rs', 14, 15)})
        self.assertEqual(spans, {'m.rs#m/testing/TAG.': ('m.rs', 4, 5, 'store'), 'm.rs#m/testing/music().': ('m.rs', 7, 9, 'store'),
                                 'm.rs#m/testing/pinned().': ('m.rs', 11, 12, 'app')})
        # a method goes with its type, generic or not (catalogue::testing::Folders, sent to app; ports' `CopiedBy<C>`)
        refs = {self.PRE + 'm/testing/impl#[Dir]new().': {'file': 'm.rs', 'span': [20, 22]},
                self.PRE + 'm/impl#[`Two<C>`]disk().': {'file': 'm.rs', 'span': [24, 25]}}
        placed2 = {'m.rs': 'base', 'm.rs#m/testing/Dir#': 'app', 'm.rs#m/Two#': 'file-changes'}
        self.assertEqual(support_spans(refs, frozenset({'m.rs#m/testing/impl#[Dir]new().', 'm.rs#m/impl#[`Two<C>`]disk().'}), placed2, {}),
                         {'m.rs#m/testing/impl#[Dir]new().': ('m.rs', 20, 22, 'app'), 'm.rs#m/impl#[`Two<C>`]disk().': ('m.rs', 24, 25, 'file-changes')})
        refs = {self.PRE + 'm/testing/music().': {'file': 'm.rs', 'span': [7, 9], 'refs': {'a.rs': [3]}}}
        # read as test code, it is no tests' helper going where its callers go
        tests = {'a.rs#a/tests/t().': ('a.rs', 2, 4)} | {u: s[:3] for u, s in spans.items()}
        self.assertEqual(helper_spans(refs, tests, {'a.rs#a/tests/t().': 'app'}, frozenset()), {})

    def test_a_code_steps_references_are_gone_before_the_move_and_named(self):
        """A cut whose crate is the user's own is a code step before the move: its references go, so they close no cycle,
        and the step is a finding until it is made (95a0ab328: store's for_tests() naming catalogue's OPENs)."""
        from cycles import code_steps
        edges = [('s.rs#for_tests().', 'crates/catalogue/src/c.rs#OPEN.', 2), ('s.rs#t().@9', 'crates/disc/src/r.rs#Follow#', 1),
                 ('s.rs#other().', 'crates/catalogue/src/c.rs#OPEN.', 1)]
        cuts = [('s.rs#for_tests().', 'crates/catalogue/', 'store', 'split the list'),
                ('s.rs#t().', 'crates/disc/', 'store', 'the default goes up'), ('s.rs#other().', 'crates/catalogue/', 'core', 'an interface')]
        placed = {'s.rs#for_tests().': 'store', 's.rs#t().@9': 'store', 's.rs#other().': 'store'}
        self.assertEqual(code_steps(edges, cuts, placed), ([('s.rs#other().', 'crates/catalogue/src/c.rs#OPEN.', 1)], [
            'a code step before the move: s.rs#for_tests(). -> crates/catalogue/ (2 references): split the list',
            'a code step before the move: s.rs#t(). -> crates/disc/ (1 reference): the default goes up']))

    def test_a_tests_helper_goes_where_its_callers_go(self):
        """A helper fn in a tests module is no unit: the cut sends it where the tests calling it go, through helpers too;
        callers landing in two crates leave it unplaced here (95a0ab328: catalogue/mod.rs's `naming`, `arriving`)."""
        from cycles import helper_spans
        refs = {self.PRE + 's/tests/t().': {'file': 's.rs', 'span': [10, 14]},
                self.PRE + 's/tests/naming().': {'file': 's.rs', 'span': [20, 25], 'refs': {'s.rs': [12]}},
                self.PRE + 's/tests/deeper().': {'file': 's.rs', 'span': [30, 31], 'refs': {'s.rs': [22]}},
                self.PRE + 's/tests/shared().': {'file': 's.rs', 'span': [40, 41], 'refs': {'s.rs': [13], 'k.rs': [3]}},
                self.PRE + 's/unit().': {'file': 's.rs', 'span': [50, 55], 'refs': {'s.rs': [11]}}}
        tests = {'s.rs#s/tests/t().': ('s.rs', 10, 14), 'k.rs#k/tests/u().': ('k.rs', 2, 5)}
        at = {'s.rs#s/tests/t().': 'app', 'k.rs#k/tests/u().': 'store'}
        self.assertEqual(helper_spans(refs, tests, at, frozenset({'s.rs#s/unit().'})),
                         {'s.rs#s/tests/naming().': ('s.rs', 20, 25, 'app'), 's.rs#s/tests/deeper().': ('s.rs', 30, 31, 'app')})

    def test_a_b1b_test_goes_with_its_file_as_a_staying_one(self):
        """A B1b row names no crate: the mover keeps the test in its file, whose home the plan places; read at the crate
        of today it seemed left below its own file's code (run-168 on 95a0ab328: preferences.rs's tests, in store)."""
        from cycles import crates_of_tests
        rows = [('p.rs#p/tests/a().', 'p.rs', 'b1b', ''), ('p.rs#p/tests/b().', 'p.rs', 'stay', 'index'),
                ('q.rs#q/tests/c().', 'q.rs', 'move', 'app'), ('r.rs#r/tests/d().', 'r.rs', 'b1b', '')]
        self.assertEqual(crates_of_tests(rows, {'p.rs': 'index^', 'q.rs': 'store'}),
                         {'p.rs#p/tests/a().': 'index', 'p.rs#p/tests/b().': 'index', 'q.rs#q/tests/c().': 'app'})

    def test_a_field_or_a_variant_stands_with_its_type(self):
        """A field or a variant is no unit and has no place of its own: it stands with its type, not by its file's rule
        (95a0ab328: FolderRules stays in store, its fields read by normalise.rs's file rule as catalogue's)."""
        from cycles import outer_edges
        refs = {self.PRE + 'n/Rules#folders.': {'file': 'n.rs', 'refs': {'s.rs': [11]}},
                self.PRE + 'h/Holding#None#': {'file': 'h.rs', 'refs': {'s.rs': [12]}}}
        placed = {'n.rs': 'catalogue', 'n.rs#n/Rules#': 'store', 'h.rs#h/Holding#': 'app', 's.rs#s/tests/t().': 'store'}
        self.assertEqual(outer_edges(refs, {'s.rs#s/tests/t().': ('s.rs', 10, 14)}, {}, placed, self.TIER),
                         [('s.rs#s/tests/t().', 'h.rs#h/Holding#', 1), ('s.rs#s/tests/t().', 'n.rs#n/Rules#', 1)])

    def test_every_row_of_the_test_moves_is_a_test_whatever_the_index_marks(self):
        """The index marks tests by file alone: a test in a production file's tests module is unmarked (95a0ab328: 556 of
        4,578 rows marked). The row says what is a test; the span is the index's."""
        from cycles import test_spans
        refs = {self.PRE + 's/tests/marked().': {'file': 's.rs', 'test': True, 'span': [10, 14]},
                self.PRE + 's/tests/unmarked().': {'file': 's.rs', 'test': False, 'span': [20, 25]},
                self.PRE + 's/helper().': {'file': 's.rs', 'test': False, 'span': [30, 31]}}
        rows = [('s.rs#s/tests/marked().', 's.rs', 'stay', 'store'), ('s.rs#s/tests/unmarked().', 's.rs', 'move', 'app'),
                ('s.rs#s/tests/gone().', 's.rs', 'stay', 'store')]
        self.assertEqual(test_spans(refs, rows), {'s.rs#s/tests/marked().': ('s.rs', 10, 14), 's.rs#s/tests/unmarked().': ('s.rs', 20, 25)})

    def test_a_test_and_a_pub_use_name_from_where_the_mover_puts_them(self):
        from cycles import crate_cycles, outer_edges
        # the index's lines count from 0, a file's (`pub use` lines) from 1: s.rs's line 4 is the index's 3
        refs = {self.PRE + 'g/Glue#': {'file': 'g.rs', 'refs': {'s.rs': [3, 12], 'k.rs': [3]}},
                self.PRE + 'm/Loud#': {'file': 'm.rs', 'refs': {'s.rs': [1]}},
                self.PRE + 'r/rows().': {'file': 'r.rs', 'refs': {'g.rs': [8], 'm.rs': [5]}},
                # a module is a path, no item: its file cut in two, the path stands in each piece (dry run: media's analysis)
                self.PRE + 'an/': {'file': 'an.rs', 'refs': {'s.rs': [11]}}}
        # store's s.rs re-exports Glue (moved up to app: dropped) and Loud (media, beside it: kept); its test names Glue
        tests = {'s.rs#s/tests/glue_reads().': ('s.rs', 10, 14), 'k.rs#k/tests/moved().': ('k.rs', 2, 5)}
        placed = {'s.rs': 'store', 'k.rs': 'app', 'g.rs#g/Glue#': 'app', 'm.rs#m/Loud#': 'media', 'r.rs#r/rows().': 'store', 'an.rs': 'app',
                  's.rs#s/tests/glue_reads().': 'store', 'k.rs#k/tests/moved().': 'app'}
        edges = outer_edges(refs, tests, {'s.rs': {2, 4}}, placed, self.TIER)
        self.assertEqual(edges, [('k.rs#k/tests/moved().', 'g.rs#g/Glue#', 1), ('s.rs', 'm.rs#m/Loud#', 1),
                                 ('s.rs#s/tests/glue_reads().', 'g.rs#g/Glue#', 1)])
        units = [('g.rs#g/Glue#', 'r.rs#r/rows().', 1), ('m.rs#m/Loud#', 'r.rs#r/rows().', 1)]
        self.assertEqual([c[:3] for c in crate_cycles(units + edges, placed, {}, self.TIER)],
                         [('media', 'store', 1), ('store', 'app', 1), ('store', 'media', 1)])


class TestsImplApart(unittest.TestCase):
    """An impl of test support is no unit of the plan: the mover sends it whole where what it names in its file goes, the
    highest, so a trait's row putting its methods elsewhere is refused (B1a dry run at e20bcd6f3: record_glue's
    facts_read_alone_for_tests, app's by its file, analyses' by read_crate_facts)."""
    TIER = {'store': 3, 'catalogue': 4, 'analyses': 9, 'app': 11}
    F = 'crates/store/src/glue.rs'

    def apart(self, crate, units=()):
        from mover_tables import tests_impl_apart
        pre = 'rust-analyzer cargo fix 0.1.0 '
        F = self.F

        def d(desc, a, b, lines=()):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': {F: list(lines)}}
        refs = dict([d('glue/impl#[Hub]given_for_tests().', 20, 24, [28]), d('glue/impl#[Hub]read_for_tests().', 26, 30),
                     d('glue/impl#[Hub]tell().', 2, 4, [22]), d('glue/impl#[Hub]read_facts().', 6, 9, [27])])
        placed = {F: 'app', F + '#glue/impl#[Hub]tell().': 'catalogue', F + '#glue/impl#[Hub]read_facts().': 'analyses'}
        rows = [(F + f'#glue/impl#[Hub]{m}_for_tests().', 'T', crate, 'x.rs', 'w') for m in ('given', 'read')]
        return tests_impl_apart(rows, set(units), refs, placed, self.TIER)

    def test_a_trait_elsewhere_than_the_highest_crate_its_impl_names_is_named(self):
        self.assertEqual(self.apart('app'), [
            f'test support apart: {self.F}#glue/impl#[Hub]{m}_for_tests(). is app\'s by its rule, and the mover takes its impl to '
            'analyses, where what it names goes' for m in ('given', 'read')])

    def test_one_with_its_trait_there_or_a_unit_of_the_plan_is_not(self):
        self.assertEqual(self.apart('analyses'), [])
        self.assertEqual(self.apart('app', [self.F + f'#glue/impl#[Hub]{m}_for_tests().' for m in ('given', 'read')]), [])

    def test_a_field_named_goes_with_its_type_not_its_file(self):
        """A field has no row of its own: read by its file, `KeptFacts#core` sent the impl to app, where the mover sends it to
        analyses."""
        from mover_tables import tests_impl_apart
        F, pre = self.F, 'rust-analyzer cargo fix 0.1.0 '
        refs = {pre + 'glue/impl#[Hub]read_for_tests().': {'file': F, 'line': 26, 'span': [26, 30], 'crate': 'store', 'refs': {}},
                pre + 'glue/impl#[Hub]read_facts().': {'file': F, 'line': 6, 'span': [6, 9], 'crate': 'store', 'refs': {F: [27]}},
                pre + 'glue/Kept#core.': {'file': F, 'line': 12, 'span': [12, 12], 'crate': 'store', 'refs': {F: [28]}}}
        placed = {F: 'app', F + '#glue/Kept#': 'store', F + '#glue/impl#[Hub]read_facts().': 'analyses'}
        rows = [(F + '#glue/impl#[Hub]read_for_tests().', 'T', 'analyses', 'x.rs', 'w')]
        self.assertEqual(tests_impl_apart(rows, set(), refs, placed, self.TIER), [])


class ToPromote(unittest.TestCase):
    def test_private_support_the_move_needs_public_is_a_finding_until_the_source_has_it(self):
        """A private helper of tests landing in two crates stops the mover (B1a dry run at e20bcd6f3: covers.rs'
        album_with_a_new_cover_kept); support.tsv says where it is to be public, which only the source can make so."""
        from mover_tables import to_promote
        rows = [('a.rs#a/tests/album().', 'incoming', 'private', 'pub', 'w', 'promoted', 'a::testing'),
                ('a.rs#a/tests/near().', 'incoming', 'pub(super)', 'pub', 'w', 'promoted', 'a::testing'),
                ('b.rs#b/impl#[Hub]given_for_tests().', 'store', 'pub', 'pub', 'w', 'promoted', 'b::testing'),
                ('b.rs#b/impl#[Hub]db_for_tests().', 'store', 'pub', 'pub', 'w', 'hub', '')]
        self.assertEqual(to_promote(rows), [
            'to promote first: a.rs#a/tests/album(). (private in incoming; tests landing elsewhere need it pub, in a::testing)',
            'to promote first: a.rs#a/tests/near(). (pub(super) in incoming; tests landing elsewhere need it pub, in a::testing)'])


class AssocOwner(unittest.TestCase):
    def test_an_associated_const_is_its_types(self):
        self.assertEqual(assoc_owner('catalogue/parts/record_glue/impl#[FactsPreparing]WORDS.'), 'catalogue/parts/record_glue/FactsPreparing#')

    def test_a_trait_impls_associated_item_is_its_types(self):
        self.assertEqual(assoc_owner('rows/impl#[Row][Table]NAME.'), 'rows/Row#')

    def test_a_method_or_a_top_level_const_is_not(self):
        self.assertEqual([assoc_owner('rows/impl#[Row]read().'), assoc_owner('rows/OPEN.'), assoc_owner('rows/Row#')], [None, None, None])


class HeaderBody(unittest.TestCase):
    SRC = ['pub struct Disk;', '', 'impl Files for Disk {', '    fn trash(&self) {', '        go()', '    }', '',
           '    fn purge(&self) {}', '}', '', 'impl<T> Shelf<T>', 'where', '    T: Clone,', '{', '    pub fn new() {}', '}',
           'impl Empty for Disk {}', 'fn disk() {}']

    def test_a_trait_impls_header_goes_with_its_first_method(self):
        self.assertEqual(header_body(self.SRC, 2, {0, 3, 7, 14, 17}), 3)

    def test_a_where_clause_goes_with_the_block(self):
        self.assertEqual([header_body(self.SRC, i, {0, 3, 7, 14, 17}) for i in (10, 12)], [14, 14])

    def test_no_header_or_an_empty_block_is_none(self):
        self.assertEqual([header_body(self.SRC, i, {0, 3, 7, 14, 17}) for i in (0, 4, 16)], [None, None, None])


class UnitKind(unittest.TestCase):
    """A unit: a function or method, a type, a top-level const or static; a field only when a move rule names it (a hub's
    field whose type is placed above the hub goes to its owner's handle: the owner, 2026-12-15)."""
    P = 'rust-analyzer cargo cratarr-store 0.19.5 '
    FILE = 'crates/store/src/catalogue/mod.rs'

    def test_functions_types_and_top_level_items_are_units(self):
        for sym in ('catalogue/Catalogue#', 'catalogue/impl#[Catalogue]open().', 'catalogue/open_db().', 'catalogue/LIMIT.'):
            self.assertTrue(unit_kind(self.P + sym, self.FILE, frozenset()), sym)

    def test_a_traits_declared_method_is_its_traits(self):
        # The index names a trait's declared method `Trait#m().` (an impl's, `impl#[Type]m().`): it cannot go apart from
        # its trait, so its lines and uses are the trait's (three host traits' methods were placed alone).
        self.assertFalse(unit_kind(self.P + 'app/base_host/BaseHost#start_run().', self.FILE, frozenset()))
        self.assertTrue(unit_kind(self.P + 'app/base_host/BaseHost#', self.FILE, frozenset()))

    def test_a_field_is_a_unit_only_when_a_rule_names_it(self):
        field = self.P + 'catalogue/Catalogue#signals.'
        self.assertFalse(unit_kind(field, self.FILE, frozenset()), 'a field no rule names stays its type\'s')
        self.assertTrue(unit_kind(field, self.FILE, frozenset({self.FILE + '#catalogue/Catalogue#signals.'})))
        self.assertFalse(unit_kind(field, self.FILE, frozenset({self.FILE + '#catalogue/Catalogue#'})),
                         "a rule for its type is not one for the field")

    def test_a_module_is_never_a_unit(self):
        self.assertFalse(unit_kind(self.P + 'catalogue/', self.FILE, frozenset({self.FILE + '#catalogue/'})))


class ScipRefs(unittest.TestCase):
    """steps/scip_refs.py reads the index's documents by their paths: an index made on Windows names them with `\\`."""

    @staticmethod
    def varint(n):
        out = b''
        while True:
            if n < 0x80:
                return out + bytes([n])
            out += bytes([n & 0x7F | 0x80]); n >>= 7

    def field(self, f, payload):
        return self.varint(f << 3 | 2) + self.varint(len(payload)) + payload

    def document(self, path, symbol, line, defines):
        rng = b''.join(self.varint(x) for x in (line, 4, 9))
        occ = self.field(1, rng) + self.field(2, symbol.encode()) + (self.varint(3 << 3) + self.varint(1) if defines else b'')
        return self.field(2, self.field(1, path.encode()) + self.field(2, occ))

    def test_an_index_made_on_windows_names_its_files_with_forward_slashes(self):
        import json, subprocess, tempfile
        sym = 'rust-analyzer cargo cratarr-store 0.1.0 a/kept().'
        with tempfile.TemporaryDirectory() as work:
            index = os.path.join(work, 'index.scip')
            with open(index, 'wb') as f:
                f.write(self.document('crates\\store\\src\\a.rs', sym, 3, True) + self.document('crates\\api\\src\\b.rs', sym, 7, False))
            step = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'steps', 'scip_refs.py')
            subprocess.run([sys.executable, '-I', step, index, work], env={**os.environ, 'CODE_SHAPE_WORK': work}, check=True,
                           capture_output=True)
            refs = json.load(open(os.path.join(work, 'refs.json'), encoding='utf-8'))
        self.assertEqual({k: (v['file'], v['crate'], v['refs']) for k, v in refs.items()},
                         {sym: ('crates/store/src/a.rs', 'store', {'crates/api/src/b.rs': [7]})})

    def test_a_format_strings_capture_of_a_const_the_file_names_is_a_reference(self):
        # Census 4's ANNOTATION_BEFORE: a test reading the test support const in `"{ANNOTATION_BEFORE}"` alone is one
        # of its users, though the index gives that read no occurrence (the import's leaf has one, at the module's top).
        import json, subprocess, tempfile
        sym = 'rust-analyzer cargo cratarr-store 0.1.0 a/testing/KEEP.'
        fn = 'rust-analyzer cargo cratarr-store 0.1.0 a/other().'
        with tempfile.TemporaryDirectory() as work:
            os.makedirs(os.path.join(work, 'crates', 'listening', 'src'))
            with open(os.path.join(work, 'crates', 'listening', 'src', 'b.rs'), 'w', encoding='utf-8', newline='\n') as f:
                f.write('use fix::{KEEP, other};\n\nfn t() {\n    let _ = format!("{KEEP} {{KEEP}} {other} {n:>4}", n = 1);\n'
                        '    // "{KEEP}" in a comment\n    let c = \'"\';\n    let _ = r#"{KEEP}"#;\n    /* "{KEEP}" /* nested */ "{KEEP}" */\n}\n')
            index = os.path.join(work, 'index.scip')
            with open(index, 'wb') as f:
                f.write(self.document('crates/store/src/a.rs', sym, 3, True) + self.document('crates/store/src/a.rs', fn, 9, True)
                        + self.document('crates/listening/src/b.rs', sym, 0, False)
                        + self.document('crates/listening/src/b.rs', fn, 0, False))
            step = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'steps', 'scip_refs.py')
            subprocess.run([sys.executable, '-I', step, index, work], env={**os.environ, 'CODE_SHAPE_WORK': work}, check=True,
                           capture_output=True)
            refs = json.load(open(os.path.join(work, 'refs.json'), encoding='utf-8'))
        # The capture on line 3 and the raw string's on line 6; not the escaped braces, the comments, nor a function.
        self.assertEqual(refs[sym]['refs'], {'crates/listening/src/b.rs': [0, 3, 6]})
        self.assertEqual(refs[fn]['refs'], {'crates/listening/src/b.rs': [0]})


class TraitTables(unittest.TestCase):
    """The move's extension traits (the owner, 2026-12-17): each owner's methods of a hub become one trait in its crate per
    hub type, implemented for the hub there with their bodies; a call from a crate that sees the trait names it, one from
    below keeps a forwarder in the hub's crate (B1b). An owner that cannot see the hub type is B1b's too."""
    USER = 'crates/store/src/userdata/mod.rs#userdata/UserData#'
    HUB = 'crates/store/src/catalogue/mod.rs#catalogue/Catalogue#'
    TIER = {'core': 2, 'store': 3, 'catalogue': 4, 'index': 4, 'base': 5, 'discography': 5, 'listening': 6, 'app': 9}
    HOMES = {'listening': 'crates/listening/src/app/', 'discography': 'crates/discography/src/app/', 'app': 'crates/app/src/app/'}

    def away(self, method, crate, kind='hub', hub=None, placed_in='store'):
        hub = hub or self.USER
        name = hub.split('/')[-1][:-1]
        return {'method': f'crates/store/src/x.rs#x/impl#[{name}]{method}().', 'type': name, 'type unit': hub,
                'type placed in': placed_in, 'method placed in': crate, 'kind': kind, 'private fields read': '',
                'private methods called': ''}

    def unit(self, method, hub='UserData'):
        return f'crates/store/src/x.rs#x/impl#[{hub}]{method}().'

    def test_a_trait_is_named_for_its_owner_and_its_hub_type_the_user_datas_data(self):
        from mover_tables import trait_name, trait_file
        self.assertEqual(trait_name('listening', 'UserData'), 'ListeningData')
        self.assertEqual(trait_name('file-changes^', 'UserData'), 'FileChangesData')
        self.assertEqual(trait_name('discography', 'Catalogue'), 'DiscographyCatalogue')
        self.assertEqual(trait_name('index', 'Journal'), 'IndexJournal')
        # Where owner and hub are one word, the trait is the hub's extension (the owner, 2026-12-18).
        self.assertEqual(trait_name('catalogue', 'Catalogue'), 'CatalogueExt')
        self.assertEqual(trait_name('library', 'Library'), 'LibraryExt')
        self.assertEqual(trait_name('libraries', 'Library'), 'LibraryExt')
        self.assertEqual(trait_name('data', 'UserData'), 'DataExt')
        self.assertEqual(trait_file('crates/listening/src/app/', 'ListeningData'), 'crates/listening/src/app/listening_data.rs')
        self.assertEqual(trait_file('crates/records/src/app/', 'DiscographyCatalogue'),
                         'crates/records/src/app/discography_catalogue.rs')

    def test_a_crates_home_is_the_folder_most_of_its_own_files_stand_in(self):
        """Its own: in its folder today. Files the plan brings in from another crate are not its home; a crate with none
        (a new one) has no home here (traits: `crates/<crate>/src/`)."""
        from mover_tables import homes
        placed = {'crates/listening/src/app/plays.rs': 'listening', 'crates/listening/src/app/scrobble.rs': 'listening',
                  'crates/listening/src/lib.rs': 'listening', 'crates/store/src/x.rs#x/impl#[UserData]f().': 'listening',
                  'crates/store/src/catalogue/adding.rs': 'discography', 'crates/store/src/catalogue/merging.rs': 'discography',
                  'crates/discography/src/app/discography.rs': 'discography', 'crates/store/src/userdata/mod.rs': 'store',
                  'crates/store/src/accounts.rs': 'accounts'}
        self.assertEqual(homes(placed), {'listening': 'crates/listening/src/app/', 'discography': 'crates/discography/src/app/',
                                         'store': 'crates/store/src/userdata/'})

    def test_each_method_placed_away_with_a_receiver_is_its_owners_traits_a_lift_too(self):
        from mover_tables import traits
        away = [self.away('heard_from', 'listening'), self.away('album_tracks', 'discography', hub=self.HUB),
                self.away('count_play', 'listening^'), self.away('lifted', 'app', kind='lift'),
                self.away('no_self', 'listening'), self.away('apart', 'requests', kind='other')]
        rows, below = traits(away, frozenset({self.unit('no_self')}), self.TIER, self.HOMES)
        self.assertEqual(rows, [
            (self.unit('album_tracks', 'Catalogue'), 'DiscographyCatalogue', 'discography',
             'crates/discography/src/app/discography_catalogue.rs', "discography's methods of Catalogue"),
            (self.unit('count_play'), 'ListeningData', 'listening', 'crates/listening/src/app/listening_data.rs',
             "listening's methods of UserData"),
            (self.unit('heard_from'), 'ListeningData', 'listening', 'crates/listening/src/app/listening_data.rs',
             "listening's methods of UserData"),
            (self.unit('lifted'), 'AppData', 'app', 'crates/app/src/app/app_data.rs', "app's methods of UserData")])
        self.assertEqual(below, [])

    def test_a_renamed_crates_trait_file_is_in_its_folder_as_it_is_today(self):
        """The move renames a crate, never its folder: the mover refuses a trait's file outside it (dry run on dacf8d28a: index's,
        whose folder is library). A renamed crate has a home, its own files; with none, its folder's src."""
        from mover_tables import homes, traits
        today, away = {'listening': 'heard'}, [self.away('heard_from', 'listening')]
        placed = {'crates/heard/src/app/plays.rs': 'listening', 'crates/store/src/x.rs': 'listening'}
        self.assertEqual(homes(placed, today), {'listening': 'crates/heard/src/app/'})
        for home, file in ((homes(placed, today), 'crates/heard/src/app/listening_data.rs'), ({}, 'crates/heard/src/listening_data.rs')):
            self.assertEqual([r[2:4] for r in traits(away, frozenset(), self.TIER, home, today)[0]], [('listening', file)])

    def test_an_owner_that_cannot_see_the_hub_type_is_b1bs_and_no_traits(self):
        from mover_tables import traits
        rows, below = traits([self.away('stamp', 'core'), self.away('peer', 'catalogue', hub=self.HUB, placed_in='index')],
                             frozenset(), self.TIER, self.HOMES)
        self.assertEqual(rows, [])
        self.assertEqual(below, [(self.unit('peer', 'Catalogue'), 'catalogue', 'index', 'its owner cannot see Catalogue (in index)'),
                                 (self.unit('stamp'), 'core', 'store', 'its owner cannot see UserData (in store)')])

    def test_test_support_stays_an_inherent_method_of_its_hub_and_is_no_traits(self):
        """A hub's method in a `testing` module is test support, held back by nothing (the owner, 2026-12-18): it stays
        on its hub as it is, whatever its file's place (B1a dry run on tables 143: pretend_read_for_tests in CatalogueExt)."""
        from mover_tables import traits
        test_support = dict(self.away('x', 'catalogue', hub=self.HUB), method='crates/store/src/x.rs#x/testing/impl#[Catalogue]read_for_tests().')
        rows, below = traits([test_support, self.away('album_tracks', 'discography', hub=self.HUB)], frozenset(), self.TIER, self.HOMES)
        self.assertEqual([r[0] for r in rows], [self.unit('album_tracks', 'Catalogue')])
        self.assertEqual(below, [])

    def test_a_method_parted_from_its_type_with_no_row_is_a_finding(self):
        """An inherent impl lives in its type's crate (the Reference, Implementations): a method ending in another crate
        with neither a trait's row nor a lift's would be cut into an impl that cannot compile there. Whichever of the two
        moves; a type the rules dissolve counts too, as its methods' crate is not where it was."""
        from mover_tables import uncovered
        serve, limit = 'crates/served/src/serve/mod.rs#serve/Serve#', 'crates/domain/src/limit.rs#limit/Limit#'
        ends = {self.HUB: 'store', serve: 'served', limit: 'domain', self.unit('covered', 'Catalogue'): 'index',
                self.unit('parted', 'Catalogue'): 'index', self.unit('beside', 'Catalogue'): 'store',
                self.unit('gone', 'Catalogue'): '-', self.unit('sign_in', 'Serve'): 'accounts^',
                self.unit('exceeded_by', 'Limit'): 'media'}
        methods = [(self.unit(m, 'Catalogue'), self.HUB) for m in ('parted', 'covered', 'beside', 'gone')]
        methods += [(self.unit('sign_in', 'Serve'), serve), (self.unit('exceeded_by', 'Limit'), limit)]
        # A testing or tests module's own type: the cut sends its impl with it, so no finding, while a hub's method there is one.
        support = 'crates/store/src/x.rs#x/testing/'
        ends |= {support + 'Dir#': 'store', support + 'impl#[Dir]new().': 'playlists', support + 'impl#[Catalogue]tag().': 'index'}
        methods += [(support + 'impl#[Dir]new().', support + 'Dir#'), (support + 'impl#[Catalogue]tag().', self.HUB)]
        private = 'crates/base/src/f.rs#f/tests/'
        ends |= {private + 'Dir#': 'app', private + 'impl#[Dir]new().': 'playlists'}
        methods += [(private + 'impl#[Dir]new().', private + 'Dir#')]
        why = 'with no row in traits.tsv or lifts.tsv: an inherent impl cannot leave its type\'s crate'
        self.assertEqual(uncovered(methods, ends.get, frozenset({self.unit('covered', 'Catalogue')})), [
            f'parted: {self.unit("parted", "Catalogue")} goes to index, its type Catalogue is in store, {why}',
            f'parted: {self.unit("exceeded_by", "Limit")} goes to media, its type Limit is in domain, {why}',
            f'parted: {self.unit("sign_in", "Serve")} goes to accounts, its type Serve is in served, {why}',
            f'parted: {support}impl#[Catalogue]tag(). goes to index, its type Catalogue is in store, {why}'])

    def test_a_test_only_method_with_no_unit_of_its_own_goes_with_its_type(self):
        """A method under a test cfg is no unit (unit_edges.py): the plan gives it no row, and the mover's cut takes the impl
        holding it where its self type goes (cut.rs: an impl goes where its self type goes, never on its own). Its file's
        rule places it nowhere, so it is never parted (dry run on 95a0ab328: CopiedBy's on_disk, its type with Disk)."""
        from mover_tables import uncovered
        f = 'crates/gate/src/ports.rs#ports/'
        ty, gated, real = f + 'CopiedBy#', f + 'impl#[`CopiedBy<C>`]on_disk().', f + 'impl#[`CopiedBy<C>`]real().'
        ends = {ty: 'file-changes', gated: 'base', real: 'base'}
        why = 'with no row in traits.tsv or lifts.tsv: an inherent impl cannot leave its type\'s crate'
        self.assertEqual(uncovered([(gated, ty), (real, ty)], ends.get, frozenset(), units=frozenset({ty, real})),
                         [f'parted: {real} goes to base, its type CopiedBy is in file-changes, {why}'])

    def test_two_files_landing_at_one_path_are_a_finding(self):
        """The mover lands a moved file or piece at its crate's folder by its path below its old crate's src, or by its
        place, and refuses two files at one path (dry run on 95a0ab328: incoming's and requests' s2_tests.rs, both to app);
        a module file (mod.rs, lib.rs) it joins with the others there."""
        from mover_tables import clashing_files
        inc, req = 'crates/incoming/src/app/', 'crates/requests/src/app/'
        units = [(inc + 's2_tests.rs', 'incoming', 'app', '9', ''), (req + 's2_tests.rs', 'requests', 'app', '5', ''),
                 (inc + 'x.rs#x/a().', 'incoming', 'app^', '3', ''), (req + 'x.rs#x/b().', 'requests', 'app', '3', ''),
                 (inc + 'e.rs', 'incoming', 'app', '4', ''), (req + 'e.rs', 'requests', 'app', '4', ''),
                 (inc + 'k.rs', 'incoming', 'incoming', '4', ''), (req + 'k.rs', 'requests', 'listening', '4', ''),
                 (inc + 'g.rs', 'incoming', '-', '4', ''), (req + 'g.rs#g/c().', 'requests', '-', '4', ''),
                 # module files the mover joins and declares anew (dry run on 95a0ab328: three app/mod.rs into app)
                 (inc + 'mod.rs#app/m().', 'incoming', 'app', '2', ''), (req + 'mod.rs#app/n().', 'requests', 'app', '2', ''),
                 ('crates/media/src/lib.rs#p().', 'media', 'app', '2', ''), ('crates/incoming/src/lib.rs#q().', 'incoming', 'app', '2', '')]
        found = clashing_files(units, {inc + 'e.rs': 'app/incoming_e.rs'}, {'listening': 'incoming'})
        self.assertEqual(found, [
            f'two files at one path: crates/app/src/app/s2_tests.rs ({inc}s2_tests.rs, {req}s2_tests.rs)',
            f'two files at one path: crates/app/src/app/x.rs ({inc}x.rs, {req}x.rs)',
            f'two files at one path: crates/incoming/src/app/k.rs ({inc}k.rs, {req}k.rs)'])

    def test_a_unit_ends_by_its_own_row_its_place_its_files_or_where_it_is(self):
        """Test support in a `testing` module has no place of its own: the cut takes it with its file. A type the rules
        dissolve is B1b's to dissolve, so in B1a it stands in its crate of today, its methods with it."""
        from mover_tables import ends_in
        f, serve = 'crates/store/src/x.rs', 'crates/served/src/serve/mod.rs'
        final = ends_in([(f + '#x/a().', 'store', 'index', '3', ''), (f, 'store', 'catalogue', '9', '')],
                        {f + '#x/a().': 'store', f + '#x/b().': 'store', f: 'catalogue', serve + '#serve/Serve#': '-', serve + '#serve/gone().': '-'},
                        {f: 'store', serve: 'served', 'crates/core/src/y.rs': 'core'})
        self.assertEqual([final(u) for u in (f + '#x/a().', f + '#x/b().', f + '#x/testing/c().', serve + '#serve/Serve#',
                                             serve + '#serve/gone().', 'crates/core/src/y.rs#y/d().')],
                         ['index', 'store', 'catalogue', 'served', '-', 'core'])

    def test_each_call_of_a_traits_method_is_a_use_where_its_crate_sees_the_trait_else_a_forwarder(self):
        from mover_tables import trait_uses
        pre = 'rust-analyzer cargo fix 0.1.0 '
        refs = {pre + 'x/impl#[UserData]heard_from().': {
                    'file': 'crates/store/src/x.rs', 'line': 3, 'span': [3, 5], 'crate': 'store',
                    'sites': {'crates/base/src/h.rs': [[1, 8, 18]], 'crates/store/src/x.rs': [[8, 12, 22], [30, 8, 18]],
                              'crates/api/src/a.rs': [[2, 4, 14]]}},
                # A test in the store's file: the plan places no test, so its call is neither a use nor a forwarder.
                pre + 'x/tests/heard_from_reads_back().': {'file': 'crates/store/src/x.rs', 'line': 29, 'span': [29, 31],
                                                          'crate': 'store'},
                pre + 'x/impl#[UserData]count_play().': {
                    'file': 'crates/store/src/x.rs', 'line': 7, 'span': [7, 9], 'crate': 'store', 'sites': {}},
                pre + 'h/history().': {'file': 'crates/base/src/h.rs', 'line': 0, 'span': [0, 9], 'crate': 'base'},
                pre + 'a/page().': {'file': 'crates/api/src/a.rs', 'line': 0, 'span': [0, 3], 'crate': 'api'}}
        rows = [(self.unit('heard_from'), 'ListeningData', 'listening', 'crates/listening/src/app/listening_data.rs', ''),
                (self.unit('count_play'), 'ListeningData', 'listening', 'crates/listening/src/app/listening_data.rs', '')]
        placed = {'crates/base/src/h.rs#h/history().': 'base', 'crates/api/src/a.rs#a/page().': 'app',
                  self.unit('count_play'): 'listening', 'crates/store/src/x.rs': 'store'}
        self.assertEqual(trait_uses(refs, rows, placed, self.TIER), [
            ('crates/api/src/a.rs', 2, 4, 2, 14, self.unit('heard_from'), 'use', 'app sees ListeningData (listening)'),
            ('crates/base/src/h.rs', 1, 8, 1, 18, self.unit('heard_from'), 'in_store',
             'base is below ListeningData (listening): a forwarder in the hub\'s crate (B1b)'),
            ('crates/store/src/x.rs', 30, 8, 30, 18, self.unit('heard_from'), 'test',
             "a test's call: it goes where its test goes, the mover's")])


class TestMoves(unittest.TestCase):
    """Where a test goes (the owner, 2026-12-18; a function the plan places nowhere calling traits' methods, directly or
    through such a helper): 0, it stays where its crate already sees every owner it calls; 1 and 1b, the fixtures and the
    raw db access are test support on their hub, no owner's; 2, it moves to its one owner's crate, or to the highest of
    several when that sees the rest; else B1b's, with the reason: sibling owners, an item above or beside, a private one."""
    F = 'crates/store/src/x.rs'
    A = 'crates/app/src/t.rs'
    PRE = 'rust-analyzer cargo fix 0.1.0 '
    TIER = {'store': 3, 'discography': 5, 'listening': 6, 'records': 6, 'app': 9}

    def u(self, d, f=None):
        return f'{f or self.F}#{"t" if f == self.A else "x"}/{d}'

    def run_moves(self):
        from mover_tables import test_moves
        text = {3: '    pub fn heard_from(&self) -> u32 {', 7: '    pub fn album(&self) -> u32 {', 11: '    fn raw_rows(&self) -> u32 {',
                15: '    pub fn health(&self) -> u32 {', 20: '    conn: Connection,', 21: '    cache: Cache,',
                23: '    pub(crate) fn record_for_tests(&self) -> u32 {', 25: '    pub(crate) fn db(&self) -> Writing {',
                27: '    pub fn reads(&self) -> u32 {', 92: '    ArtistId,', 94: '    fn default() -> Self {'}

        def d(desc, line, end=None, refs=None, f=None):
            return self.PRE + desc, {'file': f or self.F, 'line': line, 'span': [line, line if end is None else end],
                                     'crate': 'app' if f == self.A else 'store', 'refs': refs or {}}
        F, A = self.F, self.A
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [31, 37, 44, 53, 58, 63, 70, 79], A: [2]}),
                     d('x/impl#[Catalogue]album().', 7, 9, {F: [38]}),
                     d('x/impl#[UserData]raw_rows().', 11, 13, {F: [43]}),
                     d('x/impl#[UserData]health().', 15, 17, {F: [32, 67]}),
                     d('x/UserData#conn.', 20, refs={F: [59]}), d('x/UserData#cache.', 21, refs={F: [64]}),
                     d('x/impl#[Catalogue]record_for_tests().', 23, 23, {F: [71]}),
                     d('x/impl#[Catalogue]db().', 25, 25, {F: [72]}),
                     d('x/impl#[Catalogue]reads().', 27, 27, {F: [80]}),
                     d('x/ArtistId#', 92, refs={F: [73]}), d('x/impl#[Encoding][Default]default().', 94, refs={F: [74]}),
                     d('x/tests/reads_heard().', 30, 34), d('x/tests/two_owners().', 36, 40),
                     d('x/tests/private_rows().', 42, 46), d('x/tests/via_helper().', 48, 50),
                     d('x/tests/started().', 52, 55, {F: [49]}), d('x/tests/fields().', 57, 60),
                     d('x/tests/cache().', 62, 64), d('x/tests/plain().', 66, 68),
                     d('x/tests/with_fixture().', 69, 76), d('x/tests/siblings().', 78, 80),
                     d('t/tests/in_app().', 1, 3, f=A)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'crates/listening/src/listening_data.rs', ''),
                (self.u('impl#[Catalogue]album().'), 'DiscographyCatalogue', 'discography', 'crates/discography/src/d.rs', ''),
                (self.u('impl#[Catalogue]reads().'), 'RecordsCatalogue', 'records', 'crates/records/src/r.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', self.u('impl#[Catalogue]album().'): 'discography',
                  self.u('impl#[Catalogue]reads().'): 'records', self.u('impl#[UserData]raw_rows().'): 'store',
                  self.u('impl#[UserData]health().'): 'store', self.u('UserData#conn.'): 'store', self.u('UserData#cache.'): 'store',
                  self.u('impl#[Catalogue]record_for_tests().'): 'store', self.u('impl#[Catalogue]db().'): 'store',
                  self.u('ArtistId#'): 'store', self.u('impl#[Encoding][Default]default().'): 'store', F: 'store', A: 'app'}
        support = {self.u('impl#[Catalogue]record_for_tests().'), self.u('impl#[Catalogue]db().')}
        return test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '') if f == F else '', {self.u('UserData#conn.')},
                          support)

    def test_a_test_stays_moves_with_its_owners_or_is_b1bs_and_test_support_is_no_owners(self):
        heard, album, reads = self.u('impl#[UserData]heard_from().'), self.u('impl#[Catalogue]album().'), self.u('impl#[Catalogue]reads().')
        one = 'its moved methods all go to listening'
        self.assertEqual(self.run_moves(), [
            (self.u('tests/in_app().', self.A), self.A, 'stay', 'app', heard, 'app sees every owner it calls'),
            (self.u('tests/cache().'), self.F, 'b1b', '', heard, f"uses {self.u('UserData#cache.')}, private in store"),
            (self.u('tests/fields().'), self.F, 'move', 'listening', heard, one),
            (self.u('tests/private_rows().'), self.F, 'b1b', '', heard,
             f"uses {self.u('impl#[UserData]raw_rows().')}, private in store"),
            (self.u('tests/reads_heard().'), self.F, 'move', 'listening', heard, one),
            (self.u('tests/siblings().'), self.F, 'b1b', '', f'{reads},{heard}', 'sibling owners: listening, records'),
            (self.u('tests/started().'), self.F, 'move', 'listening', heard, one),
            (self.u('tests/two_owners().'), self.F, 'move', 'listening', f'{album},{heard}',
             'the highest of its owners, which sees the rest: discography, listening'),
            (self.u('tests/via_helper().'), self.F, 'move', 'listening', '', one),
            # A fixture and the raw db access are test support: no owner, reachable; a name a macro makes and a
            # trait's method are not judged private.
            (self.u('tests/with_fixture().'), self.F, 'move', 'listening', heard, one)])

    def test_a_moving_test_sharing_a_helper_with_tests_that_stay_is_b1bs(self):
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None, f=None):
            return pre + desc, {'file': f or F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}),
                     d('x/tests/fixture().', 20, 24, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/moves().'), F, 'b1b', '', self.u('impl#[UserData]heard_from().'),
             'shares a helper with tests that stay: ' + self.u('tests/fixture().'))])

    def test_a_moving_test_sharing_a_test_local_const_with_tests_that_stay_is_b1bs(self):
        """A test-local item that is no function (a const, a static, a type) held by tests landing in different crates
        cannot go with all of them either: the moving one is B1b's, as for a shared helper. A production item placed in
        the plan is no such item: a test reaches it by its path."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37, 42]}),
                     d('x/GB.', 7, 7, {F: [43]}),
                     d('x/tests/MUSIC.', 26, 26, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38), d('x/tests/by_path().', 40, 44)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', self.u('GB.'): 'store', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 7: 'pub const GB: u64 = 1;'}
        heard = self.u('impl#[UserData]heard_from().')
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/by_path().'), F, 'move', 'listening', heard, 'its moved methods all go to listening'),
            (self.u('tests/moves().'), F, 'b1b', '', heard, 'shares a helper with tests that stay: ' + self.u('tests/MUSIC.'))])

    def test_a_test_using_an_item_placed_above_its_crate_never_stays(self):
        """A test whose crate sees every owner it calls still cannot stay when an item it uses goes above its crate (B0 dry
        run 7: arrival_row_tests in requests naming intake_card's and arrival_job's items, gone to incoming); nor can one
        calling no trait's method. Each goes to the highest crate of its owners and those items, as a moving one does."""
        from mover_tables import test_moves
        D, pre = 'crates/discography/src/d.rs', self.PRE

        def d(desc, a, b, refs=None, f=D, crate='discography', test=False):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]kept().', 3, 5, {D: [12]}, self.F, 'store'),
                     d('d/KIND.', 3, 3, {D: [13, 17]}),
                     d('d/tests/uses_kind().', 10, 14, test=True), d('d/tests/plain().', 16, 19, test=True)])
        kept = self.u('impl#[UserData]kept().')
        rows = [(kept, 'DiscographyData', 'discography', 'd.rs', '')]
        placed = {kept: 'discography', D + '#d/KIND.': 'listening', D: 'discography', self.F: 'store'}
        text = {3: 'pub const KIND: &str = "k";'}
        why = 'the highest crate of its owners and of the items it uses above its own (the owner, 2026-12-18, by question), ' \
              'which sees the rest: '
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '') if f == D else
                                    '    pub fn kept(&self) -> u32 {'), [
            (D + '#d/tests/plain().', D, 'move', 'listening', '', why + 'listening'),
            (D + '#d/tests/uses_kind().', D, 'move', 'listening', kept, why + 'discography, listening')])

    def test_a_test_using_an_item_placed_in_a_peer_never_stays(self):
        """Peers never use each other (OWN-1): an item gone to a peer of the test's crate is out of its reach as one above
        is (B0 dry run 7: requests' arrival_row_tests naming intake_card's items, gone to incoming, its peer)."""
        from mover_tables import test_moves
        R, pre = 'crates/records/src/r.rs', self.PRE
        refs = {pre + 'r/KIND.': {'file': R, 'line': 3, 'span': [3, 3], 'crate': 'records', 'refs': {R: [12]}},
                pre + 'r/tests/peer().': {'file': R, 'line': 10, 'span': [10, 14], 'crate': 'records', 'test': True, 'refs': {}}}
        placed = {R + '#r/KIND.': 'listening', R: 'records'}
        self.assertEqual(test_moves(refs, [], placed, self.TIER, lambda f, n: 'pub const KIND: &str = "k";' if n == 3 else ''), [
            (R + '#r/tests/peer().', R, 'move', 'listening', '', 'the highest crate of its owners and of the items it uses above '
             'its own (the owner, 2026-12-18, by question), which sees the rest: listening')])

    def test_what_the_cut_cannot_part_is_a_finding(self):
        """A test row of an integration test file (a crate's `tests/`, never cut) that moves, and a tests' module with a
        visibility whose tests land in two crates (other files may name its items: split before the move), are findings:
        neither can wait for B1b, a test whose uses leave its crate's reach moving (B1a dry runs on tables 143 and 144:
        served's schemas_kept.rs, library.rs' switched_off_tests). A private module's tests part; one landing whole is none."""
        from mover_tables import unsplittable
        R, I, pre = 'crates/base/src/r.rs', 'crates/served/tests/kept.rs', self.PRE

        def d(desc, a, b, f=R):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': 'base', 'refs': {}}
        refs = dict([d('r/off_tests/', 9, 30), d('r/off_tests/up().', 10, 14), d('r/off_tests/side().', 16, 19),
                     d('r/off_tests/kept().', 21, 24), d('r/whole_tests/', 39, 50), d('r/whole_tests/a().', 40, 44),
                     d('r/tests/', 59, 70), d('r/tests/b().', 60, 64), d('r/tests/c().', 65, 69),
                     d('kept/opens().', 10, 14, I)])
        text = {9: 'pub mod off_tests {', 39: 'pub mod whole_tests {', 59: 'mod tests {'}
        rows = [(R + '#r/off_tests/up().', R, 'move', 'app', '', ''), (R + '#r/off_tests/side().', R, 'move', 'playlists', '', ''),
                (R + '#r/off_tests/kept().', R, 'stay', 'base', '', ''), (R + '#r/whole_tests/a().', R, 'move', 'app', '', ''),
                (R + '#r/tests/b().', R, 'move', 'app', '', ''), (R + '#r/tests/c().', R, 'stay', 'base', '', ''),
                (I + '#kept/opens().', I, 'move', 'playlists', '', '')]
        self.assertEqual(unsplittable(rows, refs, lambda f, n: text.get(n, '') if f == R else ''), [
            f'unsplittable: {I}#kept/opens(). moves to playlists from an integration test file, which the cut does not part',
            f"unsplittable: the tests of {R}#r/off_tests/, a tests' module with a visibility, land in app, base, playlists: "
            'split it before the move'])

    def test_a_visible_tests_module_other_files_name_is_a_finding(self):
        """Its tests landing in one crate, a tests' module with a visibility whose items other files name still cannot be
        moved by the cut (dry run at 474f21121: discover.rs' missing_tests): split it before the move. Only a test's own
        module counts: a public production module holding a private tests module is none (shape at 474f21121: run::cost)."""
        from mover_tables import unsplittable
        R, O, pre = 'crates/records/src/app/discover.rs', 'crates/playing/src/app/p_tests.rs', self.PRE

        def d(desc, a, b, refs=None, test=False):
            return pre + desc, {'file': R, 'line': a, 'span': [a, b], 'crate': 'records', 'test': test, 'refs': refs or {}}
        refs = dict([d('app/discover/missing_tests/', 9, 30), d('app/discover/missing_tests/holder_of().', 10, 14, {O: [5]}),
                     d('app/discover/missing_tests/a().', 20, 24, test=True),
                     d('app/discover/cost/', 39, 70), d('app/discover/cost/measured().', 40, 44, {O: [7]}),
                     d('app/discover/cost/tests/', 59, 69), d('app/discover/cost/tests/b().', 60, 64, test=True)])
        rows = [(R + '#app/discover/missing_tests/a().', R, 'move', 'discover', '', ''),
                (R + '#app/discover/cost/tests/b().', R, 'stay', 'records', '', '')]
        text = {9: 'pub mod missing_tests {', 39: 'pub mod cost {', 59: 'mod tests {'}
        self.assertEqual(unsplittable(rows, refs, lambda f, n: text.get(n, '')), [
            f"unsplittable: {R}#app/discover/missing_tests/, a tests' module with a visibility, holds items other files name: "
            "split it before the move, those into its parent's testing module"])

    def test_a_moving_test_sharing_a_private_testing_modules_helper_with_tests_that_stay_is_b1bs(self):
        """A `testing` module that is no public test-utils one (`pub(crate)`, under `cfg(test)`) holds helpers as a tests
        module does (B1a dry run on tables 143: track_intake's), a const or a type as a fn: the test moving away from one
        is B1b's, as for a tests module's helper. Public test support (`testing`) holds it back nowhere."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}),
                     d('x/testing/FIXTURE.', 20, 20, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 18: '#[cfg(test)]', 19: 'pub(crate) mod testing {',
                20: '    pub const FIXTURE: u8 = 1;'}
        heard = self.u('impl#[UserData]heard_from().')
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, ''), testing=frozenset()), [
            (self.u('tests/moves().'), F, 'b1b', '', heard, 'shares a helper with tests that stay: ' + self.u('testing/FIXTURE.'))])
        self.assertEqual([r[2] for r in test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, ''),
                                                   testing=frozenset({self.u('testing/FIXTURE.')}))], ['move'])

    def test_a_variant_is_placed_where_its_enum_is(self):
        """An enum's variant (`Kind#Genre#`) goes where its enum goes, as a member with its type (tables 130)."""
        from mover_tables import test_moves
        R, pre = 'crates/records/src/r.rs', self.PRE
        refs = {pre + 'r/Kind#Genre#': {'file': R, 'line': 4, 'span': [4, 4], 'crate': 'records', 'refs': {R: [12]}},
                pre + 'r/tests/variant().': {'file': R, 'line': 10, 'span': [10, 14], 'crate': 'records', 'test': True, 'refs': {}}}
        placed = {R + '#r/Kind#': 'app', R: 'records'}
        self.assertEqual(test_moves(refs, [], placed, self.TIER, lambda f, n: '    Genre,' if n == 4 else ''), [
            (R + '#r/tests/variant().', R, 'move', 'app', '', 'the highest crate of its owners and of the items it uses above '
             'its own (the owner, 2026-12-18, by question), which sees the rest: app')])

    def test_a_member_is_placed_where_its_type_is(self):
        """A field or member has no placed row of its own: it goes where its type goes (B0 dry run 7: arrival_row_tests
        naming intake_card's Check#state and Row#check, gone to incoming with their types)."""
        from mover_tables import test_moves
        R, pre = 'crates/records/src/r.rs', self.PRE
        refs = {pre + 'r/Check#state.': {'file': R, 'line': 4, 'span': [4, 4], 'crate': 'records', 'refs': {R: [12]}},
                pre + 'r/tests/field().': {'file': R, 'line': 10, 'span': [10, 14], 'crate': 'records', 'test': True, 'refs': {}}}
        placed = {R + '#r/Check#': 'app', R: 'records'}
        self.assertEqual(test_moves(refs, [], placed, self.TIER, lambda f, n: '    pub state: u8,' if n == 4 else ''), [
            (R + '#r/tests/field().', R, 'move', 'app', '', 'the highest crate of its owners and of the items it uses above '
             'its own (the owner, 2026-12-18, by question), which sees the rest: app')])

    def test_a_moving_test_sharing_a_helper_with_a_b1b_test_is_b1bs(self):
        """A B1b test stays in its file until B1b decides (and B0 keeps it there): a moving test sharing a test-local helper
        with it would need the helper in two places, as with a test that stays (B0 dry run 6: `opened_after`)."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [32, 37]}),
                     d('x/impl#[UserData]kept_at().', 8, 10, {F: [33]}),
                     d('x/tests/MUSIC.', 26, 26, {F: [31, 36]}),
                     d('x/tests/held().', 30, 34), d('x/tests/moves().', 35, 38)])
        heard, kept = self.u('impl#[UserData]heard_from().'), self.u('impl#[UserData]kept_at().')
        rows = [(heard, 'ListeningData', 'listening', 'l.rs', ''), (kept, 'RecordsData', 'records', 'r.rs', '')]
        placed = {heard: 'listening', kept: 'records', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 8: '    pub fn kept_at(&self) -> u32 {'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/held().'), F, 'b1b', '', f'{heard},{kept}', 'sibling owners: listening, records'),
            (self.u('tests/moves().'), F, 'b1b', '', heard, 'shares a helper with tests that stay: ' + self.u('tests/MUSIC.'))])

    def test_test_support_is_reachable_only_where_the_landing_crate_sees_its_crate(self):
        """Test support (a `testing` module's helper) is reached through the dev-dependency on its crate: a test landing in
        a crate that cannot see that crate (a sibling) is B1b's."""
        from mover_tables import test_moves
        R, pre = 'crates/records/src/r.rs', self.PRE

        def d(desc, a, b, refs=None, f=R, crate='records'):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {R: [33, 37]}, self.F, 'store'),
                     d('r/testing/gb().', 10, 12, {R: [32]}),
                     d('r/tests/needs_gb().', 30, 34), d('r/tests/plain().', 36, 38)])
        heard = self.u('impl#[UserData]heard_from().')
        rows = [(heard, 'ListeningData', 'listening', 'l.rs', '')]
        placed = {heard: 'listening', self.F: 'store', R: 'records'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 10: '    pub fn gb() -> u64 {'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, ''), testing={R + '#r/testing/gb().'}), [
            (R + '#r/tests/needs_gb().', R, 'b1b', '', heard,
             f'uses test support {R}#r/testing/gb()., in records, which listening cannot see'),
            (R + '#r/tests/plain().', R, 'move', 'listening', heard, 'its moved methods all go to listening')])

    def test_test_support_in_a_test_only_crate_that_depends_on_none_is_seen_from_every_crate(self):
        """A test-only crate depending on no crate (cratarr-test-utils) is no tier's: a dev-dependency on it closes no loop,
        so its support holds no test back (95a0ab328: the_shared_rule_is_one, B1b for `code::file()`)."""
        from mover_tables import test_moves
        R, T, pre = 'crates/records/src/r.rs', 'crates/test-utils/src/code.rs', self.PRE

        def d(desc, a, b, refs=None, f=R, crate='records'):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {R: [33]}, self.F, 'store'),
                     d('code/file().', 10, 12, {R: [32]}, T, 'test-utils'), d('r/tests/needs_file().', 30, 34)])
        heard = self.u('impl#[UserData]heard_from().')
        rows = [(heard, 'ListeningData', 'listening', 'l.rs', '')]
        placed = {heard: 'listening', self.F: 'store', R: 'records'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 10: 'pub fn file() -> String {'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, ''), testing={T + '#code/file().'},
                                    open_crates=frozenset({'test-utils'})), [
            (R + '#r/tests/needs_file().', R, 'move', 'listening', heard, 'its moved methods all go to listening')])

    def test_a_const_inside_a_test_body_is_that_tests_own_and_holds_no_other(self):
        """A const declared inside a function's body is that function's alone (the index files same-named ones under one
        module-level symbol, so they look shared): it holds no test back and is never promoted."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}),
                     d('x/tests/G1.', 31, 31, {F: [32, 37]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 31: '        const G1: i64 = 1;'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/moves().'), F, 'move', 'listening', self.u('impl#[UserData]heard_from().'),
             'its moved methods all go to listening')])

    def test_a_module_a_member_or_test_support_already_in_a_testing_module_holds_no_test(self):
        """No shared test-local item: a module (a path, no item), a type's field (it goes with its type), or an item
        already in a `testing` module (test support, reached as it is)."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}),
                     d('x/tests/', 25, 60, {F: [31, 36]}), d('x/tests/Fx#cat.', 26, 26, {F: [31, 36]}),
                     d('x/testing/KEPT.', 27, 27, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {'}
        heard = self.u('impl#[UserData]heard_from().')
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/moves().'), F, 'move', 'listening', heard, 'its moved methods all go to listening')])

    def test_a_pub_fn_in_a_pub_test_utils_module_is_public_test_support(self):
        """The codebase's own pattern: `#[cfg(any(test, feature = "test-utils"))] pub mod testing`, reached from another
        crate through its dev-dependency with that feature. A private `mod tests` is not."""
        from mover_tables import public_testing
        F, pre = self.F, self.PRE
        refs = {pre + 'x/testing/': {'file': F, 'line': 21, 'span': [19, 30]},
                pre + 'x/testing/music().': {'file': F, 'line': 22, 'span': [22, 23]},
                pre + 'x/testing/hidden().': {'file': F, 'line': 24, 'span': [24, 25]},
                pre + 'x/tests/': {'file': F, 'line': 41, 'span': [40, 50]},
                pre + 'x/tests/album().': {'file': F, 'line': 42, 'span': [42, 43]}}
        text = {19: '#[cfg(any(test, feature = "test-utils"))]', 20: '/// Builders for tests elsewhere.', 21: 'pub mod testing {',
                22: '    pub fn music() -> Music {', 24: '    fn hidden() -> u32 {', 40: '#[cfg(test)]', 41: 'mod tests {',
                42: '    pub fn album() -> Album {'}
        self.assertEqual(public_testing(refs, lambda f, n: text.get(n, '')), frozenset({self.u('testing/music().')}))

    def test_every_pub_item_in_a_test_utils_module_is_public_test_support(self):
        """A type or const in a module gated for tests elsewhere (`stand_ins`, used by many crates) is test support as a
        fn there is: reached through the dev-dependency, never promoted."""
        from mover_tables import public_testing
        F, pre = self.F, self.PRE
        refs = {pre + 'x/stand_ins/': {'file': F, 'line': 21, 'span': [19, 30]},
                pre + 'x/stand_ins/Asked#': {'file': F, 'line': 22, 'span': [22, 23]},
                pre + 'x/stand_ins/LIMIT.': {'file': F, 'line': 24, 'span': [24, 24]},
                pre + 'x/stand_ins/Hidden#': {'file': F, 'line': 25, 'span': [25, 25]},
                # A `pub mod tests` gated the same way is such a module too, whatever its name.
                pre + 'x/tests/': {'file': F, 'line': 41, 'span': [40, 50]},
                pre + 'x/tests/FLAC.': {'file': F, 'line': 42, 'span': [42, 42]}}
        text = {19: '#[cfg(any(test, feature = "test-utils"))]', 21: 'pub mod stand_ins {', 22: '    pub struct Asked {',
                24: '    pub const LIMIT: u32 = 3;', 25: '    struct Hidden;',
                40: '#[cfg(any(test, feature = "test-utils"))]', 41: 'pub mod tests {', 42: '    pub const FLAC: &str = "flac";'}
        self.assertEqual(public_testing(refs, lambda f, n: text.get(n, '')),
                         frozenset({self.u('stand_ins/Asked#'), self.u('stand_ins/LIMIT.'), self.u('tests/FLAC.')}))

    def test_a_helper_that_is_public_test_support_holds_no_test_back(self):
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}), d('x/testing/fixture().', 20, 24, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33), d('x/tests/moves().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, ''), testing={self.u('testing/fixture().')}), [
            (self.u('tests/moves().'), F, 'move', 'listening', self.u('impl#[UserData]heard_from().'),
             'its moved methods all go to listening')])

    def test_public_test_support_stays_on_its_hub_even_when_it_calls_a_traits_method(self):
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [21]}), d('x/testing/built().', 20, 24)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: '', testing={self.u('testing/built().')}), [
            (self.u('testing/built().'), F, 'stay', 'store', self.u('impl#[UserData]heard_from().'),
             "test support on its hub, no owner's")])

    def test_a_pub_test_utils_module_declared_in_its_parents_file_is_public_test_support_too(self):
        from mover_tables import public_testing
        pre, fence = self.PRE, 'crates/store/src/x/fence.rs'
        refs = {pre + 'x/fence/': {'file': fence, 'line': 0, 'span': [0, 50]},
                pre + 'x/fence/impl#[`Fenced<\'_>`]seen().': {'file': fence, 'line': 5, 'span': [5, 7]}}
        text = {(fence, 0): '//! What a part may read and write.', (fence, 5): '    pub fn seen(&self) -> Seen {'}
        parent = {'crates/store/src/x.rs': ['', '#[cfg(any(test, feature = "test-utils"))]', 'pub mod fence;']}
        self.assertEqual(public_testing(refs, lambda f, n: text.get((f, n), ''), parent.get),
                         frozenset({fence + '#x/fence/impl#[`Fenced<\'_>`]seen().'}))

    def test_a_test_using_an_item_above_its_crate_moves_to_the_highest_crate_of_its_owners_and_those_items(self):
        """The owner, 2026-12-18, by question ("adopt it in B1a"): a test's highest owner counts the crates of the items it
        uses above its own crate too; a test building a whole app is an integration test, at home where all it needs is."""
        from mover_tables import test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': True, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [31, 36]}), d('x/impl#[Serve]refresh().', 10, 12, {F: [32]}),
                     d('x/tests/whole().', 30, 33), d('x/tests/alone().', 35, 38)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', self.u('impl#[Serve]refresh().'): 'app', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 10: '    pub fn refresh(&self) {'}
        heard = self.u('impl#[UserData]heard_from().')
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, lambda f, n: text.get(n, '')), [
            (self.u('tests/alone().'), F, 'move', 'listening', heard, 'its moved methods all go to listening'),
            (self.u('tests/whole().'), F, 'move', 'app', heard,
             'the highest crate of its owners and of the items it uses above its own (the owner, 2026-12-18, by question), '
             'which sees the rest: app, listening')])

    def test_a_private_item_exported_for_tests_holds_no_test_back_and_gets_a_forwarder_row(self):
        """The owner, 2026-12-18, by question ("adopt, these four"): a private item named in rules/test-exports.tsv is
        reachable from tests through a pub forwarder in its module's pub test-utils module; production visibility stays."""
        from mover_tables import test_exports, test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': True, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [31]}), d('x/GONE_KEEP_SECS.', 8, 8, {F: [32]}),
                     d('x/tests/kept().', 30, 33)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', self.u('GONE_KEEP_SECS.'): 'store', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 8: 'pub(crate) const GONE_KEEP_SECS: i64 = 24 * 3600;'}
        line_of = lambda f, n: text.get(n, '')
        heard, gone = self.u('impl#[UserData]heard_from().'), self.u('GONE_KEEP_SECS.')
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, line_of)[0][2:5], ('b1b', '', heard))
        self.assertEqual(test_moves(refs, rows, placed, self.TIER, line_of, exported={gone}), [
            (self.u('tests/kept().'), F, 'move', 'listening', heard, 'its moved methods all go to listening')])
        self.assertEqual(test_exports(refs, {gone: 'the rule'}, placed, line_of, frozenset()), [
            (gone, 'store', 'pub(crate)', 'pub(crate)',
             'test-visible through a pub forwarder in x/testing/, a new pub test-utils module (`pub use` cannot widen it): '
             'the rule', 'forwarder', 'x::testing')])

    def test_a_private_helper_holding_a_test_back_is_promoted_with_its_own_helpers(self):
        """The owner, 2026-12-18 ("promote now, in B1a"): a private test helper shared by tests landing in different crates
        becomes pub test support in its parent's pub testing module (a new one where there is none), with the private
        helpers it calls; its tests are then placed as if it were reachable."""
        from mover_tables import promote, test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None, test=False):  # the index marks test fns only
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}), d('x/tests/', 18, 60),
                     d('x/tests/fixture().', 20, 24, {F: [31, 36]}), d('x/tests/inner().', 26, 27, {F: [22]}),
                     d('x/tests/stays().', 30, 33, test=True), d('x/tests/moves().', 35, 38, test=True)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 18: 'mod tests {', 20: '    fn fixture() -> Music {',
                26: '    pub(super) fn inner() -> u32 {'}
        line_of = lambda f, n: text.get(n, '')
        moves, support = promote(lambda t: test_moves(refs, rows, placed, self.TIER, line_of, testing=t), refs, frozenset(),
                                 line_of, frozenset())
        self.assertEqual(moves, [(self.u('tests/moves().'), F, 'move', 'listening', self.u('impl#[UserData]heard_from().'),
                                  'its moved methods all go to listening'),
                                 (self.u('tests/stays().'), F, 'stay', 'store', '', "calls no trait's method: it stays where it is")])
        why = 'test support, promoted (the owner, 2026-12-18): into x/testing/, a new pub test-utils module'
        self.assertEqual(support, [(self.u('tests/fixture().'), 'store', 'private', 'pub', why, 'promoted', 'x::testing'),
                                   (self.u('tests/inner().'), 'store', 'pub(super)', 'pub', why, 'promoted', 'x::testing')])

    def test_a_promoted_helper_calls_its_modules_own_private_items_as_they_are(self):
        """A promoted helper lands in its parent's testing module, a child of that parent: the parent's private items (and its
        ancestors') are in its reach as they are (Rust's privacy), so one of them it calls is not promoted with it, though
        test-only (B0 dry run 6: `UserData::db()`, called by `opened_after` and `review`)."""
        from mover_tables import promote, test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None, test=False):  # the index marks test fns only
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}), d('x/impl#[UserData]db().', 9, 10, {F: [21]}),
                     d('x/tests/', 18, 60), d('x/tests/fixture().', 20, 24, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33, test=True), d('x/tests/moves().', 35, 38, test=True)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 8: '    #[cfg(test)]', 9: '    fn db(&self) -> &Connection {',
                18: 'mod tests {', 20: '    fn fixture() -> Music {'}
        line_of = lambda f, n: text.get(n, '')
        _moves, support = promote(lambda t: test_moves(refs, rows, placed, self.TIER, line_of, testing=t), refs, frozenset(),
                                  line_of, frozenset())
        self.assertEqual([r[0] for r in support], [self.u('tests/fixture().')])

    def test_a_promotion_that_frees_no_test_is_none(self):
        """A shared test-local item whose moving test lands in a crate that cannot see the item's (a sibling) is not
        promoted: as test support it would still be out of reach, so the test stays B1b's and no support row is made."""
        from mover_tables import promote, test_moves
        R, pre = 'crates/records/src/r.rs', self.PRE

        def d(desc, a, b, refs=None, test=False, f=R, crate='records'):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {R: [37]}, f=self.F, crate='store'), d('r/tests/', 18, 60),
                     d('r/tests/MUSIC.', 20, 20, {R: [31, 36]}, test=True),
                     d('r/tests/stays().', 30, 33, test=True), d('r/tests/moves().', 35, 38, test=True)])
        heard = self.u('impl#[UserData]heard_from().')
        rows = [(heard, 'ListeningData', 'listening', 'l.rs', '')]
        placed = {heard: 'listening', self.F: 'store', R: 'records'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 18: 'mod tests {', 20: '    const MUSIC: &str = "m";'}
        line_of = lambda f, n: text.get(n, '')
        moves, support = promote(lambda t: test_moves(refs, rows, placed, self.TIER, line_of, testing=t), refs, frozenset(),
                                 line_of, frozenset())
        self.assertEqual(support, [])
        self.assertEqual(moves[0][:4], (R + '#r/tests/moves().', R, 'b1b', ''))

    def test_a_promoted_method_of_a_test_local_type_promotes_its_type_too(self):
        """A promoted method stays a method, in an `impl` block in the testing module; where its type is declared in the
        tests module, the type is promoted with it, else the testing module holds an impl of a type it cannot see."""
        from mover_tables import promote, test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None, test=False):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}), d('x/tests/', 14, 60),
                     d('x/tests/World#', 16, 17), d('x/tests/impl#[World]pick().', 20, 24, {F: [31, 36]}),
                     d('x/tests/stays().', 30, 33, test=True), d('x/tests/moves().', 35, 38, test=True)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        text = {3: '    pub fn heard_from(&self) -> u32 {', 14: 'mod tests {', 16: '    struct World {', 20: '        fn pick(&self) {'}
        line_of = lambda f, n: text.get(n, '')
        _moves, support = promote(lambda t: test_moves(refs, rows, placed, self.TIER, line_of, testing=t), refs, frozenset(),
                                  line_of, frozenset())
        why = 'test support, promoted (the owner, 2026-12-18): into x/testing/, a new pub test-utils module'
        self.assertEqual(support, [(self.u('tests/World#'), 'store', 'private', 'pub', why, 'promoted', 'x::testing'),
                                   (self.u('tests/impl#[World]pick().'), 'store', 'private', 'pub', why, 'promoted', 'x::testing')])

    def test_a_forwarder_of_a_method_is_a_free_fn_named_for_its_type(self):
        from mover_tables import test_exports
        F, pre = 'crates/store/src/journal.rs', self.PRE
        refs = {pre + 'journal/impl#[Journal]db().': {'file': F, 'line': 4, 'span': [4, 6], 'crate': 'store'}}
        u = F + '#journal/impl#[Journal]db().'
        row = test_exports(refs, {u: 'w'}, {u: 'store'}, lambda f, n: '    pub(crate) fn db(&self) -> Held {', frozenset())[0]
        self.assertEqual(row[5:], ('forwarder', 'journal::testing, as journal_db'))

    def test_a_crate_every_package_names_in_its_dev_dependencies_alone_is_test_only(self):
        """cratarr-test-utils: only tests use it, so its pub API is test support as it is, reached through the
        dev-dependency with no feature; nothing in it is promoted (gating it would break every crate's tests)."""
        from mover_tables import test_only_crates
        manifests = {'test-utils': '[package]\nname = "cratarr-test-utils"\n[dependencies]\nts-rs = { workspace = true }\n',
                     'store': '[dependencies]\ncratarr-core.workspace = true\n[dev-dependencies]\ncratarr-test-utils.workspace = true\n',
                     'app': '[dependencies]\ncratarr-store.workspace = true\n[dev-dependencies]\ncratarr-test-utils.workspace = true\n'
                            'cratarr-core = { workspace = true, features = ["test-utils"] }\n',
                     'core': '[dependencies]\n'}
        self.assertEqual(test_only_crates(manifests), frozenset({'test-utils'}))
        # one depending on no crate is seen from every crate; one that depends on a crate is not
        from mover_tables import open_test_crates
        self.assertEqual(open_test_crates(manifests), frozenset({'test-utils'}))
        manifests['test-utils'] += 'cratarr-core.workspace = true\n'
        self.assertEqual(open_test_crates(manifests), frozenset())

    def test_a_promoted_row_in_a_test_only_crate_is_refused(self):
        from mover_tables import promoted_in_test_crates
        rows = [('crates/test-utils/src/code.rs#code/production().', 'test-utils', 'pub', 'pub', 'w', 'promoted', 'code::testing'),
                ('crates/store/src/x.rs#x/tests/f().', 'store', 'private', 'pub', 'w', 'promoted', 'x::testing')]
        self.assertEqual(promoted_in_test_crates(rows, frozenset({'test-utils'})),
                         ['support: a promoted row in a test-only crate (test-utils): crates/test-utils/src/code.rs#code/production().'])

    def test_an_item_is_test_only_under_a_test_cfg_on_it_its_impl_or_its_module(self):
        """Promoted are test-only items alone: a test cfg on the item's own attributes, on its impl block's, or on its
        module's (its `mod`'s, or the file's `#![cfg(test)]`). Another item's cfg above it, past a blank line, is not
        its own: `moment::now_secs()` sat under `PINNED`'s and production calls it."""
        from mover_tables import under_test_cfg
        import re
        lines = {'m.rs': ['#[cfg(any(test, feature = "test-utils"))]', 'pub static PINNED: i64 = 0;', '',
                          'pub fn now_secs() -> i64 {', '    0', '}', '',
                          '#[cfg(test)]', 'impl Catalogue {', '    /// Built for tests.', '    pub fn tag(&self) {}', '}', '',
                          'impl Catalogue {', '    #[cfg(any(test, feature = "test-utils"))]', '    pub fn db(&self) {}',
                          '    pub fn open(&self) {}', '}', '',
                          '#[cfg(test)]', 'mod fixtures {', '    pub fn music() {}', '}',
                          '#[cfg(not(test))]', 'fn real() {}'],
                 't.rs': ['//! Fixtures.', '#![cfg(test)]', '', 'pub fn built() {}']}
        line_of = lambda f, n: lines[f][n] if 0 <= n < len(lines[f]) else ''
        self.assertEqual([n for n in range(len(lines['m.rs'])) if under_test_cfg('m.rs', n, line_of)
                          and re.match(r'\s*(pub )?(static|fn)', lines['m.rs'][n])], [1, 10, 15, 21])
        self.assertTrue(under_test_cfg('t.rs', 3, line_of))

    def test_a_place_under_a_private_module_goes_to_the_nearest_reachable_testing_module(self):
        """A testing module under a private parent is out of other crates' reach for a free item (a fn, const, static or
        type, named by its path; a test-local type's impl goes with its type): its promoted or forwarder row goes to the
        nearest ancestor's `testing` whose whole path is pub, never opening a private parent; such a place is refused.
        A method of a type declared elsewhere is reached through its type, whatever module its impl sits in: it stays."""
        from mover_tables import lift_places, module_public, private_places
        files = {'crates/store/src/lib.rs': ['pub mod catalogue;', 'mod journal;'],
                 'crates/store/src/catalogue/mod.rs': ['mod index_log;', 'pub(crate) mod parts;', 'pub mod records;',
                                                       '#[cfg(any(test, feature = "test-utils"))]', 'pub mod testing {', '}'],
                 'crates/store/src/catalogue/parts/mod.rs': ['pub mod identify;']}
        public = lambda crate, segs: module_public(files.get, crate, segs)
        self.assertTrue(public('store', ('catalogue',)))
        self.assertFalse(public('store', ('catalogue', 'parts')))
        self.assertTrue(public('store', ('catalogue', 'records')))
        self.assertFalse(public('store', ('journal',)))
        L, G = 'c.rs#catalogue/index_log/tests/', 'c.rs#catalogue/parts/'
        u1, u2, u4, u5, u6 = L + 'Library#', G + 'identify/GONE_KEEP_SECS.', 'j.rs#journal/impl#[Journal]db().', \
            G + 'folders/impl#[Catalogue]tag_for_tests().', L + 'impl#[Library]track().'
        rows = [(u1, 'store', 'private', 'pub', 'test support, promoted: into catalogue/index_log/testing/', 'promoted',
                 'catalogue::index_log::testing'),
                (u2, 'store', 'pub(crate)', 'pub(crate)', 'w', 'forwarder', 'catalogue::parts::identify::testing'),
                ('u3', 'store', 'private', 'pub', 'w', 'promoted', 'catalogue::records::testing'),
                (u4, 'store', 'private', 'pub', 'w', 'forwarder', 'journal::testing, as journal_db'),
                (u5, 'store', 'private', 'pub', 'w', 'promoted', 'catalogue::parts::folders::testing'),
                (u6, 'store', 'private', 'pub', 'w', 'promoted', 'catalogue::index_log::testing'),
                ('c', 'base', 'without it', 'dep', 'w', 'dev-dependency', '')]
        self.assertEqual(private_places(rows, public), [
            f'support: a free item under a private module: {u1} in catalogue::index_log::testing',
            f'support: a free item under a private module: {u2} in catalogue::parts::identify::testing',
            f'support: a free item under a private module: {u4} in journal::testing, as journal_db',
            f'support: a free item under a private module: {u6} in catalogue::index_log::testing'])
        lifted = lift_places(rows, public)
        self.assertEqual([r[6] for r in lifted], ['catalogue::testing', 'catalogue::testing', 'catalogue::records::testing',
                                                  'testing, as journal_db', 'catalogue::parts::folders::testing',
                                                  'catalogue::testing', ''])
        self.assertEqual(lifted[0][4], 'test support, promoted: into catalogue/index_log/testing/; placed in catalogue::testing: '
                                       'catalogue::index_log is private, out of other crates\' reach')
        self.assertEqual(private_places(lifted, public), [])

    def test_a_gated_fixture_outside_a_testing_module_is_support_for_the_dev_dependency(self):
        """`Turn::for_tests`, gated in its type's own impl: a crate whose moved tests use it needs the feature, though no
        helper calling it is promoted (the check on a tree with the helpers promoted lost that row)."""
        from mover_tables import gated_support
        F, pre = self.F, self.PRE
        refs = {pre + 'x/impl#[Turn]for_tests().': {'file': F, 'line': 4, 'span': [2, 6]},
                pre + 'x/impl#[Turn]held().': {'file': F, 'line': 8, 'span': [8, 9]},
                pre + 'x/impl#[Turn]own().': {'file': F, 'line': 12, 'span': [11, 13]},
                pre + 'x/impl#[Turn]quiet().': {'file': F, 'line': 16, 'span': [15, 17]}}
        text = {1: 'impl Turn {', 2: '    /// For a test.', 3: '    #[cfg(any(test, feature = "test-utils"))]',
                4: '    pub fn for_tests() -> Self {', 6: '    }', 8: '    pub fn held(&self) {', 9: '    }',
                11: '    #[cfg(test)]', 12: '    pub fn own() {', 13: '    }',
                15: '    #[cfg(any(test, feature = "test-utils"))]', 16: '    fn quiet() {', 17: '    }', 18: '}'}
        self.assertEqual(gated_support(refs, lambda f, n: text.get(n, '')), frozenset({self.u('impl#[Turn]for_tests().')}))

    def test_a_test_only_crates_dev_dependency_takes_no_feature(self):
        from mover_tables import dev_features
        F, pre = 'crates/test-utils/src/code.rs', self.PRE
        refs = {pre + 'code/production().': {'file': F, 'line': 3, 'span': [3, 5], 'crate': 'test-utils',
                                             'refs': {self.F: [31]}},
                pre + 'x/tests/moves().': {'file': self.F, 'line': 30, 'span': [30, 33], 'crate': 'store'}}
        moves = [(self.u('tests/moves().'), self.F, 'move', 'listening', '', '')]
        cargo = {'listening': '[dev-dependencies]\ncratarr-test-utils.workspace = true\n', 'base': None}
        self.assertEqual(dev_features(refs, moves, {F + '#code/production().'}, cargo.get, frozenset({'test-utils'})), [])
        cargo['listening'] = '[dependencies]\n'
        self.assertEqual(dev_features(refs, moves, {F + '#code/production().'}, cargo.get, frozenset({'test-utils'})), [
            ('crates/listening/Cargo.toml', 'listening', 'without it', 'cratarr-test-utils dev-dependency',
             "its moved tests use test-utils's test support: " + F + '#code/production().', 'dev-dependency', '')])

    def test_a_renamed_crates_dev_dependencies_are_its_manifests_of_today(self):
        """Its Cargo.toml is in its folder as it is today, and its own test support is no other crate's: a test going to the
        renamed crate from another needs a dev-dependency for what it uses elsewhere, never on the crate itself."""
        from mover_tables import dev_features
        F, pre, G = 'crates/gate/src/turn.rs', self.PRE, 'crates/core/src/db.rs'
        refs = {pre + 'turn/for_tests().': {'file': F, 'line': 3, 'span': [3, 5], 'crate': 'gate', 'refs': {self.F: [31]}},
                pre + 'db/bare().': {'file': G, 'line': 3, 'span': [3, 5], 'crate': 'core', 'refs': {self.F: [32]}},
                pre + 'x/tests/moves().': {'file': self.F, 'line': 30, 'span': [30, 33], 'crate': 'store'}}
        moves = [(self.u('tests/moves().'), self.F, 'move', 'file-changes', '', '')]
        used, today = {F + '#turn/for_tests().', G + '#db/bare().'}, {'file-changes': 'gate'}
        cargo = {'gate': '[dependencies]\n'}
        self.assertEqual(dev_features(refs, moves, used, cargo.get, today=today), [
            ('crates/gate/Cargo.toml', 'file-changes', 'without it', 'cratarr-core dev-dependency, features ["test-utils"]',
             "its moved tests use core's test support: " + G + '#db/bare().', 'dev-dependency', '')])
        cargo['gate'] = '[dev-dependencies]\ncratarr-core = { workspace = true, features = ["test-utils"] }\n'
        self.assertEqual(dev_features(refs, moves, used, cargo.get, today=today), [])

    def test_a_lifted_test_helper_building_its_type_is_a_finding(self):
        """A method building its type stays with it (the owner, 2026-12-17), test support following its users too: the mover
        refuses to lift one (dry run on dacf8d28a: Soulseek's holding_for_tests). A path through Self is no building."""
        from mover_tables import lifts_building
        pre = self.PRE
        refs = {pre + 'x/impl#[Turn]held().': {'file': self.F, 'line': 1, 'span': [1, 3]},
                pre + 'x/impl#[Turn]made().': {'file': self.F, 'line': 5, 'span': [5, 7]}}
        text = {1: 'pub fn held() -> Self {', 2: '    Self { held: true, ..Self::of() }', 3: '}',
                5: 'pub fn made() -> Self {', 6: '    Self::of()', 7: '}'}
        lifts = [(self.u('impl#[Turn]held().'), 'app', 'w'), (self.u('impl#[Turn]made().'), 'app', 'w')]
        self.assertEqual(lifts_building(lifts, refs, lambda f, n: text.get(n, '')), [
            self.u('impl#[Turn]held().') + ': test support lifted to app builds its type, so it stays with it: part it in the source, '
            'what builds staying a method and what names app going up'])

    def test_a_promoted_or_forwarder_row_has_a_place_and_a_hub_or_dev_row_none(self):
        from mover_tables import support_places
        rows = [('a', 'store', 'private', 'pub', 'w', 'promoted', 'x::testing'), ('b', 'store', 'private', 'pub', 'w', 'promoted', ''),
                ('c', 'store', 'pub', 'pub', 'w', 'hub', ''), ('d', 'store', 'pub', 'pub', 'w', 'hub', 'x::testing'),
                ('e', 'store', 'private', 'private', 'w', 'forwarder', ''), ('f', 'base', 'without it', 'dep', 'w', 'dev-dependency', ''),
                ('g', 'store', 'pub', 'pub', 'w', 'other', '')]
        self.assertEqual(support_places(rows), [
            'support: a promoted row with no place: b', 'support: a hub row with a place: d',
            'support: a forwarder row with no place: e', 'support: a row of no kind: g'])

    def test_a_helper_in_a_tests_module_is_test_only_without_its_own_cfg(self):
        """The index marks only test fns as tests; a helper fn in a `tests` or `*_tests` module is test code by its module, as
        is one in the module's impl blocks: such a helper holding a test back is promoted too."""
        from mover_tables import promote, test_moves
        F, pre = self.F, self.PRE

        def d(desc, a, b, refs=None, test=False):
            return pre + desc, {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'test': test, 'refs': refs or {}}
        refs = dict([d('x/impl#[UserData]heard_from().', 3, 5, {F: [37]}), d('x/an1_tests/', 18, 60),
                     d('x/an1_tests/impl#[Music]fixture().', 20, 24, {F: [31, 36]}),
                     d('x/an1_tests/stays().', 30, 33, test=True), d('x/an1_tests/moves().', 35, 38, test=True)])
        rows = [(self.u('impl#[UserData]heard_from().'), 'ListeningData', 'listening', 'l.rs', '')]
        placed = {self.u('impl#[UserData]heard_from().'): 'listening', F: 'store'}
        line_of = lambda f, n: {20: '    fn fixture() -> Music {'}.get(n, '')
        moves, support = promote(lambda t: test_moves(refs, rows, placed, self.TIER, line_of, testing=t), refs, frozenset(),
                                 line_of, frozenset())
        self.assertEqual([m[:3] for m in moves], [(self.u('an1_tests/moves().'), F, 'move'), (self.u('an1_tests/stays().'), F, 'stay')])
        self.assertEqual([s[0] for s in support], [self.u('an1_tests/impl#[Music]fixture().')])

    def test_the_table_names_test_fns_only_and_every_one(self):
        """The cut carries a non-test item in a tests module with the tests naming it, and refuses a test with no row by
        name: test-moves.tsv names each test fn of the workspace, and nothing else; the check counts both ways."""
        from mover_tables import test_fns, unnamed
        pre = self.PRE
        refs = {pre + 'x/tests/moves().': {'file': self.F, 'test': True}, pre + 'x/tests/helper().': {'file': self.F, 'test': False},
                pre + 'x/tests/impl#[World]picture().': {'file': self.F, 'test': False},
                pre + 'x/tests/plain().': {'file': self.F, 'test': True}}
        moves = [(self.u('tests/helper().'), self.F, 'move', 'listening', '', ''),
                 (self.u('tests/impl#[World]picture().'), self.F, 'stay', 'store', '', ''),
                 (self.u('tests/moves().'), self.F, 'move', 'listening', '', ''),
                 (self.u('gone/old().'), self.F, 'stay', 'store', '', '')]
        self.assertEqual(test_fns(refs, moves), [moves[2], moves[3]])
        self.assertEqual(unnamed(refs, test_fns(refs, moves)), ([self.u('tests/plain().')], [self.u('gone/old().')]))

    def test_a_test_module_is_no_test_fn(self):
        """The index marks a cfg(test) module test too: the check counts fns alone."""
        from mover_tables import unnamed
        refs = {self.PRE + 'x/tests/': {'file': self.F, 'test': True}, self.PRE + 'x/tests/moves().': {'file': self.F, 'test': True}}
        self.assertEqual(unnamed(refs, [(self.u('tests/moves().'), self.F, 'move', 'listening', '', '')]), ([], []))

    def test_a_test_fn_is_one_under_a_test_attribute_in_the_source(self):
        """The index marks tests by file (`*_tests.rs`, `tests/`): an inline `mod tests` has none. A test fn is a fn under
        #[test] or #[tokio::test(...)], doc comments and other attributes between; a helper is none, wherever it is."""
        from mover_tables import marked_tests
        pre, F = self.PRE, self.F
        text = ['mod tests {', '    #[test]', '    fn plain() {}', '    #[tokio::test(flavor = "multi_thread")]',
                '    /// Says why.', '    #[ignore]', '    async fn awaited() {}', '    fn helper() -> u32 {', '        1',
                '    }', '    #[cfg(test)]', '    fn under_cfg() {}', '    #[tokio::test]', '    async fn ', '        split() {}']
        refs = {pre + 'x/tests/plain().': {'file': F, 'line': 2, 'span': [1, 2]},
                pre + 'x/tests/awaited().': {'file': F, 'line': 6, 'span': [3, 6]},
                pre + 'x/tests/helper().': {'file': F, 'line': 7, 'span': [7, 9]},
                pre + 'x/tests/under_cfg().': {'file': F, 'line': 11, 'span': [10, 11]},
                pre + 'x/tests/split().': {'file': F, 'line': 14, 'span': [12, 14]},
                pre + 'x/tests/': {'file': F, 'line': 0, 'span': [0, 15]}}
        self.assertEqual(marked_tests(refs, lambda f, n: text[n] if f == F and 0 <= n < len(text) else ''),
                         frozenset({pre + 'x/tests/plain().', pre + 'x/tests/awaited().', pre + 'x/tests/split().'}))

    def test_an_owner_crate_gets_the_dev_dependency_its_moved_tests_need(self):
        from mover_tables import dev_features
        F, pre = self.F, self.PRE
        refs = {pre + 'x/testing/music().': {'file': F, 'line': 22, 'span': [22, 23], 'crate': 'store', 'refs': {F: [31, 36, 41]}},
                pre + 'x/tests/to_listening().': {'file': F, 'line': 30, 'span': [30, 33]},
                pre + 'x/tests/to_app().': {'file': F, 'line': 35, 'span': [35, 38]},
                pre + 'x/tests/to_base().': {'file': F, 'line': 40, 'span': [40, 43]}}
        moves = [(self.u('tests/to_listening().'), F, 'move', 'listening', '', ''), (self.u('tests/to_app().'), F, 'move', 'app', '', ''),
                 (self.u('tests/to_base().'), F, 'move', 'base', '', '')]
        cargo = {'app': '[dev-dependencies]\ncratarr-store = { workspace = true, features = ["test-utils"] }\n',
                 'base': '[dependencies]\ncratarr-store.workspace = true\n'}
        need, why = 'cratarr-store dev-dependency, features ["test-utils"]', "its moved tests use store's test support: "
        self.assertEqual(dev_features(refs, moves, {self.u('testing/music().')}, cargo.get), [
            ('crates/base/Cargo.toml', 'base', 'without it', need, why + self.u('testing/music().'), 'dev-dependency', ''),
            ('crates/listening/Cargo.toml', 'listening', 'no Cargo.toml', need, why + self.u('testing/music().'), 'dev-dependency', '')])

    def test_the_test_supports_visibility_becomes_pub(self):
        from mover_tables import support_changes
        refs = {self.PRE + 'x/impl#[Catalogue]record_for_tests().': {'file': self.F, 'line': 23},
                self.PRE + 'x/impl#[Catalogue]db().': {'file': self.F, 'line': 25},
                self.PRE + 'x/impl#[UserData]db().': {'file': self.F, 'line': 26}}
        text = {23: '    pub fn record_for_tests(&self) -> u32 {', 25: '    pub(crate) fn db(&self) -> Writing {',
                26: '    fn db(&self) -> Writing {'}
        units = {self.u('impl#[Catalogue]record_for_tests().'), self.u('impl#[Catalogue]db().'), self.u('impl#[UserData]db().')}
        self.assertEqual(support_changes(refs, units, {u: 'store' for u in units}, lambda f, n: text.get(n, '')), [
            (self.u('impl#[Catalogue]db().'), 'store', 'pub(crate)', 'pub', 'test support on its hub, no owner\'s', 'hub', ''),
            (self.u('impl#[Catalogue]record_for_tests().'), 'store', 'pub', 'pub', 'test support on its hub, no owner\'s', 'hub', ''),
            (self.u('impl#[UserData]db().'), 'store', 'private', 'pub', 'test support on its hub, no owner\'s', 'hub', '')])

    def test_an_in_store_body_naming_an_item_above_its_hub_is_a_finding(self):
        """An in_store method's body stays in its hub's crate: an item it names placed above that crate is a finding, one
        placed below or in it is not, nor a name outside the body."""
        from cycles import in_store_reaches
        pre, f, g = 'rust-analyzer cargo cratarr-store 0.19.9 ', 'crates/store/src/u.rs', 'crates/store/src/p.rs'
        refs = {pre + 'u/impl#[UserData]prefs().': {'file': f, 'line': 10, 'span': [10, 20], 'refs': {}},
                pre + 'p/all().': {'file': g, 'line': 1, 'span': [1, 3], 'refs': {f: [12, 40]}},
                pre + 'p/now().': {'file': g, 'line': 5, 'span': [5, 6], 'refs': {f: [14]}},
                pre + 'p/later().': {'file': g, 'line': 8, 'span': [8, 9], 'refs': {f: [40]}}}
        m = f + '#u/impl#[UserData]prefs().'
        place = {g + '#p/all().': 'index', g + '#p/now().': 'core', g + '#p/later().': 'index', m: 'index'}
        self.assertEqual(in_store_reaches({m: 'store'}, refs, place, {'core': 1, 'store': 3, 'index': 6}), [
            f'an in_store body names an item placed above its hub\'s crate: {m} (store) names {g}#p/all(). (index)'])

    def test_an_item_placed_in_a_pure_crate_using_another_crate_or_io_is_a_finding(self):
        """A pure crate uses only the crates its row names and reads no file, clock, network, environment or process: an
        item placed there using another crate by a path, by a name its file imports or in a derive, or std's I/O, is a
        finding; an allowed crate, its own modules, a type's path, a comment, or an item placed elsewhere is not."""
        from cycles import impure_in
        pre, f = 'rust-analyzer cargo cratarr-library 0.19.9 ', 'crates/library/src/ids.rs'
        text = {0: 'use md5::{Digest, Md5};', 1: 'use serde::Serialize;', 2: 'use crate::fold;',
                4: 'pub fn hash(p: &str) -> String {', 5: '    let mut h = Md5::new(); // md5 over each part', 6: '}',
                8: '#[derive(Debug, Serialize, thiserror::Error)]', 9: 'pub enum Refusal { No }',
                11: 'pub fn folders_in(m: &Path) -> Vec<String> {', 12: '    let Ok(e) = std::fs::read_dir(m) else { return vec![] };',
                13: '    let t = std::time::SystemTime::now(); ids::base62(Song::new(fold::x(cratarr_rules::y())))', 14: '}',
                16: 'pub fn new_id() -> String { getrandom::fill(&mut b); String::new() }',
                18: 'pub fn clean(s: &str) -> String { serde::de::x(); Vec::<u8>::new(); fold::it(s) }',
                20: 'pub fn elsewhere() { getrandom::fill(&mut b); }'}
        refs = {pre + 'ids/hash().': {'file': f, 'line': 4, 'span': [4, 6], 'refs': {}},
                pre + 'ids/Refusal#': {'file': f, 'line': 9, 'span': [8, 9], 'refs': {}},
                pre + 'ids/folders_in().': {'file': f, 'line': 11, 'span': [11, 14], 'refs': {}},
                pre + 'ids/new_id().': {'file': f, 'line': 16, 'span': [16, 16], 'refs': {}},
                pre + 'ids/clean().': {'file': f, 'line': 18, 'span': [18, 18], 'refs': {}},
                pre + 'ids/elsewhere().': {'file': f, 'line': 20, 'span': [20, 20], 'refs': {}},
                pre + 'ids/base62().': {'file': f, 'line': 30, 'span': [30, 31], 'refs': {}},
                pre + 'fold/x().': {'file': 'crates/library/src/fold.rs', 'line': 1, 'span': [1, 2], 'refs': {}}}
        place = {f + '#ids/' + n: 'domain' for n in ('hash().', 'Refusal#', 'folders_in().', 'new_id().', 'clean().')}
        place[f + '#ids/elsewhere().'] = 'core'
        found = impure_in(place, refs, lambda file, n: text.get(n, '') if file == f else '',
                          {'domain': {'cratarr_rules', 'cratarr_assign', 'serde'}})
        say = 'an item placed in a pure crate uses what it may not: '
        self.assertEqual(found, [say + f'{f}#ids/Refusal# (domain) uses thiserror',
                                 say + f'{f}#ids/folders_in(). (domain) uses std::fs',
                                 say + f'{f}#ids/folders_in(). (domain) uses std::time::SystemTime::now',
                                 say + f'{f}#ids/hash(). (domain) uses md5',
                                 say + f'{f}#ids/new_id(). (domain) uses getrandom'])

    def test_a_method_turbofish_a_lint_a_std_module_a_local_alias_a_literal_or_a_test_is_no_impure_use(self):
        """Read on the real index: `.collect::<…>`, `#[allow(clippy::…)]`, a std module imported by name (`fmt::`), a
        name a body's own `use` gives (`said as undo_said`), a path inside a string, and a test (the index's test flag, or
        a `tests` module) use nothing; a crate named beside them still does."""
        from cycles import impure_in
        pre, f = 'rust-analyzer cargo cratarr-domain 0.19.9 ', 'crates/domain/src/a.rs'
        text = {0: 'use std::fmt;', 1: 'use std::{collections::BTreeMap, io};',
                3: '#[allow(clippy::too_many_lines)]', 4: 'pub fn a(c: &E) -> Vec<u8> {',
                5: '    let v = x.iter().collect::<Vec<_>>(); if c.is::<Busy>() {}; fmt::Display::fmt(&v);',
                6: '    use crate::change::{said as undo_said}; let _ = undo_said::NOT_YOURS;',
                7: '    let s = "folder::x() serde_json::y"; base64::encode(s)', 8: '}',
                10: 'fn t() { serde_json::json!({}); std::fs::read("x"); }',
                12: 'fn u() { serde_json::json!({}); }'}
        refs = {pre + 'a/a().': {'file': f, 'line': 4, 'span': [3, 8], 'refs': {}},
                pre + 'a/tests/t().': {'file': f, 'line': 10, 'span': [10, 10], 'refs': {}},
                pre + 'a/u().': {'file': 'crates/domain/tests/b.rs', 'line': 12, 'span': [12, 12], 'refs': {}, 'test': True}}
        place = {f + '#a/a().': 'domain', f + '#a/tests/t().': 'domain', 'crates/domain/tests/b.rs#a/u().': 'domain'}
        found = impure_in(place, refs, lambda file, n: text.get(n, ''), {'domain': {'serde'}})
        self.assertEqual(found, [f'an item placed in a pure crate uses what it may not: {f}#a/a(). (domain) uses base64'])

    def test_an_integration_test_or_a_test_crates_item_is_no_pure_crates_code(self):
        """A file of a crate's tests/, benches/ or examples/ folder and an item of the test support crate build into no
        library, whatever the index flags (the real index: crate_edges.rs's helpers, test-utils's code.rs)."""
        from cycles import impure_in
        pre = 'rust-analyzer cargo cratarr-domain 0.19.9 '
        files = ['crates/domain/tests/crate_edges.rs', 'crates/domain/benches/b.rs', 'crates/test-utils/src/code.rs', 'crates/domain/src/a.rs']
        refs = {pre + f'm{i}/f().': {'file': f, 'line': 0, 'span': [0, 0], 'refs': {}, 'test': False,
                                     'crate': 'test-utils' if 'test-utils' in f else 'domain'} for i, f in enumerate(files)}
        place = {f + f'#m{i}/f().': 'domain' for i, f in enumerate(files)}
        found = impure_in(place, refs, lambda file, n: 'fn f() { std::fs::read("x"); }', {'domain': set()})
        self.assertEqual(found, ['an item placed in a pure crate uses what it may not: crates/domain/src/a.rs#m3/f(). (domain) uses std::fs'])

    def test_an_import_as_underscore_names_nothing(self):
        """`use base64::Engine as _;` (a trait brought in for its methods, inside another fn) gives no name: a body's `_` is
        no use of base64 (the real index: Loudness::of beside Beats' serialize)."""
        from cycles import impure_in
        pre, f = 'rust-analyzer cargo cratarr-media 0.19.9 ', 'crates/media/src/analysis/mod.rs'
        text = {0: 'use serde::Serialize;', 2: 'fn of(b: &[u32]) -> L { L(b.iter().filter(|(_, n)| **n > 0).collect()) }',
                4: 'fn serialize(&self) {', 5: '    use base64::Engine as _;', 6: '}'}
        refs = {pre + 'analysis/impl#[Loudness]of().': {'file': f, 'line': 2, 'span': [2, 2], 'refs': {}}}
        found = impure_in({f + '#analysis/impl#[Loudness]of().': 'domain'}, refs, lambda file, n: text.get(n, ''), {'domain': {'serde'}})
        self.assertEqual(found, [])

    def test_a_fn_named_by_a_consts_field_shorthand_is_referenced_from_it(self):
        """The index records `Kind { fields, connect }`'s fields, not the fns they name: each fn of the const's module so
        named is referenced from the const's line, once; a field written in full (`label: x`) or a local is not."""
        from cycles import shorthand_refs
        pre, f = 'rust-analyzer cargo cratarr-base 0.19.9 ', 'crates/base/src/source/c.rs'
        refs = {pre + 'source/c/KIND.': {'file': f, 'line': 3, 'span': [3, 4], 'refs': {}},
                pre + 'source/c/fields().': {'file': f, 'line': 6, 'span': [6, 8], 'refs': {}},
                pre + 'source/c/connect().': {'file': f, 'line': 9, 'span': [9, 11], 'refs': {f: [3, 40]}},
                pre + 'source/c/label().': {'file': f, 'line': 12, 'span': [12, 13], 'refs': {}}}
        text = {3: 'pub const KIND: Kind = Kind { id: ID, label: "C",', 4: '    fields, connect };'}
        out = shorthand_refs(refs, lambda file, n: text.get(n, '') if file == f else '')
        self.assertEqual({k.split(' ')[-1]: r['refs'] for k, r in out.items()},
                         {'source/c/KIND.': {}, 'source/c/fields().': {f: [3]}, 'source/c/connect().': {f: [3, 40]},
                          'source/c/label().': {}})

    def test_a_b1b_test_calls_from_its_own_crate_even_when_its_file_is_placed_above(self):
        """A test on B1b's list stays in its own crate: what keeps it is private there. Its file's place says nothing (the
        Studio's compile of B1a's tree: store's artists, signals and preferences tests named discography's, analyses' and
        index's traits from store, read as from their files' places)."""
        from mover_tables import trait_uses
        refs = {self.PRE + 'x/impl#[Catalogue]named().': {'file': self.F, 'line': 3, 'span': [3, 5], 'crate': 'store',
                                                       'sites': {self.F: [[31, 8, 18]]}},
                self.PRE + 'x/tests/numbered().': {'file': self.F, 'line': 30, 'span': [30, 34], 'crate': 'store'}}
        named = self.u('impl#[Catalogue]named().')
        rows = [(named, 'DiscographyCatalogue', 'discography', 'crates/discography/src/discography_catalogue.rs', '')]
        self.assertEqual(trait_uses(refs, rows, {named: 'discography', self.F: 'discography'}, self.TIER,
                                    {self.u('tests/numbered().'): ('b1b', '')}), [
            (self.F, 31, 8, 31, 18, named, 'in_store',
             "store is below DiscographyCatalogue (discography): a forwarder in the hub's crate (B1b)")])

    def test_a_test_that_stays_or_moves_uses_the_trait_and_one_on_b1bs_list_calls_from_where_it_is(self):
        from mover_tables import trait_uses
        pre = self.PRE
        refs = {pre + 'x/impl#[UserData]heard_from().': {'file': self.F, 'line': 3, 'span': [3, 5], 'crate': 'store',
                                                        'sites': {self.F: [[31, 8, 18], [63, 8, 18]], self.A: [[2, 4, 14]]}},
                pre + 'x/tests/reads_heard().': {'file': self.F, 'line': 30, 'span': [30, 34], 'crate': 'store'},
                pre + 'x/tests/cache().': {'file': self.F, 'line': 62, 'span': [62, 64], 'crate': 'store'},
                pre + 't/tests/in_app().': {'file': self.A, 'line': 1, 'span': [1, 3], 'crate': 'app'}}
        heard = self.u('impl#[UserData]heard_from().')
        rows = [(heard, 'ListeningData', 'listening', 'crates/listening/src/listening_data.rs', '')]
        tests = {self.u('tests/reads_heard().'): ('move', 'listening'), self.u('tests/cache().'): ('b1b', ''),
                 self.u('tests/in_app().', self.A): ('stay', 'app')}
        self.assertEqual(trait_uses(refs, rows, {heard: 'listening'}, self.TIER, tests), [
            (self.A, 2, 4, 2, 14, heard, 'use', 'a test staying in app sees ListeningData (listening)'),
            (self.F, 31, 8, 31, 18, heard, 'use', 'a test moving to listening sees ListeningData (listening)'),
            (self.F, 63, 8, 63, 18, heard, 'in_store', "store is below ListeningData (listening): a forwarder in the hub's crate (B1b)")])


class MoverTables(unittest.TestCase):
    """The mover's tables (steps/mover_tables): each crate's handle by S10's naming rule, and each handle's hubs."""
    DISC = 'crates/records/src/app/discography_db.rs#app/discography_db/DiscographyDb#'
    CAT = 'crates/catalogue/src/catalogue_db.rs#catalogue_db/CatalogueDb#'
    FILES = 'crates/file-changes/src/db.rs#db/FileChangesDb#'
    HUB = 'crates/store/src/catalogue/mod.rs#catalogue/Catalogue#'
    USER = 'crates/store/src/userdata/mod.rs#userdata/UserData#'

    def placed(self):
        return {self.DISC: 'discography', self.CAT: 'catalogue', self.FILES: 'file-changes',
                # The same name in another crate is not discography's handle: a handle is found by where it is placed.
                'crates/served/src/ids.rs#ids/DiscographyDb#': 'served',
                'crates/requests/src/x.rs#x/Other#': 'requests', self.HUB: 'store'}

    def test_each_crates_handle_is_its_crates_named_db_placed_there(self):
        from mover_tables import handles
        found, findings = handles(self.placed())
        self.assertEqual(found, {'catalogue': self.CAT, 'discography': self.DISC, 'file-changes': self.FILES})
        self.assertEqual(findings, [])
        twice = {**self.placed(), 'crates/records/src/other.rs#other/DiscographyDb#': 'discography'}
        found, findings = handles(twice)
        self.assertNotIn('discography', found)
        self.assertEqual(findings, ['discography: two structs named DiscographyDb placed there: crates/records/src/app/discography_db.rs'
                                    '#app/discography_db/DiscographyDb#, crates/records/src/other.rs#other/DiscographyDb#'])

    def away(self, method, crate, kind='hub', fields='', calls='', hub=None):
        hub = hub or self.HUB
        return {'method': f'crates/store/src/catalogue/x.rs#catalogue/x/impl#[{hub.split("/")[-1][:-1]}]{method}().',
                'type': hub.split('/')[-1][:-1], 'type unit': hub, 'method placed in': crate, 'kind': kind,
                'private fields read': fields, 'private methods called': calls}

    def test_a_handle_holds_each_hub_its_methods_read_named_as_the_hub_is_reached(self):
        from mover_tables import hubs
        away = [self.away('album_tracks', 'discography', fields='conn,cache'),
                self.away('albums', 'discography', calls='read'),
                self.away('count', 'catalogue'),
                self.away('mark', 'discography', fields='marks', hub=self.USER),
                self.away('lifted', 'app', kind='lift', fields='conn')]
        handles = {'catalogue': self.CAT, 'discography': self.DISC}
        rows, findings = hubs(away, handles)
        self.assertEqual(rows, [('discography', self.HUB, 'catalogue'), ('discography', self.USER, 'userdata')])
        self.assertEqual(findings, [])

    def test_methods_going_to_a_crate_with_no_handle_are_a_finding(self):
        from mover_tables import hubs
        away = [self.away('ask', 'requests', fields='conn'), self.away('more', 'requests'), self.away('lifted', 'app', kind='lift')]
        rows, findings = hubs(away, {})
        self.assertEqual(rows, [])
        self.assertEqual(findings, ['requests: 2 methods go there from their types, and it has no handle (RequestsDb)'])


class MoverCalls(unittest.TestCase):
    """The call sites of methods going to a handle (steps/mover_tables): each receiver read from its line, and the binding
    of the handle's type in the caller's scope it becomes; none or several is a finding."""
    M = 'crates/store/src/catalogue/x.rs#catalogue/x/impl#[Catalogue]album_tracks().'

    def test_a_receiver_is_read_back_from_its_dot_by_matching_brackets(self):
        from mover_tables import receiver
        line = '    let n = serve.catalogue().album_tracks(id)?;'
        self.assertEqual(line[slice(*receiver(line, line.index('album_tracks')))], 'serve.catalogue()')
        line = '    f(&self.cat[i].album_tracks(id), x)'
        self.assertEqual(line[slice(*receiver(line, line.index('album_tracks')))], 'self.cat[i]')
        self.assertIsNone(receiver('        .album_tracks(id)', 9), 'a call chained from the line before')
        self.assertIsNone(receiver('    Catalogue::album_tracks(c, id)', 15), 'a path call has no receiver')

    def test_a_holder_is_a_binding_typed_with_the_handle(self):
        from mover_tables import candidates
        lines = ['pub fn tracks(db: &DiscographyDb, other: &Other) -> u32 {', '    let held: Arc<DiscographyDb> = make();',
                 '    let x = DiscographyDb::open();']
        self.assertEqual(candidates(lines, 'DiscographyDb'), ['db', 'held'])

    def rows(self, text, holders, caller_crate='served'):
        from mover_tables import call_rows
        sites = [('crates/served/src/a.rs', 9, text.index('album_tracks'), 'discography', 'DiscographyDb', self.M, caller_crate)]
        return call_rows(sites, lambda f, l: text, lambda f, l, c: holders)

    def test_a_call_site_takes_the_one_holder_in_scope(self):
        text = '    let n = serve.catalogue().album_tracks(id)?;'
        rows, findings = self.rows(text, ['db'])
        self.assertEqual(rows, [('crates/served/src/a.rs', 9, 12, 9, 29, 'db', "the caller holds discography's handle as db")])
        self.assertEqual(findings, [])

    def test_self_in_a_method_going_to_the_same_handle_needs_no_row(self):
        rows, findings = self.rows('        self.album_tracks(id)', [], caller_crate='discography')
        self.assertEqual((rows, findings), ([], []))

    def test_no_holder_several_or_an_unread_receiver_is_a_finding(self):
        text = '    let n = serve.catalogue().album_tracks(id)?;'
        self.assertEqual(self.rows(text, []), ([], ["crates/served/src/a.rs:10: Catalogue::album_tracks called on serve.catalogue(): "
                                                    "no holder of discography's handle (DiscographyDb) in scope"]))
        self.assertEqual(self.rows(text, ['a', 'b'])[1], ["crates/served/src/a.rs:10: Catalogue::album_tracks called on "
                                                          "serve.catalogue(): several holders of discography's handle: a, b"])
        self.assertEqual(self.rows('        .album_tracks(id)', ['db'])[1],
                         ['crates/served/src/a.rs:10: Catalogue::album_tracks called with a receiver not on its line'])


    def test_the_sites_of_a_run_join_the_index_the_plan_and_the_lines(self):
        from mover_tables import sites_of
        pre = 'rust-analyzer cargo fix 0.1.0 '
        hub, handle = 'crates/store/src/x.rs#x/Catalogue#', 'crates/records/src/db.rs#db/DiscographyDb#'
        src = {'crates/served/src/a.rs': ['pub fn page(db: &DiscographyDb, serve: &Serve) -> u32 {',
                                          '    serve.catalogue().album_tracks(1)', '}'],
               'crates/served/src/b.rs': ['pub fn other(serve: &Serve) -> u32 {', '    serve.catalogue().album_tracks(2)', '}']}
        refs = {pre + 'x/impl#[Catalogue]album_tracks().': {
                    'file': 'crates/store/src/x.rs', 'line': 3, 'span': [3, 5], 'crate': 'store',
                    'sites': {'crates/served/src/a.rs': [[1, 22, 34]], 'crates/served/src/b.rs': [[1, 22, 34]]}},
                pre + 'db/DiscographyDb#': {'file': 'crates/records/src/db.rs', 'line': 0, 'span': [0, 0], 'crate': 'records',
                                            'refs': {'crates/served/src/a.rs': [0]}},
                pre + 'a/page().': {'file': 'crates/served/src/a.rs', 'line': 0, 'span': [0, 2], 'crate': 'served'},
                pre + 'b/other().': {'file': 'crates/served/src/b.rs', 'line': 0, 'span': [0, 2], 'crate': 'served'}}
        away = [{'method': 'crates/store/src/x.rs#x/impl#[Catalogue]album_tracks().', 'type': 'Catalogue', 'type unit': hub,
                 'method placed in': 'discography', 'kind': 'hub', 'private fields read': '', 'private methods called': ''}]
        rows, findings = sites_of(refs, away, {'discography': handle}, {'crates/served/src/a.rs#a/page().': 'served'},
                                  lambda f, n: src[f][n] if f in src else '')
        self.assertEqual(rows, [('crates/served/src/a.rs', 1, 4, 1, 21, 'db', "the caller holds discography's handle as db")])
        self.assertEqual(findings, ["crates/served/src/b.rs:2: Catalogue::album_tracks called on serve.catalogue(): "
                                    "no holder of discography's handle (DiscographyDb) in scope"])



class MoverPass(unittest.TestCase):
    """Which findings of the mover's tables a check counts (steps/mover_tables): B1a's check, the default, leaves out the
    hubs' and the call sites', which judge the handle pass (B1b); the handles' and the lifts' count in both."""

    def test_a_call_with_no_holder_is_a_finding_only_in_the_handle_pass(self):
        from mover_tables import call_rows, pass_findings
        text = '    let n = serve.catalogue().album_tracks(id)?;'
        sites = [('crates/served/src/a.rs', 9, text.index('album_tracks'), 'discography', 'DiscographyDb', MoverCalls.M, 'served')]
        _, calls = call_rows(sites, lambda f, l: text, lambda f, l, c: [])
        self.assertEqual(len(calls), 1, calls)
        handles = ['b: two structs named BDb placed there: x, y']
        hubs = ['requests: 2 methods go there from their types, and it has no handle (RequestsDb)']
        lifts = ['crates/a/src/x.rs:4: a lifted call with a receiver not on its line']
        self.assertEqual(pass_findings(False, handles, hubs, calls, lifts), handles + lifts)
        self.assertEqual(pass_findings(True, handles, hubs, calls, lifts), handles + hubs + calls + lifts)


class MoverLiftCalls(unittest.TestCase):
    """lifts-calls.tsv: each call of a method lifted to the top (a free function there), by its name's span as the index
    gives it, for the mover to write as a call of that function."""

    def test_each_call_of_a_lifted_method_is_a_row_by_its_names_span(self):
        from mover_tables import lift_rows
        pre = 'rust-analyzer cargo fix 0.1.0 '
        refs = {pre + 'x/impl#[Catalogue]read_rows().': {
                    'file': 'crates/store/src/x.rs', 'line': 3, 'span': [3, 5], 'crate': 'store',
                    'sites': {'crates/served/src/b.rs': [[7, 12, 21]], 'crates/served/src/a.rs': [[1, 22, 31], [4, 8, 17]]}},
                pre + 'x/impl#[Catalogue]kept().': {
                    'file': 'crates/store/src/x.rs', 'line': 9, 'span': [9, 11], 'crate': 'store',
                    'sites': {'crates/served/src/a.rs': [[2, 10, 14]]}}}
        away = [{'method': 'crates/store/src/x.rs#x/impl#[Catalogue]read_rows().', 'method placed in': 'app^', 'kind': 'lift'},
                {'method': 'crates/store/src/x.rs#x/impl#[Catalogue]kept().', 'method placed in': 'discography', 'kind': 'hub'},
                {'method': 'crates/store/src/x.rs#x/impl#[Catalogue]unread().', 'method placed in': 'api', 'kind': 'lift'}]
        # read_rows takes no receiver: a free function at the top. A lift with one is its owner's trait's (TraitTables).
        away.append({'method': 'crates/store/src/x.rs#x/impl#[Catalogue]kept().', 'method placed in': 'app', 'kind': 'lift'})
        text = {3: '    pub fn read_rows(c: &Conn) -> u32 {', 9: '    pub fn kept(&self) -> u32 {'}
        rows, findings = lift_rows(refs, away, line_of=lambda f, n: text.get(n, ''))
        unit, why = 'crates/store/src/x.rs#x/impl#[Catalogue]read_rows().', 'a call of a method lifted to app'
        self.assertEqual(rows, [('crates/served/src/a.rs', 1, 22, 1, 31, unit, why),
                                ('crates/served/src/a.rs', 4, 8, 4, 17, unit, why),
                                ('crates/served/src/b.rs', 7, 12, 7, 21, unit, why)])
        self.assertEqual(findings, ['crates/store/src/x.rs#x/impl#[Catalogue]unread().: a lifted method the index does not '
                                    'read: its calls are not in lifts-calls.tsv'])



class B0(unittest.TestCase):
    """B0, one owner first (the owner, 2026-12-18, by question): the mover's first run moves only the chosen owners'
    crates' rows and renames only the chosen crates in place; every other unit and test stays where it is today."""
    R, I, S = 'crates/requests/src/r.rs', 'crates/incoming/src/i.rs', 'crates/store/src/s.rs'

    def test_a_unit_goes_to_its_place_only_where_that_is_a_chosen_crate_else_stays_renamed_in_place(self):
        from b0 import b0_place
        placed = {'r#a.': 'requests', 'i#b.': 'incoming', 's#c.': 'listening', 'g#d.': 'file-changes', 'g#e.': 'app^',
                  's#f.': 'store'}
        today = {'r#a.': 'incoming', 'i#b.': 'store', 's#c.': 'store', 'g#d.': 'gate', 'g#e.': 'gate', 's#f.': 'store'}
        self.assertEqual(b0_place(placed, today, {'requests', 'incoming'}, {'gate': 'file-changes'}),
                         {'r#a.': 'requests', 'i#b.': 'incoming', 's#c.': 'store', 'g#d.': 'file-changes',
                          'g#e.': 'file-changes', 's#f.': 'store'})

    def test_a_file_holding_units_bound_for_no_chosen_crate_stays_where_it_is(self):
        """The plan sends a file's rest one way and its units another: where a unit's crate is no chosen one, it would be
        left behind, so in B0 the file stays where it is; its units bound for a chosen crate still go, by span."""
        from b0 import b0_place
        placed = {'h.rs': 'incoming', 'h.rs#a.': 'catalogue', 'h.rs#b.': 'requests', 'k.rs': 'incoming', 'k.rs#c.': 'incoming'}
        today = {'h.rs': 'base', 'h.rs#a.': 'base', 'h.rs#b.': 'base', 'k.rs': 'base', 'k.rs#c.': 'base'}
        file_of = {'h.rs#a.': 'h.rs', 'h.rs#b.': 'h.rs', 'k.rs#c.': 'k.rs'}
        self.assertEqual(b0_place(placed, today, {'requests', 'incoming'}, {}, file_of),
                         {'h.rs': 'base', 'h.rs#a.': 'base', 'h.rs#b.': 'requests', 'k.rs': 'incoming', 'k.rs#c.': 'incoming'})

    def test_a_unit_left_behind_in_a_file_that_moves_is_refused(self):
        from b0 import left_behind
        file_of = {'x.rs#a.': 'x.rs', 'x.rs#b.': 'x.rs', 'y.rs#c.': 'y.rs'}
        place = {'x.rs': 'requests', 'x.rs#a.': 'requests', 'x.rs#b.': 'store', 'y.rs': 'store', 'y.rs#c.': 'requests'}
        today = {'x.rs': 'store', 'y.rs': 'store'}
        self.assertEqual(left_behind(file_of, place, today, {}),
                         ['b0: a unit left behind in a file moving to requests: x.rs#b. (store)'])

    def test_tests_move_only_to_a_chosen_crate_and_the_rest_stay_where_they_are(self):
        from b0 import b0_tests
        why = 'B0 (the owner)'
        moves = [('t#a().', 'r.rs', 'move', 'requests', 'm', 'its moved methods all go to requests'),
                 ('t#b().', 's.rs', 'move', 'app', 'm', 'the highest'),
                 ('t#c().', 's.rs', 'b1b', '', 'm', 'sibling owners'),
                 ('t#d().', 'g.rs', 'stay', 'file-changes', '', "calls no trait's method: it stays where it is")]
        crate_of = {'r.rs': 'incoming', 's.rs': 'store', 'g.rs': 'file-changes'}.get
        rows, uses = b0_tests(moves, {'requests', 'incoming'}, crate_of, why)
        self.assertEqual(rows, [moves[0],
                                ('t#b().', 's.rs', 'stay', 'store', 'm', f'{why}: kept where it is (117: move to app)'),
                                ('t#c().', 's.rs', 'stay', 'store', 'm', f'{why}: kept where it is (117: b1b)'),
                                moves[3]])
        # trait-uses reads a kept-home test where it is: a use where its crate sees the trait, else a forwarder
        self.assertEqual(uses, {'t#a().': ('move', 'requests'), 't#b().': ('b1b', ''), 't#c().': ('b1b', ''),
                                't#d().': ('stay', 'file-changes')})

    def test_a_trait_whose_every_method_has_a_caller_in_the_hubs_crate_gives_no_row(self):
        """B0 dry run 4: a trait whose every method is called in the hub's crate (an in_store forwarder each) moves nothing.
        It gives no traits row, no trait-uses row, and its methods' cuts go: they stay inherent where they are, and the
        owner's crate calls them as it does today. A trait with one method free of such callers stays whole."""
        from b0 import idle_traits
        traits = [('c#place_file().', 'RequestsCatalogue', 'requests', 'r.rs', 'w'), ('c#went_of().', 'RequestsCatalogue', 'requests', 'r.rs', 'w'),
                  ('u#heard().', 'IncomingData', 'incoming', 'i.rs', 'w'), ('u#kept().', 'IncomingData', 'incoming', 'i.rs', 'w')]
        uses = [('s.rs', 1, 1, 1, 2, 'c#place_file().', 'in_store', 'w'), ('q.rs', 3, 1, 3, 2, 'c#place_file().', 'use', 'w'),
                ('m.rs', 4, 1, 4, 2, 'c#went_of().', 'in_store', 'w'),
                ('s.rs', 5, 1, 5, 2, 'u#heard().', 'in_store', 'w'), ('i2.rs', 6, 1, 6, 2, 'u#kept().', 'use', 'w')]
        self.assertEqual(idle_traits(traits, uses), {'RequestsCatalogue'})

    def test_the_full_plan_drops_a_trait_idle_at_its_own_end_state(self):
        """The same rule for the full plan, judged per stage against that stage's end state: a trait whose every method
        keeps a caller in the hub's crate after the whole move (B1a and B1b) moves nothing at any stage. Its traits row,
        its methods' trait-uses rows and their cuts go; every other row stays."""
        from b0 import drop_idle
        traits = [('c#went_of().', 'RequestsCatalogue', 'requests', 'r.rs', 'w'), ('u#heard().', 'IncomingData', 'incoming', 'i.rs', 'w')]
        uses = [('m.rs', 4, 1, 4, 2, 'c#went_of().', 'in_store', 'w'), ('q.rs', 3, 1, 3, 2, 'c#went_of().', 'use', 'w'),
                ('i2.rs', 6, 1, 6, 2, 'u#heard().', 'use', 'w')]
        units = [('c#went_of().', 'store', 'requests', '9', 'w'), ('u#heard().', 'store', 'incoming', '4', 'w'),
                 ('r.rs', 'store', 'requests', '40', 'w')]
        self.assertEqual(drop_idle(traits, uses, units),
                         ([traits[1]], [uses[2]], units[1:], {'c#went_of().'}))

    def test_a_test_moving_only_for_a_dropped_traits_method_is_refused(self):
        """Test-moves is decided before trait-uses: a moving test whose only moved methods are a dropped trait's would
        keep a move with no reason left. No re-decide for a case with no instance: a finding naming the test and the
        method, so it cannot pass silently (and a real case becomes the re-decide's red)."""
        from b0 import moved_by_dropped
        rows = [('t#only().', 'a.rs', 'move', 'requests', 'c#went_of().', 'w'),
                ('t#also().', 'a.rs', 'move', 'requests', 'c#went_of().,u#heard().', 'w'),
                ('t#stays().', 'a.rs', 'stay', 'store', 'c#went_of().', 'w'), ('t#helper().', 'a.rs', 'move', 'requests', '', 'w')]
        self.assertEqual(moved_by_dropped(rows, {'c#went_of().'}),
                         ["test-moves: t#only(). moves only for c#went_of()., a method of a trait that moves nothing"])

    def test_an_open_step_or_its_run_moving_is_refused(self):
        """The user data's open steps stay in store until 0.21 (the owner, 2026-12-18): a `Step` const or the fn it runs
        moving anywhere is a finding, so a step missing from the rules' list cannot move silently (B0 dry run 7:
        HEARD_FOLDER and ALBUM_COMPLETE_DISCS in words.rs)."""
        from b0 import open_steps_moving
        text = {'userdata/words/HEARD.': 'pub const HEARD: Step = Step { name: "keeping what was heard", run: add_heard };',
                'userdata/words/KEPT.': 'pub const KEPT: Step = Step { name: "keeping", run: add_kept };',
                'userdata/words/add_heard().': 'fn add_heard(db: &Connection) -> Result<()> {',
                'userdata/words/KIND.': 'pub const KIND: &str = "heard";'}
        rows = [('userdata/words/HEARD.', 'store', 'incoming'), ('userdata/words/add_heard().', 'store', 'incoming'),
                ('userdata/words/KEPT.', 'store', 'store'), ('userdata/words/add_kept().', 'store', 'index'), ('userdata/words/KIND.', 'store', 'incoming')]
        self.assertEqual(open_steps_moving(rows, text.get), [
            'open steps: userdata/words/HEARD. moves to incoming; the open steps stay in store until 0.21',
            'open steps: userdata/words/add_heard(). (the run of userdata/words/HEARD.) moves to incoming; the open steps stay in store until 0.21',
            'open steps: userdata/words/add_kept(). (the run of userdata/words/KEPT.) moves to index; the open steps stay in store until 0.21'])

    def test_a_catalogue_open_step_run_once_it_is_open_is_one_too(self):
        """The catalogue's open steps are a `Step` on its file or an `Opened` run once it is open (`open_steps::OpenStep`):
        an `Opened` const or its run moving is refused too (tables 133: signals' OPEN and FACTS_COUNTED)."""
        from b0 import open_steps_moving
        text = {'catalogue/signals/OPEN.': 'pub const OPEN: super::open_steps::Opened = super::open_steps::Opened { name: "the '
                                           'signals", run: attach };',
                'catalogue/parts/opening/FACTS_COUNTED.': 'pub const FACTS_COUNTED: Opened = Opened { name: "counting", run: '
                                                          'count_facts_writes_of };'}
        rows = [('catalogue/signals/OPEN.', 'store', 'analyses'), ('catalogue/signals/attach().', 'store', 'analyses'),
                ('catalogue/parts/opening/FACTS_COUNTED.', 'store', 'store'),
                ('catalogue/parts/opening/count_facts_writes_of().', 'store', 'server')]
        self.assertEqual(open_steps_moving(rows, text.get), [
            'open steps: catalogue/signals/OPEN. moves to analyses; the open steps stay in store until 0.21',
            'open steps: catalogue/signals/attach(). (the run of catalogue/signals/OPEN.) moves to analyses; the open steps stay '
            'in store until 0.21',
            'open steps: catalogue/parts/opening/count_facts_writes_of(). (the run of catalogue/parts/opening/FACTS_COUNTED.) moves '
            'to server; the open steps stay in store until 0.21'])

    def test_an_open_step_by_its_path_or_its_macro_is_one_too(self):
        """A step is also written by its type's path, or by `schema_step!` naming its schema const (its body then); every
        database's steps, the catalogue's too (the owner, 2026-12-19, by question; B0 dry run 7's follow-up: userdata/labels.rs
        OPEN, playlists.rs OPEN and its SCHEMA)."""
        from b0 import open_steps_moving
        U, C = 'crates/store/src/userdata/', 'crates/store/src/catalogue/'
        text = {U + 'labels.rs#u/labels/OPEN.': 'pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step '
                                               '{ name: "keeping the labels", run: start };',
                U + 'playlists.rs#u/playlists/OPEN.': 'pub const OPEN: Step = cratarr_core::schema_step!("creating playlists", SCHEMA);',
                C + 'covers.rs#c/covers/OPEN.': 'pub const OPEN: Step = cratarr_core::schema_step!("creating covers", SCHEMA);'}
        rows = [(U + 'labels.rs#u/labels/OPEN.', 'store', 'crates'), (U + 'labels.rs#u/labels/start().', 'store', 'crates'),
                (U + 'playlists.rs#u/playlists/OPEN.', 'store', 'store'), (U + 'playlists.rs#u/playlists/SCHEMA.', 'store', 'playlists'),
                (C + 'covers.rs#c/covers/OPEN.', 'store', 'discography'), (C + 'covers.rs#c/covers/SCHEMA.', 'store', 'discography')]
        why = '; the open steps stay in store until 0.21'
        self.assertEqual(open_steps_moving(rows, text.get), [
            f'open steps: {U}labels.rs#u/labels/OPEN. moves to crates{why}',
            f'open steps: {U}labels.rs#u/labels/start(). (the run of {U}labels.rs#u/labels/OPEN.) moves to crates{why}',
            f'open steps: {U}playlists.rs#u/playlists/SCHEMA. (the run of {U}playlists.rs#u/playlists/OPEN.) moves to playlists{why}',
            f'open steps: {C}covers.rs#c/covers/OPEN. moves to discography{why}',
            f'open steps: {C}covers.rs#c/covers/SCHEMA. (the run of {C}covers.rs#c/covers/OPEN.) moves to discography{why}'])

    def test_a_kept_test_goes_with_the_items_it_uses_moving_in_b0(self):
        """A test the plan leaves for B1b, or one staying, moves in B0 with the items it uses that B0 moves out of its
        crate's reach: to the highest of their crates where that one sees the rest; else it stays, its up-references
        listed (B0 on tables 124: arrival_row_tests 17 b1b + 1 move app, kept while intake_card moved)."""
        from b0 import b0_follow
        A, B, C = 'r.rs#r/tests/a().', 'r.rs#r/tests/b().', 'r.rs#r/tests/c().'
        rows = [(A, 'r.rs', 'stay', 'requests', '', 'B0: kept where it is (117: b1b)'),
                (B, 'r.rs', 'stay', 'requests', '', 'calls no trait\'s method: it stays where it is'),
                (C, 'r.rs', 'stay', 'requests', '', 'B0: kept where it is (117: b1b)')]
        uses = {A: ('b1b', ''), B: ('stay', 'requests'), C: ('b1b', '')}
        found = [('r.rs', 3, A, 'i.rs#i/Row#', 'incoming', 'stays'), ('r.rs', 4, A, 's.rs#s/x().', 'store', 'stays'),
                 ('r.rs', 8, B, 'i.rs#i/Row#', 'incoming', 'stays'),
                 ('r.rs', 9, C, 'i.rs#i/Row#', 'incoming', 'stays'), ('r.rs', 9, C, 'p.rs#p/y().', 'playing', 'stays')]
        tier = {'store': 3, 'incoming': 8, 'playing': 8, 'requests': 8}
        rows, uses = b0_follow(rows, uses, found, tier)
        why = "B0: goes with the items it uses that B0 moves out of its crate's reach: incoming"
        self.assertEqual(rows, [(A, 'r.rs', 'move', 'incoming', '', why), (B, 'r.rs', 'move', 'incoming', '', why), (C, 'r.rs', 'stay',
                         'requests', '', 'B0: kept where it is (117: b1b)')])
        self.assertEqual(uses, {A: ('move', 'incoming'), B: ('move', 'incoming'), C: ('b1b', '')})

    def test_a_test_file_moves_whole_once_all_its_tests_move_to_one_crate(self):
        """With its helpers and its uses (B0 on tables 125: arrival_row_tests' own lines left in requests); a file
        with a test staying, or tests going to two crates, or one not test-only, stays."""
        from b0 import whole_test_files
        rows = [('a_tests.rs#a/x().', 'a_tests.rs', 'move', 'incoming', '', ''), ('a_tests.rs#a/y().', 'a_tests.rs', 'move', 'incoming', '', ''),
                ('b_tests.rs#b/x().', 'b_tests.rs', 'move', 'incoming', '', ''), ('b_tests.rs#b/y().', 'b_tests.rs', 'stay', 'requests', '', ''),
                ('c_tests.rs#c/x().', 'c_tests.rs', 'move', 'incoming', '', ''), ('c_tests.rs#c/y().', 'c_tests.rs', 'move', 'playing', '', ''),
                ('d.rs#d/tests/x().', 'd.rs', 'move', 'incoming', '', '')]
        self.assertEqual(whole_test_files(rows, {'a_tests.rs', 'b_tests.rs', 'c_tests.rs'}), [('a_tests.rs', 'incoming')])

    def test_test_support_whose_users_all_moved_follows_them(self):
        """Test support is library code and follows its users (the owner's fix 2, 2026-12-19): once every
        user is in one other crate it goes there, a type with its methods (Rust keeps them in its crate), to a fixed point;
        one with a user staying stays (its up-references listed)."""
        from up_references import support_follows
        R, pre = 'crates/requests/src/app/mod.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False, f=R):
            r = {'file': f, 'line': a, 'span': [a, b], 'crate': 'requests', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        T = 'crates/requests/src/app/t_tests.rs'
        refs = dict([d('app/testing/by().', 10, 12, {R: [21], T: [3]}),          # used by row() and by a moved test
                     d('app/testing/Fx#', 14, 16, {R: [19, 21], T: [8]}),          # used by its own impl and a moved test
                     d('app/testing/impl#[Fx]row().', 20, 22, {T: [8]}),         # its method: with it
                     d('app/testing/both().', 30, 32, {T: [4, 13]}),             # used by a moved and a staying test
                     d('t_tests/a().', 2, 5, test=True, f=T), d('t_tests/b().', 7, 9, test=True, f=T),
                     d('t_tests/c().', 12, 14, test=True, f=T)])
        homes = {T + '#t_tests/a().': 'incoming', T + '#t_tests/b().': 'incoming'}
        self.assertEqual(support_follows(refs, {}, homes, {}), [
            (R + '#app/testing/Fx#', 'requests', 'incoming', 'as it is'),
            (R + '#app/testing/by().', 'requests', 'incoming', 'as it is')])

    def test_a_follower_whose_users_split_goes_to_the_lowest_crate_the_others_see(self):
        """A follower whose users end up split goes to the lowest of their crates that all the others see, if that crate
        sees what it names; otherwise it stays (the owner, 2026-12-22; tables on 95a0ab328: serve/library's two_kept(),
        followed to index, its tests since gone to app and served). Its row says so."""
        from b0 import follow_rows
        from up_references import support_follows
        R, L, A, S = 'crates/store/src/r.rs', 'crates/store/src/l.rs', 'crates/store/src/a_tests.rs', 'crates/store/src/s_tests.rs'
        pre = 'rust-analyzer cargo fix 0.1.0 '
        C = 'crates/store/src/c_tests.rs'

        def d(desc, a, b, refs=None, f=R, crate='store'):
            return pre + desc, {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
        refs = dict([d('r/testing/two_kept().', 10, 12, {A: [3], S: [3]}),     # users in app and served; names Library
                     d('r/testing/peers().', 14, 15, {S: [4], C: [3]}),  # users in two peers
                     d('r/testing/high().', 20, 22, {A: [4], S: [5]}),         # names what only app sees
                     d('l/Library#', 1, 5, {R: [11]}, L), d('l/Top#', 7, 8, {R: [21]}, L),
                     d('a_tests/t().', 2, 6, f=A), d('s_tests/u().', 2, 6, f=S),
                     d('c_tests/v().', 2, 6, f=C)])
        two, peers, high = R + '#r/testing/two_kept().', R + '#r/testing/peers().', R + '#r/testing/high().'
        placed = {two: 'index', peers: 'index', high: 'index', L + '#l/Library#': 'index', L + '#l/Top#': 'app'}
        tier = {'store': 3, 'index': 4, 'served': 6, 'records': 6, 'app': 9}
        homes = {A + '#a_tests/t().': 'app', S + '#s_tests/u().': 'served', C + '#c_tests/v().': 'records'}
        out = support_follows(refs, placed, homes, {}, followed=frozenset({two, peers, high}), tier=tier)
        self.assertEqual(out, [(two, 'store', 'served', 'as it is, its users split')])
        self.assertEqual(follow_rows(out, refs, 'B1a')[0], [(two, 'store', 'served', '3', 'B1a: test support whose users split goes'
                         ' to the lowest of their crates that the others see, served (the owner, 2026-12-22)')])

    def test_public_test_support_whose_users_part_ways_is_kept_in_its_crate_by_a_row(self):
        """The cut sends an unrowed testing module's item after its users (B1a dry run on tables 143: catalogue/records.rs'
        NOW, used by tests going to discography and staying in store): public test support whose users part ways, one of
        them moved, gets a row keeping it in its crate. One whose users all go with its file, one only the move leaves where
        they are uses, in other crates too (tables 144: 309 rows), one of a module that is no public test-utils one, or an
        impl's method (the cut reads it in its impl, no unit of its own: dry run at 474f21121, 32 rows), gets none."""
        from up_references import support_pinned
        R, A, pre = 'crates/store/src/r.rs', 'crates/app/src/t.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('r/testing/', 40, 60), d('r/testing/NOW.', 41, 41, {R: [3, 13]}),     # a moving and a staying test
                     d('r/testing/kept().', 43, 45, {R: [14]}),                               # staying tests only
                     d('r/testing/far().', 47, 49, {R: [15], A: [3]}),                        # unmoved users, app's too
                     d('r/testing/impl#[Dir]new().', 51, 53, {R: [3, 13]}),                  # a method: its impl's
                     d('r/private/', 62, 70), d('r/private/both().', 63, 65, {R: [4, 15]}),   # no public test-utils module
                     d('r/tests/a().', 2, 6, test=True), d('r/tests/c().', 12, 17, test=True)])
        refs[pre + 't/tests/x().'] = {'file': A, 'line': 2, 'span': [2, 5], 'crate': 'app', 'test': True, 'refs': {}}
        homes = {R + '#r/tests/a().': 'discography'}
        tests = {R + '#r/tests/a().', R + '#r/tests/c().', A + '#t/tests/x().'}
        self.assertEqual(support_pinned(refs, {R: 'store'}, homes, {}, tests, frozenset({pre + 'r/testing/'})),
                         [(R + '#r/testing/NOW.', 'store', '1')])
        # Its file going to discography with its users: it goes along.
        self.assertEqual(support_pinned(refs, {R: 'discography'}, {t: 'discography' for t in tests}, {}, tests,
                                        frozenset({pre + 'r/testing/'})), [])

    def test_an_enums_variants_are_pinned_with_their_enum_not_by_rows_of_their_own(self):
        """The mover reads an enum as one unit: a row naming a variant is refused (B1a dry run at e20bcd6f3: requests'
        testing Answering, its five variants), so public support's pin is its enum's row alone."""
        from up_references import support_pinned
        R, pre = 'crates/requests/src/app/r.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            return pre + desc, {'file': R, 'line': a, 'span': [a, b], 'crate': 'requests', 'refs': refs or {}, **({'test': True} if test else {})}
        refs = dict([d('r/testing/Answering#', 50, 54, {R: [3, 13]}), d('r/testing/Answering#Silent#', 51, 51, {R: [4, 14]}),
                     d('r/tests/a().', 2, 6, test=True), d('r/tests/c().', 12, 17, test=True)])
        tests = {R + '#r/tests/a().', R + '#r/tests/c().'}
        self.assertEqual(support_pinned(refs, {}, {R + '#r/tests/a().': 'app'}, {}, tests, frozenset({pre + 'r/testing/'})),
                         [(R + '#r/testing/Answering#', 'requests', '5')])

    def test_a_private_testing_modules_item_whose_users_part_ways_is_promoted_where_it_is(self):
        """A `testing` module that is no public test-utils one (`pub(crate)`, under `cfg(test)`) is out of a moved test's
        sight as a private tests module is (B1a dry run on tables 144: track_intake's Through, its tests split by the follow):
        its item whose users part ways is promoted, in that module made public. A public test-utils module's is not; nor,
        without the public modules given (B0's tables), any `testing` module's."""
        from up_references import shared_support
        R, pre = 'crates/requests/src/app/track_intake.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'requests', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('app/track_intake/testing/Through#', 50, 60, {R: [3, 13]}),
                     d('app/track_intake/shared/', 69, 80), d('app/track_intake/shared/by().', 70, 72, {R: [4, 14]}),
                     d('app/track_intake/tests/a().', 2, 6, test=True), d('app/track_intake/tests/c().', 12, 17, test=True)])
        homes = {R + '#app/track_intake/tests/a().': 'app'}
        tests = {R + '#app/track_intake/tests/a().', R + '#app/track_intake/tests/c().'}
        self.assertEqual(shared_support(refs, {}, homes, {}, tests, frozenset({pre + 'app/track_intake/shared/'})), [
            (R + '#app/track_intake/testing/Through#', 'requests', 'app/track_intake/testing/')])
        self.assertEqual(shared_support(refs, {}, homes, {}, tests), [])

    def test_a_staying_test_of_a_file_the_plan_moves_goes_with_it_where_another_test_moves(self):
        """The cut reads `stay` as the test's crate today, but a staying test of a file the plan moves stays with its file
        (B1a dry run on tables 144: home.rs, going to app, its tests sharing `back`): where another test of the file moves,
        so the file is cut, its row says `move` to the file's crate. A file no test of which moves goes whole; a renamed
        crate is no move."""
        from b0 import with_file
        H, G, N = 'crates/playing/src/app/home.rs', 'crates/gate/src/g.rs', 'crates/playing/src/app/now.rs'
        refs = {'h': {'file': H, 'crate': 'playing'}, 'g': {'file': G, 'crate': 'gate'}, 'n': {'file': N, 'crate': 'playing'}}
        rows = [(H + '#a().', H, 'stay', 'app', '', 'calls no trait'), (H + '#b().', H, 'move', 'app', '', 'goes'),
                (G + '#c().', G, 'stay', 'file-changes', '', 'x'), (G + '#d().', G, 'move', 'app', '', 'y'),
                (N + '#e().', N, 'stay', 'app', '', 'z')]
        out, uses = with_file(rows, {}, refs, {'gate': 'file-changes'})
        self.assertEqual(out[0], (H + '#a().', H, 'move', 'app', '', 'calls no trait; with its file, which the plan moves to app'))
        self.assertEqual(out[1:], rows[1:])
        self.assertEqual(uses, {H + '#a().': ('move', 'app')})

    def test_the_cut_puts_a_b1b_test_in_its_files_crate_today(self):
        """The cut reads `b1b` as `stay`: in its file's crate today, wherever the plan sends the file (dry run at 474f21121:
        labels.rs' numbered, shared by a B1b test and one moving to discography). A row's own crate otherwise; renames
        honoured."""
        from b0 import cut_lands
        L, G = 'crates/store/src/catalogue/labels.rs', 'crates/gate/src/g.rs'
        refs = {'l': {'file': L, 'crate': 'store'}, 'g': {'file': G, 'crate': 'gate'}}
        rows = [(L + '#a().', L, 'b1b', '', '', 'x'), (L + '#b().', L, 'move', 'discography', '', 'y'),
                (L + '#c().', L, 'stay', 'discography', '', 'z'), (G + '#d().', G, 'b1b', '', '', 'w')]
        self.assertEqual(cut_lands(rows, refs, {'gate': 'file-changes'}), {
            L + '#a().': 'store', L + '#b().': 'discography', L + '#c().': 'discography', G + '#d().': 'file-changes'})

    def test_a_public_tests_modules_items_named_by_other_files_are_promoted(self):
        """A public tests' module (`pub mod *_tests` under test-utils) holds items other files name (dry run at 474f21121:
        discover.rs' missing_tests, named by playing's tests): they are promoted into its parent's testing module, its tests
        left private. One no other file names, or a public testing module's, is not."""
        from up_references import shared_support
        R, O, pre = 'crates/records/src/app/discover.rs', 'crates/playing/src/app/p_tests.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'records', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('app/discover/missing_tests/', 9, 60), d('app/discover/missing_tests/holder_of().', 10, 14, {R: [21], O: [5]}),
                     d('app/discover/missing_tests/own().', 15, 18, {R: [22]}),
                     d('app/discover/missing_tests/a().', 20, 24, test=True),
                     d('app/discover/testing/', 69, 80), d('app/discover/testing/by().', 70, 72, {O: [6]})])
        public = frozenset({pre + 'app/discover/missing_tests/', pre + 'app/discover/testing/'})
        tests = {R + '#app/discover/missing_tests/a().'}
        self.assertEqual(shared_support(refs, {}, {}, {}, tests, public), [
            (R + '#app/discover/missing_tests/holder_of().', 'records', 'app/discover/testing/')])

    def test_a_private_tests_helper_shared_by_a_moving_and_a_staying_test_is_promoted(self):
        """A helper in a private tests module whose users end in two crates cannot follow, and a test moved away cannot see
        it: it is promoted into its parent's pub testing module, with the tests helpers it calls (the owner's promotion
        ruling, 2026-12-18; dry run 8b: retention's FERRO_ID). A helper of a `testing` module, or one whose users all
        stay, is not."""
        from up_references import shared_support
        R, pre = 'crates/requests/src/app/retention.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'requests', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('app/retention/tests/FERRO_ID.', 50, 50, {R: [3, 13]}),   # a moving and a staying test
                     d('app/retention/tests/ferro().', 52, 54, {R: [60]}),       # called by the next one only
                     d('app/retention/tests/both().', 58, 61, {R: [4, 14]}),     # a moving and a staying test
                     d('app/retention/tests/kept().', 62, 64, {R: [15]}),        # a staying test only
                     d('app/testing/by().', 70, 72, {R: [5, 16]}),               # pub already
                     d('app/retention/tests/a().', 2, 6, test=True), d('app/retention/tests/c().', 12, 17, test=True)])
        homes = {R + '#app/retention/tests/a().': 'incoming'}
        tests = {R + '#app/retention/tests/a().', R + '#app/retention/tests/c().'}
        self.assertEqual(shared_support(refs, {}, homes, {}, tests), [
            (R + '#app/retention/tests/FERRO_ID.', 'requests', 'app/retention/testing/'),
            (R + '#app/retention/tests/both().', 'requests', 'app/retention/testing/'),
            (R + '#app/retention/tests/ferro().', 'requests', 'app/retention/testing/')])

    def test_a_breaking_helper_goes_up_to_the_lowest_crate_that_sees_what_it_builds(self):
        """Low tests follow the helper up (the owner, 2026-12-19, by question): test support whose own lines name what the
        move places out of its reach goes to the lowest crate that sees it all, its single highest, else app where those
        are siblings below it (a wiring helper); one reaching siblings above app stays. A method goes as a free fn."""
        from up_references import support_up
        S, pre = 'crates/store/src/catalogue/mod.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b):
            return pre + desc, {'file': S, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': {}}
        refs = dict([d('catalogue/testing/an_analysis().', 10, 20), d('catalogue/testing/two().', 30, 40),
                     d('catalogue/testing/impl#[Fx]wide().', 50, 60), d('catalogue/testing/high().', 70, 80)])
        found = [(S, 12, S + '#catalogue/testing/an_analysis().', 'm#a', 'analyses', 'stays'),
                 (S, 13, S + '#catalogue/testing/an_analysis().', 'm#b', 'media', 'stays'),
                 (S, 32, S + '#catalogue/testing/two().', 'p#x', 'playlists', 'stays'),
                 (S, 33, S + '#catalogue/testing/two().', 'v#y', 'served', 'stays'),
                 (S, 52, S + '#catalogue/testing/impl#[Fx]wide().', 'a#z', 'app', 'stays'),
                 (S, 72, S + '#catalogue/testing/high().', 'q#x', 'api', 'stays'),
                 (S, 73, S + '#catalogue/testing/high().', 'w#y', 'server', 'stays'),
                 (S, 90, S + '#catalogue/tests/t().', 'a#z', 'app', 'stays')]
        tier = {'store': 3, 'media': 3, 'playlists': 6, 'served': 6, 'analyses': 7, 'app': 9, 'api': 11, 'server': 11}
        self.assertEqual(support_up(refs, found, tier, {S + '#catalogue/tests/t().'}), [
            (S + '#catalogue/testing/an_analysis().', 'store', 'analyses', 'as it is'),
            (S + '#catalogue/testing/impl#[Fx]wide().', 'store', 'app', 'a free fn taking its receiver'),
            (S + '#catalogue/testing/two().', 'store', 'app', 'as it is')])

    def test_a_for_tests_fn_off_the_store_hubs_goes_up_too(self):
        """A `*_for_tests` fn not on a store hub is test support (rule 1 keeps the hubs' alone): it goes up as a free fn
        like any helper (tables 135: PlayOn::for_tests naming play_on, gone to app). A hub's stays."""
        from up_references import support_up
        A, pre = 'crates/playing/src/app/playon.rs', 'rust-analyzer cargo fix 0.1.0 '
        S = 'crates/store/src/catalogue/parts/folders.rs'
        refs = {pre + 'app/playon/impl#[PlayOn]for_tests().': {'file': A, 'line': 10, 'span': [10, 20], 'crate': 'playing'},
                pre + 'catalogue/parts/folders/impl#[Catalogue]rewrite_for_tests().': {'file': S, 'line': 5, 'span': [5, 9],
                                                                                         'crate': 'store'}}
        found = [(A, 12, A + '#app/playon/impl#[PlayOn]for_tests().', 'p#x', 'app', 'stays'),
                 (S, 6, S + '#catalogue/parts/folders/impl#[Catalogue]rewrite_for_tests().', 'i#y', 'incoming', 'stays')]
        tier = {'store': 3, 'incoming': 8, 'playing': 8, 'app': 9}
        self.assertEqual(support_up(refs, found, tier), [
            (A + '#app/playon/impl#[PlayOn]for_tests().', 'playing', 'app', 'a free fn taking its receiver')])

    def test_a_helper_of_a_test_only_file_is_support_whatever_its_module_is_named(self):
        """A test-only file's non-test items are test support whatever its module is called (tables on 354925d77: the
        split test files u1_tests_incoming, every_copy, fake, ...): its staying helper whose lines break goes up as any."""
        from up_references import helper_edges, support_up
        pre, U = 'rust-analyzer cargo fix 0.1.0 ', 'crates/requests/src/app/u1_tests_incoming.rs'
        refs = {pre + 'app/u1_tests_incoming/soulseek/tn5().': {'file': U, 'line': 54, 'span': [54, 81], 'crate': 'requests',
                                                                 'refs': {U: [117]}},
                pre + 'app/u1_tests_incoming/soulseek/t().': {'file': U, 'line': 110, 'span': [110, 120], 'crate': 'requests',
                                                               'test': True, 'refs': {}}}
        tests = {U + '#app/u1_tests_incoming/soulseek/t().'}
        found = [(U, 78, U + '#app/u1_tests_incoming/soulseek/tn5().', 'q#x', 'app', 'stays')]
        tier = {'requests': 8, 'app': 9}
        self.assertEqual(support_up(refs, found, tier, tests, None, frozenset({U})), [
            (U + '#app/u1_tests_incoming/soulseek/tn5().', 'requests', 'app', 'as it is')])
        self.assertEqual(helper_edges(refs, tests, frozenset({U})),
                         {U + '#app/u1_tests_incoming/soulseek/t().': {U + '#app/u1_tests_incoming/soulseek/tn5().'}})

    def test_helpers_go_up_a_chain_of_any_length_and_follow_tests_moved_on_the_way(self):
        """Low tests follow the helper up to a fixed point, however long the chain, and support whose users all moved on the
        way follows them (tables on 354925d77: a test file moving whole sent served's testing::learns up, then track_intake's
        start_with_next_on, start_with_on and start_with_next went one a round; four rounds left start_with in requests
        naming one gone to app)."""
        from b0 import follow_stage
        pre, Y, S, F = 'rust-analyzer cargo fix 0.1.0 ', 'crates/store/src/y.rs', 'crates/served/src/serve/mod.rs', \
            'crates/served/src/serve/w_tests.rs'
        R, T = 'crates/requests/src/app/q.rs', 'crates/requests/src/app/q_tests.rs'
        chain = [f'app/q/testing/h{n}().' for n in range(1, 8)]
        refs = {pre + 'y/make().': {'file': Y, 'line': 1, 'span': [1, 3], 'crate': 'store', 'refs': {F: [21]}},
                pre + 'serve/w_tests/fx().': {'file': F, 'line': 2, 'span': [2, 4], 'crate': 'served', 'refs': {S: [11]}},
                pre + 'serve/w_tests/tw().': {'file': F, 'line': 20, 'span': [20, 22], 'crate': 'served', 'test': True,
                                              'refs': {}},
                pre + 'serve/testing/learns().': {'file': S, 'line': 10, 'span': [10, 12], 'crate': 'served',
                                                  'refs': {R: [10 * len(chain) + 1]}}}
        for n, desc in enumerate(chain, 1):
            refs[pre + desc] = {'file': R, 'line': 10 * n, 'span': [10 * n, 10 * n + 2], 'crate': 'requests',
                                'refs': {R: [10 * (n - 1) + 1]} if n > 1 else {T: [3]}}
        refs[pre + 'app/q_tests/t().'] = {'file': T, 'line': 2, 'span': [2, 4], 'crate': 'requests', 'test': True, 'refs': {}}
        t, tw = T + '#app/q_tests/t().', F + '#serve/w_tests/tw().'
        rows = [(t, T, 'stay', 'requests', '', 'its crate sees its owners'), (tw, F, 'stay', 'served', '', 'its crate')]
        tier = {'core': 0, 'store': 3, 'served': 6, 'requests': 8, 'app': 9}
        reach = {'core': set(), 'store': {'core'}, 'served': {'store', 'core'}, 'requests': {'served', 'store', 'core'},
                 'app': {'requests', 'served', 'store', 'core'}}
        out, _uses, place, *_rest, stuck, _shared = follow_stage(
            refs, rows, {r[0]: (r[2], r[3]) for r in rows}, {Y + '#y/make().': 'app'}, tier, reach, {}, frozenset({F}),
            lambda f: [''] * 30, 'B1a', 'B1a')
        self.assertEqual((place.get(F), place.get(S + '#serve/testing/learns().')), ('app', 'app'))
        self.assertEqual([place.get(R + '#' + d) for d in chain], ['app'] * len(chain))
        self.assertEqual(out[0][2:4], ('move', 'app'))
        self.assertEqual(stuck, [])

    def test_a_helper_kept_low_goes_up_when_what_it_names_is_above_it(self):
        """Low tests follow the helper up (the owner, 2026-12-19), in a file the plan moves too (B1a dry run at e5bb4fb8b:
        serve/library.rs' testing module): public test support whose users part ways is kept in store by a row, so what it
        names is read from there, not from where its file goes; and a testing impl's method goes with its type, whose crate
        may not see what the method names. Each goes up, the method as a free fn, its low users' tests after it."""
        from b0 import follow_stage
        pre, L, A = 'rust-analyzer cargo fix 0.1.0 ', 'crates/store/src/lib.rs', 'crates/app/src/t.rs'

        def d(desc, a, b, refs=None, test=False, f=L, crate='store'):
            r = {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('lib/Lib#', 1, 2), d('lib/build_with().', 4, 6, {L: [23]}), d('lib/Row#', 8, 9, {L: [31]}),
                     d('lib/testing/', 20, 40), d('lib/testing/impl#[Lib]build().', 22, 24, {L: [52]}),
                     d('lib/testing/with().', 30, 32, {L: [62], A: [3]}),
                     d('lib/tests/built().', 51, 53, test=True), d('lib/tests/low().', 61, 63, test=True),
                     d('t/tests/high().', 2, 4, test=True, f=A, crate='app')])
        rows = [(L + '#lib/tests/built().', L, 'move', 'index', '', 'with its file'),
                (L + '#lib/tests/low().', L, 'stay', 'store', '', 'its crate'),
                (A + '#t/tests/high().', A, 'move', 'api', '', 'its owners')]
        place = {L: 'index', L + '#lib/Lib#': 'index', L + '#lib/build_with().': 'served', L + '#lib/Row#': 'served'}
        tier = {'store': 3, 'index': 4, 'served': 6, 'app': 9, 'api': 11}
        reach = {'store': {'served'}, 'index': {'store'}, 'served': {'index', 'store'}, 'app': {'served', 'index', 'store'},
                 'api': {'app', 'served', 'index', 'store'}}
        out, _uses, after, units, lifts, *_rest = follow_stage(
            refs, rows, {r[0]: (r[2], r[3]) for r in rows}, place, tier, reach, {}, frozenset(), lambda f: [''] * 70,
            'B1a', 'B1a', public=frozenset({pre + 'lib/testing/'}))
        self.assertEqual([(u, c) for u, c, _w in lifts], [(L + '#lib/testing/impl#[Lib]build().', 'served')])
        self.assertEqual([(r[0], r[2]) for r in units], [(L + '#lib/testing/impl#[Lib]build().', 'served'),
                                                         (L + '#lib/testing/with().', 'served')])
        self.assertEqual({r[0]: r[3] for r in out}, {L + '#lib/tests/built().': 'served', L + '#lib/tests/low().': 'served',
                                                     A + '#t/tests/high().': 'api'})

    def test_public_support_is_kept_where_its_lowest_user_sees_it(self):
        """Public test support whose users part ways is no use above one of them: with a user below its crate, as where its
        file goes lower with its tests (dry run at e5bb4fb8b: file_runs.rs' Bare, its file going to file-changes), it is kept
        in its lowest user's crate, every other user's being above that one."""
        from b0 import follow_stage
        R, pre = 'crates/incoming/src/app/r.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'incoming', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('r/testing/', 40, 60), d('r/testing/bare().', 41, 43, {R: [3, 13]}),
                     d('r/tests/low().', 2, 6, test=True), d('r/tests/kept().', 12, 14, test=True)])
        rows = [(R + '#r/tests/low().', R, 'move', 'file-changes', '', 'with its file'),
                (R + '#r/tests/kept().', R, 'stay', 'incoming', '', 'its crate')]
        tier = {'file-changes': 7, 'incoming': 9}
        out, _uses, _place, units, *_rest = follow_stage(
            refs, rows, {r[0]: (r[2], r[3]) for r in rows}, {R: 'file-changes'}, tier,
            {'file-changes': set(), 'incoming': {'file-changes'}}, {}, frozenset(), lambda f: [''] * 70, 'B1a', 'B1a',
            public=frozenset({pre + 'r/testing/'}))
        self.assertEqual([r[:3] for r in units], [(R + '#r/testing/bare().', 'incoming', 'file-changes')])
        self.assertEqual([r[3] for r in out], ['file-changes', 'incoming'])

    def test_a_helper_that_went_with_its_file_mends_its_own_lines_too(self):
        """A helper gone with its file to a crate below what it names goes up from there, the helpers naming it and their
        tests after it (dry run at e5bb4fb8b: serve/import.rs' testing::quick, its file going to app). One that names nothing
        above it needs no row: the cut sends it after its users."""
        from b0 import follow_stage
        pre, F = 'rust-analyzer cargo fix 0.1.0 ', 'crates/api/src/serve/i.rs'

        def d(desc, a, b, refs=None, test=False):
            r = {'file': F, 'line': a, 'span': [a, b], 'crate': 'api', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('i/router().', 1, 3, {F: [11]}), d('i/testing/quick().', 10, 12, {F: [21]}),
                     d('i/tests/once().', 20, 22, {F: [31]}), d('i/tests/song().', 24, 26, {F: [32]}),
                     d('i/tests/t().', 30, 33, test=True)])
        t = F + '#i/tests/t().'
        rows = [(t, F, 'move', 'app', '', 'its owners')]
        out, _uses, place, *_rest = follow_stage(
            refs, rows, {t: ('move', 'app')}, {F: 'app', F + '#i/router().': 'api'}, {'app': 9, 'api': 11},
            {'app': set(), 'api': {'app'}}, {}, frozenset(), lambda f: [''] * 40, 'B1a', 'B1a',
            public=frozenset({pre + 'i/testing/'}))
        self.assertEqual(out[0][2:4], ('move', 'api'))
        self.assertEqual({d: place.get(F + '#i/' + d) for d in ('testing/quick().', 'tests/once().', 'tests/song().')},
                         {'testing/quick().': 'api', 'tests/once().': 'api', 'tests/song().': None})

    def test_a_row_never_places_a_method_alone_and_one_away_from_its_type_is_found(self):
        """A method goes by its trait or lift row, never alone by a row naming test support (dry run on 9e80ce9db's tables:
        record_glue's facts_given_for_tests() and facts_read_alone_for_tests() lost their AnalysesCatalogue trait rows to
        target-units rows, inherent methods of Catalogue written into analyses); one placed away from its type with neither
        row is a finding, as the mover refuses it."""
        from b0 import follow_stage, methods_away
        pre, F = 'rust-analyzer cargo fix 0.1.0 ', 'crates/store/src/g.rs'

        def d(desc, a, b, refs=None, test=False):
            r = {'file': F, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('g/impl#[Catalogue]given_for_tests().', 5, 7, {F: [31]}), d('g/tests/t().', 30, 34, test=True)])
        m = F + '#g/impl#[Catalogue]given_for_tests().'
        _out, _uses, _place, units, *_rest = follow_stage(
            refs, [], {}, {F: 'store'}, {'store': 3, 'analyses': 9}, {}, {}, frozenset(), lambda f: [''] * 50, 'B1a', 'B1a',
            kept={m: ('analyses', 'the mover takes it whole')})
        self.assertEqual([u for u in units if u[0] == m], [])
        rows = [(m, 'store', 'analyses', '3', 'w'), (F + '#g/impl#[Catalogue]read().', 'store', 'analyses', '3', 'w'),
                (F + '#g/impl#[Catalogue][Hub]open().', 'store', 'analyses', '3', 'w'), (F + '#g/impl#[Loose]x().', 'store', 'app', '3', 'w'),
                (F + '#g/impl#[Catalogue]gone().', 'store', '-', '3', 'w')]  # a deleted one is placed nowhere
        placed = {F: 'store', F + '#g/Loose#': 'app'}
        self.assertEqual(methods_away(rows, placed, {F + '#g/impl#[Catalogue]read().'}, set()), [
            f'a method placed in another crate than its type, with no traits.tsv or lifts.tsv row: {m} (analyses, its type in store)'])

    def test_a_row_naming_a_test_sends_it_there(self):
        """A test fn is no unit, so a moves row naming it placed nothing: its test-moves row now goes where the row says,
        with its why (the Studio's experiment, 2026-12-22: two catalogue tests need discography's open step at run time)."""
        from b0 import ruled_tests
        rows = [('a.rs#t().', 'a.rs', 'move', 'catalogue', 'm', 'its owners'), ('a.rs#u().', 'a.rs', 'stay', 'store', '', 'w')]
        self.assertEqual(ruled_tests(rows, {'a.rs#t().': ('discography', 'needs its open step')}),
                         [('a.rs#t().', 'a.rs', 'move', 'discography', 'm', 'needs its open step'), rows[1]])

    def test_a_row_naming_test_support_places_it_and_no_follow_moves_it(self):
        """Test support is no unit, so target's placing never reads a moves row naming it (the whole check on 8a7d0053e:
        catalogue::testing::TAG_BATCH, offline::testing::changes(), serve/library's two_kept() matched nothing): the
        follow stage places it by the row, no follow moves it, and its target-units row carries the row's why."""
        from b0 import follow_stage
        pre, F = 'rust-analyzer cargo fix 0.1.0 ', 'crates/api/src/serve/i.rs'

        def d(desc, a, b, refs=None, test=False):
            r = {'file': F, 'line': a, 'span': [a, b], 'crate': 'api', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('i/testing/h().', 5, 7, {F: [31]}), d('i/tests/t().', 30, 34, test=True)])
        t, h = F + '#i/tests/t().', F + '#i/testing/h().'
        out, _uses, place, units, *_rest = follow_stage(
            refs, [(t, F, 'move', 'app', '', 'its owners')], {t: ('move', 'app')}, {F: 'api'}, {'served': 6, 'app': 9, 'api': 11},
            {}, {}, frozenset(), lambda f: [''] * 50, 'B1a', 'B1a', public=frozenset({pre + 'i/testing/'}),
            kept={h: ('served', 'by meaning')})
        self.assertEqual(place.get(h), 'served')
        self.assertEqual([u for u in units if u[0] == h], [(h, 'api', 'served', '3', 'B1a: by meaning')])

    def test_a_helper_that_followed_a_test_comes_back_with_it(self):
        """A helper whose users all went to one crate follows them there, and comes back when the step then sends them back to
        its own (dry run at e5bb4fb8b: serve/import.rs' song went to app with its tests, whose Cargo.toml names api today, and
        stayed there, private, the tests gone back to api after the public helpers they use). A crate with no place in the
        plan's order, test-utils, every crate's dev-dependency, moves no test."""
        from b0 import follow_stage
        pre, F, U = 'rust-analyzer cargo fix 0.1.0 ', 'crates/api/src/serve/i.rs', 'crates/test-utils/src/code.rs'

        def d(desc, a, b, refs=None, test=False, f=F, crate='api'):
            r = {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('i/router().', 1, 3, {F: [6]}), d('i/testing/deep().', 5, 7, {F: [11, 31, 41]}),
                     d('i/testing/quick().', 10, 12, {F: [32, 42]}), d('i/tests/song().', 24, 26, {F: [33]}),
                     d('i/tests/t().', 30, 34, test=True), d('i/tests/kept().', 40, 44, test=True),
                     d('code/file().', 1, 3, {F: [43]}, f=U, crate='test-utils')])
        t, kept = F + '#i/tests/t().', F + '#i/tests/kept().'
        rows = [(t, F, 'move', 'app', '', 'its owners'), (kept, F, 'stay', 'api', '', 'its crate')]
        out, _uses, place, *_rest = follow_stage(
            refs, rows, {t: ('move', 'app'), kept: ('stay', 'api')}, {F: 'api', F + '#i/router().': 'api', U: 'test-utils'},
            {'app': 9, 'api': 11}, {'app': {'api', 'test-utils'}, 'api': {'app'}}, {}, frozenset(), lambda f: [''] * 50,
            'B1a', 'B1a', public=frozenset({pre + 'i/testing/'}))
        self.assertEqual([r[3] for r in out], ['api', 'api'])
        self.assertEqual(place.get(F + '#i/tests/song().'), 'api')

    def test_a_test_type_stands_where_its_trait_impl_sees_what_it_names(self):
        """A trait's impl goes with its type, so what a test type's impl names is that type's to see (dry run at e5bb4fb8b:
        file_runs.rs' Bare, a RunsHost writing covers through record-writes): the type goes up, its users' tests after it."""
        from b0 import follow_stage
        R, pre = 'crates/incoming/src/app/r.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'incoming', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('r/write().', 1, 3, {R: [46]}), d('r/testing/', 40, 60), d('r/testing/Bare#', 41, 43, {R: [13, 45]}),
                     d('r/testing/impl#[Bare][Host]cover().', 45, 47), d('r/tests/t().', 12, 14, test=True)])
        t = R + '#r/tests/t().'
        out, _uses, place, *_rest = follow_stage(
            refs, [(t, R, 'stay', 'file-changes', '', 'its file')], {t: ('stay', 'file-changes')},
            {R: 'file-changes', R + '#r/write().': 'record-writes'}, {'file-changes': 7, 'record-writes': 9},
            {'file-changes': set(), 'record-writes': {'file-changes'}}, {}, frozenset(), lambda f: [''] * 70, 'B1a', 'B1a',
            public=frozenset({pre + 'r/testing/'}))
        self.assertEqual((place.get(R + '#r/testing/Bare#'), out[0][3]), ('record-writes', 'record-writes'))

    def test_a_function_built_for_tests_goes_up_wherever_it_stands(self):
        """A fn under the test-utils feature in a product module is test support (tables of 8902d4902: `Library::refresh`,
        `fingerprint`): it goes where it sees what it names, its low users' tests after it, a row of its own replaced. One
        that sees what it names stays, and a store hub's stays on its hub."""
        from b0 import follow_stage, less_followed
        L, pre = 'crates/store/src/serve/library.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': L, 'line': a, 'span': [a, b], 'crate': 'store', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('l/FolderRows#', 1, 3, {L: [11, 21]}), d('l/Library#', 4, 6), d('l/print().', 10, 13, {L: [22]}),
                     d('l/impl#[Library]refresh().', 20, 24, {L: [41]}), d('l/plain().', 26, 27),
                     d('l/impl#[Catalogue]put().', 30, 32, {L: [42]}), d('l/tests/t().', 40, 43, test=True)])
        u, t = lambda x: f'{L}#l/{x}', f'{L}#l/tests/t().'
        gated = frozenset({u('print().'), u('impl#[Library]refresh().'), u('plain().'), u('impl#[Catalogue]put().')})
        out, _uses, place, units, lifts, *_rest = follow_stage(
            refs, [(t, L, 'stay', 'index', '', 'its file')], {t: ('stay', 'index')},
            {L: 'index', u('FolderRows#'): 'served'}, {'store': 1, 'index': 3, 'served': 9},
            {'index': {'store'}, 'served': {'index', 'store'}}, {}, frozenset(), lambda f: [''] * 50, 'B1a', 'B1a', gated=gated)
        self.assertEqual((place.get(u('print().')), place.get(u('impl#[Library]refresh().')), out[0][3]), ('served',) * 3)
        self.assertEqual((place.get(u('plain().')), place.get(u('impl#[Catalogue]put().'))), (None, None))
        up = u('impl#[Library]refresh().')
        self.assertEqual(([r[0] for r in units], [r[0] for r in lifts]), ([up, u('print().')], [up]))
        self.assertEqual(less_followed([(u('print().'), 'store', 'index'), (u('plain().'), 'store', 'index')], units, lifts),
                         [(u('plain().'), 'store', 'index')])

    def test_a_test_types_methods_stay_with_their_type(self):
        """Rust keeps an inherent method in its type's crate, so a test type's follow no users of their own (tables of
        8902d4902: catalogue's Folders kept in store, its `new` and every method lifted to app): they stand where the type
        does, their users reaching them there. Where one names what stands above, the type goes up, its methods with it."""
        from b0 import follow_stage
        R, A, pre = 'crates/store/src/r.rs', 'crates/app/src/t.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False, f=R, crate='store'):
            r = {'file': f, 'line': a, 'span': [a, b], 'crate': crate, 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('r/high().', 1, 2, {R: [36]}), d('r/testing/', 10, 40), d('r/testing/Kept#', 11, 13, {A: [3], R: [51]}),
                     d('r/testing/impl#[Kept]new().', 15, 17, {A: [3]}), d('r/testing/Up#', 30, 32, {R: [34]}),
                     d('r/testing/impl#[Up]new().', 35, 37, {R: [61]}), d('r/testing/impl#[Up]plain().', 38, 39, {R: [61]}),
                     d('r/tests/low().', 50, 52, test=True), d('r/tests/up().', 60, 62, test=True),
                     d('t/tests/far().', 2, 4, test=True, f=A, crate='app')])
        rows = [(R + '#r/tests/low().', R, 'stay', 'store', '', ''), (R + '#r/tests/up().', R, 'stay', 'store', '', ''),
                (A + '#t/tests/far().', A, 'move', 'api', '', '')]
        out, _uses, place, _units, lifts, *_rest = follow_stage(
            refs, rows, {r[0]: (r[2], r[3]) for r in rows}, {R + '#r/high().': 'served'},
            {'store': 1, 'served': 6, 'app': 9, 'api': 11},
            {'store': set(), 'served': {'store'}, 'app': {'served', 'store'}, 'api': {'app', 'served', 'store'}}, {}, frozenset(),
            lambda f: [''] * 70, 'B1a', 'B1a', public=frozenset({pre + 'r/testing/'}))
        self.assertEqual(lifts, [])
        self.assertEqual((place.get(R + '#r/testing/Kept#', 'store'), place.get(R + '#r/testing/Up#')), ('store', 'served'))
        self.assertEqual({r[0]: r[3] for r in out}, {R + '#r/tests/low().': 'store', R + '#r/tests/up().': 'served',
                                                     A + '#t/tests/far().': 'api'})

    def test_a_test_only_file_with_a_rule_of_its_own_goes_there_whole(self):
        """The placing leaves test-only files out, so a rule's row for one did nothing (tables of 8902d4902: recorded.rs,
        whose recorded answers reach's stand-ins read, kept in store below neither): its file, its items and its tests go
        where the row says."""
        from b0 import follow_stage
        R, S, pre = 'crates/store/src/recorded.rs', 'crates/store/src/reach.rs', 'rust-analyzer cargo fix 0.1.0 '
        refs = {pre + 'recorded/unlike().': {'file': R, 'line': 1, 'span': [1, 3], 'crate': 'store', 'refs': {S: [6], R: [11]}},
                pre + 'recorded/t().': {'file': R, 'line': 10, 'span': [10, 12], 'crate': 'store', 'test': True, 'refs': {}},
                pre + 'reach/answer().': {'file': S, 'line': 5, 'span': [5, 7], 'crate': 'store', 'refs': {}}}
        t = R + '#recorded/t().'
        out, _uses, place, units, *_rest = follow_stage(
            refs, [(t, R, 'stay', 'store', '', 'its crate')], {t: ('stay', 'store')}, {S: 'core'}, {'core': 0, 'store': 1},
            {'core': set(), 'store': {'core'}}, {}, frozenset({R}), lambda f: [''] * 13, 'B1a', 'B1a', ruled={R: 'core'})
        self.assertEqual((out[0][2:4], place.get(R), place.get(R + '#recorded/unlike().')), (('move', 'core'), 'core', 'core'))
        self.assertEqual([r[:4] for r in units], [(R, 'store', 'core', '13')])

    def test_a_staying_fixtures_users_are_counted_per_crate(self):
        """A `*_for_tests` fn or test support with a staying up-reference: its users counted per crate they end in, each
        user item once, for the owner's question (stores_for_tests, 2026-12-19). Other items are not counted."""
        from up_references import fixture_users
        R, pre = 'crates/base/src/app/library.rs', 'rust-analyzer cargo fix 0.1.0 '
        T = 'crates/base/src/app/t_tests.rs'

        def d(desc, a, b, refs=None, test=False, f=R):
            r = {'file': f, 'line': a, 'span': [a, b], 'crate': 'base', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('app/library/impl#[Library]stores_for_tests().', 10, 12, {T: [3, 4, 8, 13]}),
                     d('app/library/plain().', 20, 22, {T: [3]}),
                     d('t_tests/a().', 2, 5, test=True, f=T), d('t_tests/b().', 7, 9, test=True, f=T),
                     d('t_tests/c().', 12, 14, test=True, f=T)])
        homes = {T + '#t_tests/a().': 'requests', T + '#t_tests/b().': 'incoming'}
        stays = [(R, 11, R + '#app/library/impl#[Library]stores_for_tests().', 'p#x', 'playlists', 'stays'),
                 (R, 21, R + '#app/library/plain().', 'p#x', 'playlists', 'stays')]
        self.assertEqual(fixture_users(refs, {}, homes, {}, stays), [
            (R + '#app/library/impl#[Library]stores_for_tests().', 'base', 1),
            (R + '#app/library/impl#[Library]stores_for_tests().', 'incoming', 1),
            (R + '#app/library/impl#[Library]stores_for_tests().', 'requests', 1)])

    def test_a_const_inside_a_test_fn_is_no_test_support(self):
        """rust-analyzer gives a const inside a fn a symbol without the fn (`tests/G.`, several fns' sharing it): one whose
        definition lies inside a fn's span is that fn's own, never promoted nor followed (tables 130: requests' G and R)."""
        from up_references import shared_support, support_follows
        R, pre = 'crates/requests/src/app/requests.rs', 'rust-analyzer cargo fix 0.1.0 '

        def d(desc, a, b, refs=None, test=False):
            r = {'file': R, 'line': a, 'span': [a, b], 'crate': 'requests', 'refs': refs or {}}
            if test:
                r['test'] = True
            return pre + desc, r
        refs = dict([d('app/requests/tests/G.', 3, 3, {R: [4, 13]}),
                     d('app/requests/tests/a().', 2, 6, test=True), d('app/requests/tests/c().', 12, 17, test=True)])
        homes = {R + '#app/requests/tests/a().': 'incoming'}
        tests = {R + '#app/requests/tests/a().', R + '#app/requests/tests/c().'}
        self.assertEqual(shared_support(refs, {}, homes, {}, tests), [])
        self.assertEqual(support_follows(refs, {}, {R + '#app/requests/tests/a().': 'incoming',
                                                    R + '#app/requests/tests/c().': 'incoming'}, {}, tests), [])

    def test_test_support_follows_only_users_that_moved_and_goes_with_its_file(self):
        """A helper used only from another crate today, by users that stay, has not lost them and stays (records'
        missing_tests helper used by playing's tests); one in a file moving whole is already where its file goes."""
        from up_references import support_follows
        pre, D, P, M = 'rust-analyzer cargo fix 0.1.0 ', 'crates/records/src/d.rs', 'crates/playing/src/p.rs', 'crates/incoming/src/m.rs'
        refs = {pre + 'd/missing_tests/holder_of().': {'file': D, 'line': 3, 'span': [3, 5], 'crate': 'records', 'refs': {P: [11]}},
                pre + 'p/tests/uses().': {'file': P, 'line': 10, 'span': [10, 12], 'crate': 'playing', 'test': True, 'refs': {}},
                pre + 'm/tests/helper().': {'file': M, 'line': 3, 'span': [3, 5], 'crate': 'incoming', 'refs': {M: [11]}},
                pre + 'm/tests/t().': {'file': M, 'line': 10, 'span': [10, 12], 'crate': 'incoming', 'test': True, 'refs': {}}}
        self.assertEqual(support_follows(refs, {M: 'requests'}, {M + '#m/tests/t().': 'requests'}, {}), [])

    def test_a_kept_test_goes_with_what_its_helpers_use_transitively(self):
        """A test's home counts what it reaches through its test helpers, transitively (fix 3, 2026-12-19: s2_tests'
        staying tests reach arrival_job::KIND through settled() and arrival_job())."""
        from b0 import b0_follow
        T, S, J = 's2.rs#s2/stays().', 's2.rs#s2/settled().', 's2.rs#s2/arrival_job().'
        rows = [(T, 's2.rs', 'stay', 'requests', '', 'requests sees every owner it calls')]
        found = [('s2.rs', 44, J, 'j.rs#j/KIND.', 'incoming', 'stays')]
        helpers = {T: {S}, S: {J}, J: set()}
        rows, uses = b0_follow(rows, {T: ('stay', 'requests')}, found, {'incoming': 8, 'requests': 8}, helpers)
        self.assertEqual((rows[0][2], rows[0][3], uses[T]), ('move', 'incoming', ('move', 'incoming')))

    def test_a_helper_in_a_test_file_is_support_though_the_index_marks_it_a_test(self):
        """The index marks a test file's every fn a test; the test fns are those with test-moves rows (`tests`), so a
        helper there is support: its edges are read and it follows (s2_tests' settled() and arrival_job())."""
        from up_references import helper_edges, support_follows
        pre, T = 'rust-analyzer cargo fix 0.1.0 ', 'crates/requests/src/app/s2_tests.rs'
        refs = {pre + 'app/s2_tests/settled().': {'file': T, 'line': 3, 'span': [3, 5], 'crate': 'requests', 'test': True,
                                                   'refs': {T: [11]}},
                pre + 'app/s2_tests/t().': {'file': T, 'line': 10, 'span': [10, 12], 'crate': 'requests', 'test': True, 'refs': {}}}
        tests = {T + '#app/s2_tests/t().'}
        self.assertEqual(helper_edges(refs, tests), {T + '#app/s2_tests/t().': {T + '#app/s2_tests/settled().'}})
        self.assertEqual(support_follows(refs, {}, {T + '#app/s2_tests/t().': 'incoming'}, {}, tests),
                         [(T + '#app/s2_tests/settled().', 'requests', 'incoming', 'as it is')])

    def test_followers_are_rows_of_the_movers_own_tables(self):
        """Reuse over a third table (2026-12-19): one following as it is is a target-units row (unit, from, to, lines, why);
        a method becoming a free fn has a lifts row too, with a lifts-calls row per call (its name's span, as the index gives it)."""
        from b0 import follow_rows
        pre, R = 'rust-analyzer cargo fix 0.1.0 ', 'crates/requests/src/app/mod.rs'
        refs = {pre + 'app/testing/by().': {'file': R, 'line': 10, 'span': [10, 14], 'crate': 'requests'},
                pre + 'app/testing/impl#[Fx]row().': {'file': R, 'line': 20, 'span': [20, 22], 'crate': 'requests',
                                                      'sites': {'crates/requests/src/app/t_tests.rs': [[8, 12, 15]]}}}
        follows = [(R + '#app/testing/by().', 'requests', 'incoming', 'as it is'),
                   (R + '#app/testing/impl#[Fx]row().', 'requests', 'incoming', 'a free fn taking its receiver')]
        units, lifts, calls = follow_rows(follows, refs, 'B0')
        why = 'B0: test support whose users have all moved to incoming follows them'
        self.assertEqual(units, [(R + '#app/testing/by().', 'requests', 'incoming', '5', why),
                                 (R + '#app/testing/impl#[Fx]row().', 'requests', 'incoming', '3', why)])
        self.assertEqual(lifts, [(R + '#app/testing/impl#[Fx]row().', 'incoming', why + ', a free fn of its testing module')])
        self.assertEqual(calls, [('crates/requests/src/app/t_tests.rs', 8, 12, 8, 15, R + '#app/testing/impl#[Fx]row().',
                                  'a call of a test helper made a free fn of incoming\'s testing module')])

    def test_a_whole_test_file_row_reads_its_crate_from_its_path_and_its_lines_from_the_file(self):
        """A test-only file is in no production table (files.tsv): its row takes its crate from its path and its lines from
        the file (tables 127: gate's moved_tests.rs came out with no crate and no lines, and the run fell over)."""
        from b0 import whole_file_row
        self.assertEqual(whole_file_row('crates/gate/src/moved_tests.rs', 'incoming', 'B0', ['a', 'b', 'c']),
                         ('crates/gate/src/moved_tests.rs', 'gate', 'incoming', '3', 'B0: a test file whose tests all move to incoming, whole'))

    def test_a_test_only_file_is_known_by_its_name_or_its_test_cfg(self):
        """A test-only file: a `_tests.rs` or `tests.rs` file the index holds, or a module file under a test cfg
        (`test_mods`); the production tables hold neither (tables 128: arrival_row_tests.rs not moved whole)."""
        from b0 import test_only_files
        files = ['crates/r/src/app/arrival_row_tests.rs', 'crates/r/src/app/tests.rs', 'crates/r/src/app/mod.rs',
                 'crates/r/src/app/latest.rs']
        self.assertEqual(test_only_files(files, ['crates/r/src/app/fixture.rs']), {
            'crates/r/src/app/arrival_row_tests.rs', 'crates/r/src/app/tests.rs', 'crates/r/src/app/fixture.rs'})

    def test_a_test_modules_path_attribute_names_its_file_beside_the_declaring_one(self):
        """`#[cfg(test)] #[path = "x.rs"] mod x;` names x.rs beside the declaring file, the compiler's own reading; without a
        path a module of `a.rs` lies in `a/` (tables 128: eight `#[path]` test files missing from test-mods.txt)."""
        from cfg_test import test_mod_files
        lines = ['#[cfg(test)]', '#[path = "cover_steps_tests.rs"]', 'mod cover_steps_tests;', '', '#[cfg(test)]', 'mod more;',
                 '#[cfg(any(test, feature = "test-utils"))]', 'pub mod testing;']
        self.assertEqual(test_mod_files('crates/api/src/api/records.rs', lines), [
            'crates/api/src/api/cover_steps_tests.rs', 'crates/api/src/api/records/more.rs', 'crates/api/src/api/records/more/mod.rs',
            'crates/api/src/api/records/testing.rs', 'crates/api/src/api/records/testing/mod.rs'])
        self.assertEqual(test_mod_files('crates/api/src/lib.rs', ['#[cfg(test)]', 'mod t;']), ['crates/api/src/t.rs', 'crates/api/src/t/mod.rs'])

    def test_in_the_plan_a_b1b_or_moving_test_follows_too_and_a_cycle_is_listed(self):
        """B1a compiles on its own (the owner's phasing): a b1b test goes to the highest crate of everything it reaches, and a
        moving test whose crate cannot see something it reaches goes higher (the owner's rule (2), 2026-12-18, adopted in
        B1a); a test no crate sees everything from is listed (the only case for the owner)."""
        from b0 import b0_follow, stuck_tests
        A, B, C = 'r.rs#r/tests/a().', 'r.rs#r/tests/b().', 'r.rs#r/tests/c().'
        rows = [(A, 'r.rs', 'b1b', '', 'm', 'its owners lie in two crates'), (B, 'r.rs', 'move', 'incoming', 'm', 'its owner'),
                (C, 'r.rs', 'b1b', '', 'm', 'its owners lie in two crates')]
        found = [('r.rs', 3, A, 'l.rs#l/x().', 'listening', 'stays'), ('r.rs', 4, A, 'a.rs#a/y().', 'app', 'stays'),
                 ('r.rs', 8, B, 'a.rs#a/y().', 'app', 'moves'),
                 ('r.rs', 9, C, 'i.rs#i/x().', 'api', 'stays'), ('r.rs', 9, C, 'p.rs#p/y().', 'server', 'stays')]
        tier = {'listening': 6, 'incoming': 8, 'playing': 8, 'records': 6, 'app': 9, 'api': 11, 'server': 11}
        out, uses = b0_follow(rows, {A: ('b1b', ''), B: ('move', 'incoming'), C: ('b1b', '')}, found, tier, {}, 'B1a')
        why = "B1a: goes with the items it uses that the move places out of its crate's reach: app"
        self.assertEqual([r[2:4] for r in out], [('move', 'app'), ('move', 'app'), ('b1b', '')])
        self.assertEqual(out[0][5], why)
        self.assertEqual(stuck_tests(out, found, tier, {}), [(C, ['api', 'server'])])

    def test_a_test_spread_over_sibling_crates_goes_to_app(self):
        """A test whose references spread over sibling crates, no single highest, goes to app as a wiring test, by meaning
        (the owner, 2026-12-19, by question); one reaching above app with no single highest is still stuck."""
        from b0 import b0_follow, stuck_tests
        A, B = 's.rs#s/tests/a().', 's.rs#s/tests/b().'
        rows = [(A, 's.rs', 'b1b', '', 'm', 'sibling owners: playlists, served'),
                (B, 's.rs', 'b1b', '', 'm', 'sibling owners: api, server')]
        found = [('s.rs', 3, A, 'p.rs#p/x().', 'playlists', 'stays'), ('s.rs', 4, A, 'v.rs#v/y().', 'served', 'stays'),
                 ('s.rs', 9, B, 'q.rs#q/x().', 'api', 'stays'), ('s.rs', 9, B, 'w.rs#w/y().', 'server', 'stays')]
        tier = {'store': 3, 'playlists': 6, 'served': 6, 'app': 9, 'api': 11, 'server': 11}
        out, _ = b0_follow(rows, {A: ('b1b', ''), B: ('b1b', '')}, found, tier, {}, 'B1a')
        self.assertEqual([r[2:4] for r in out], [('move', 'app'), ('b1b', '')])
        self.assertEqual(stuck_tests(out, found, tier, {}), [(B, ['api', 'server'])])

    def test_a_waiting_test_that_keeps_a_method_low_moves_up(self):
        """The owner, 2026-12-21, by question: a waiting test calling a method of a trait beside its crate kept the method's body
        in store, which closed a crate cycle. It goes where both are seen: app for sibling crates, else the higher of the two. A
        test held by a private item waits still: its item is made test-visible first."""
        from b0 import b0_follow, held_low
        F, M, pre = 'i.rs', 's.rs#s/impl#[Hub]file_of().', 'rust-analyzer cargo fix 0.1.0 '
        A, B, C = (f'{F}#i/tests/{t}().' for t in 'abc')
        refs = {pre + f'i/tests/{t}().': {'file': F, 'line': n, 'span': [n, n + 4], 'crate': 'incoming', 'test': True, 'refs': {}}
                for t, n in (('a', 10), ('b', 20), ('c', 30))}
        rows = [(A, F, 'b1b', '', M, 'uses i.rs#i/moved()., in incoming, which playing cannot see'), (B, F, 'stay', 'incoming', M, 'w'),
                (C, F, 'b1b', '', M, 'uses i.rs#i/own()., private in incoming')]
        uses = [(F, n, 4, n, 11, M, how, 'w') for n, how in ((12, 'in_store'), (22, 'use'), (32, 'in_store'))]
        tier = {'store': 3, 'incoming': 8, 'playing': 8, 'api': 10, 'app': 9}
        for owner, home in (('playing', 'app'), ('api', 'api')):
            found = held_low(uses, rows, refs, {M: owner}, {F: 'incoming'})
            out, _ = b0_follow(rows, {}, found, tier, {}, 'B1a')
            self.assertEqual([r[2:4] for r in out], [('move', home), ('stay', 'incoming'), ('b1b', '')])

    def test_a_moving_helpers_own_lines_hold_no_staying_test(self):
        """A helper's lines judged from its new place are its own break, not its staying caller's: a staying test follows only
        lines of staying items (its own and its helpers'), a moving test its own lines too (tables 130: a test file moving
        whole read as stuck before its move)."""
        from b0 import b0_follow, stuck_tests
        A, H = 'r.rs#r/tests/a().', 'r.rs#r/tests/h().'
        rows = [(A, 'r.rs', 'stay', '', 'm', 'its crate sees its owners')]
        found = [('r.rs', 3, A, 'l.rs#l/x().', 'listening', 'stays'), ('r.rs', 8, H, 'r.rs#r/y().', 'records', 'moves')]
        tier = {'listening': 6, 'records': 6, 'app': 9}
        out, _ = b0_follow(rows, {A: ('stay', '')}, found, tier, {A: {H}})
        self.assertEqual([r[2:4] for r in out], [('move', 'listening')])
        self.assertEqual(stuck_tests(out, found, tier, {A: {H}}), [])

    def test_a_tests_methods_are_only_b0s_trait_methods(self):
        """A method with no B0 traits row stays an inherent method where it is: a moved test calls it as it is, so B0's
        test-moves names only its trait methods (B0 dry run 3); an entry with no B0 traits row is refused."""
        from b0 import b0_tests, methods_untraited
        moves = [('t#a().', 'r.rs', 'move', 'requests', 'm#req().,m#cat().', 'w'), ('t#b().', 's.rs', 'stay', 'store', 'm#cat().', 'w')]
        rows, _uses = b0_tests(moves, {'requests'}, {'r.rs': 'incoming', 's.rs': 'store'}.get, 'B0', {'m#req().'})
        self.assertEqual([r[4] for r in rows], ['m#req().', ''])
        self.assertEqual(methods_untraited(rows, {'m#req().'}), [])
        self.assertEqual(methods_untraited(moves, {'m#req().'}),
                         ["b0: test-moves names a method with no B0 traits row: t#a(). calls m#cat().",
                          "b0: test-moves names a method with no B0 traits row: t#b(). calls m#cat()."])

    def test_the_kinds_b0_takes_are_counted_and_a_missing_one_named(self):
        from b0 import b0_kinds
        units = [('x.rs', 'store', 'requests', 10, ''), ('x.rs#a.', 'store', 'requests', 3, '')]
        uses = [('f', 1, 2, 1, 3, 'u', 'use', ''), ('f', 2, 2, 2, 3, 'u', 'in_store', '')]
        self.assertEqual(b0_kinds(units, [('u', 'RequestsData', 'requests', 'f', '')], [], [('gate', 'file-changes')], uses), [
            ('whole files', '1', 'taken'), ('span cuts', '1', 'taken'), ('trait receiver', '1', 'taken'),
            ('lifts', '0', 'missing'), ('renames by table', '1', 'taken'), ('in_store forwarders', '1', 'kept-home calls below a trait')])

    def test_support_is_cut_to_what_the_moving_tests_reach(self):
        """A support row stays where a moving test's lines, or a kept support item's, reference its unit."""
        from b0 import b0_support
        F, pre = 'crates/store/src/x.rs', 'rust-analyzer cargo fix 0.1.0 '
        refs = {pre + 'x/tests/moves().': {'file': F, 'line': 10, 'span': [10, 14]},
                pre + 'x/tests/stays().': {'file': F, 'line': 20, 'span': [20, 24]},
                pre + 'x/testing/fixture().': {'file': F, 'line': 30, 'span': [30, 34], 'refs': {F: [11]}},
                pre + 'x/testing/inner().': {'file': F, 'line': 40, 'span': [40, 41], 'refs': {F: [31]}},
                pre + 'x/testing/other().': {'file': F, 'line': 50, 'span': [50, 51], 'refs': {F: [21]}}}
        rows = [(F + '#x/testing/fixture().', 'store', 'private', 'pub', 'p'), (F + '#x/testing/inner().', 'store', 'private', 'pub', 'p'),
                (F + '#x/testing/other().', 'store', 'private', 'pub', 'p')]
        moves = [(F + '#x/tests/moves().', F, 'move', 'requests', '', ''), (F + '#x/tests/stays().', F, 'stay', 'store', '', '')]
        self.assertEqual(b0_support(refs, rows, moves), rows[:2])

    def test_b0s_renames_keep_the_rules_form_header_and_all(self):
        """The mover reads b0/renames.tsv as it reads rules/renames.tsv: its header a `#` line (B0 dry run 1 stopped on
        one without); a header of another form is refused."""
        from b0 import header_differs, renames_lines
        import tempfile
        with tempfile.NamedTemporaryFile('w', suffix='.tsv', delete=False, encoding='utf-8') as f:
            f.write("# today's crate\tits name after 0.20\twhy\ngate\tfile-changes\tw\nlibrary\tindex\tw\n")
        lines = renames_lines(f.name, {'gate': 'file-changes'}, 'B0')
        self.assertEqual(lines, ["# today's crate\tits name after 0.20\twhy\n", 'gate\tfile-changes\tB0\n'])
        self.assertEqual(header_differs(lines, f.name), [])
        self.assertEqual(header_differs(["today's crate\tits name after B0\twhy\n"], f.name),
                         ["b0: renames.tsv's header is not rules/renames.tsv's: today's crate\tits name after B0\twhy"])
        os.unlink(f.name)

    def test_b0s_places_and_new_crates_keep_only_what_b0_moves_and_fills(self):
        """rules/places.tsv places whole files and rules/new-crates.tsv names the crates the move makes; the mover refuses a
        place for a file the plan does not move whole, and a new crate nothing fills (B0 dry run 2): B0's copies keep the
        rules' header as it is and only the rows B0 takes, and a row B0 does not take is refused."""
        from b0 import cut_rules, rows_refused
        import tempfile
        with tempfile.NamedTemporaryFile('w', suffix='.tsv', delete=False, encoding='utf-8') as f:
            f.write('# a whole file\tits path\twhy\ncrates/library/src/ids.rs\tids/served.rs\tw\ncrates/base/src/x.rs\tx.rs\tw\n')
        places = f.name
        with tempfile.NamedTemporaryFile('w', suffix='.tsv', delete=False, encoding='utf-8') as f:
            f.write('# a crate the move makes\twhat it holds\naccounts\tsign-in\n')
        crates = f.name
        whole, filled = {'crates/base/src/x.rs'}, {'requests', 'incoming'}
        self.assertEqual(cut_rules(places, whole), ['# a whole file\tits path\twhy\n', 'crates/base/src/x.rs\tx.rs\tw\n'])
        self.assertEqual(cut_rules(crates, filled), ['# a crate the move makes\twhat it holds\n'])
        self.assertEqual(rows_refused(cut_rules(places, whole), whole, 'places.tsv', 'a file B0 does not move whole'), [])
        self.assertEqual(rows_refused(['# h\n', 'accounts\tsign-in\n'], filled, 'new-crates.tsv', 'a crate B0 does not fill'),
                         ['b0: new-crates.tsv names a crate B0 does not fill: accounts'])
        os.unlink(places)
        os.unlink(crates)

    def test_the_b0_rules_name_the_crates_moved_and_renamed(self):
        from b0 import b0_rules
        import tempfile
        with tempfile.NamedTemporaryFile('w', suffix='.tsv', delete=False, encoding='utf-8') as f:
            f.write('# crate\tkind\twhy\nrequests\tmoves\tw\nincoming\tmoves\tw\nfile-changes\trenamed\tw\n')
        self.assertEqual(b0_rules(f.name, {'file-changes': 'gate', 'index': 'library'}),
                         ({'requests', 'incoming'}, {'gate': 'file-changes'}, 'w'))
        os.unlink(f.name)


class LocalHolders(unittest.TestCase):
    """A local item (a unit defined inside a function's lines: a const, a type, a helper fn) goes where the function holding
    it goes: the mover holds it there, so the plan places it there too."""

    def test_a_unit_inside_a_functions_lines_is_held_by_the_innermost_function(self):
        from locals import holders
        f = 'crates/store/src/c.rs'
        units = {f + '#c/here_in().': (f, 10, 30),       # (file, first line, lines)
                 f + '#c/ARTIST.': (f, 12, 2),          # a local const of here_in
                 f + '#c/inner().': (f, 15, 6),         # a local fn of here_in, holding its own
                 f + '#c/DEEP.': (f, 16, 1),
                 f + '#c/Kind#': (f, 50, 8),            # a struct, holding its fields: no function holds them
                 f + '#c/Kind#field.': (f, 51, 1),
                 f + '#c/impl#[Kind]assign().': (f, 60, 20),
                 f + '#c/ByName#': (f, 62, 1),          # a local type of a method
                 'crates/store/src/d.rs#d/OTHER.': ('crates/store/src/d.rs', 12, 1)}
        self.assertEqual(holders(units), {f + '#c/ARTIST.': f + '#c/here_in().', f + '#c/inner().': f + '#c/here_in().',
                                          f + '#c/DEEP.': f + '#c/inner().', f + '#c/ByName#': f + '#c/impl#[Kind]assign().'})

    def test_a_reference_to_a_local_from_outside_its_holder_is_a_namesake(self):
        """Two functions' local items of one name share one symbol in the index: a reference to it from a function
        neither holding it nor held inside its holder names that function's own local, not the other's."""
        from locals import namesake
        f = 'crates/records/src/d.rs#d/'
        held_by = {f + 'Search#': f + 'release_group().', f + 'inner().': f + 'release_group().'}
        self.assertTrue(namesake(f + 'artist_by_name().', f + 'Search#', held_by))
        self.assertFalse(namesake(f + 'release_group().', f + 'Search#', held_by))
        self.assertFalse(namesake(f + 'inner().', f + 'Search#', held_by))
        self.assertFalse(namesake(f + 'artist_by_name().', f + 'MbArtist#', held_by))

    def test_a_row_moving_a_local_item_is_refused(self):
        """A local item goes only with its holder, in its body: a target-units row of its own is a finding (dry run 11), and
        the plan writes none."""
        from locals import local_rows
        f = 'crates/store/src/c.rs'
        held_by = {f + '#c/ByName#': f + '#c/impl#[Kind]assign().'}
        rows = [(f + '#c/ByName#', 'store', 'app', 1, 'a local item'), (f + '#c/impl#[Kind]assign().', 'store', 'app', 20, 'mixed')]
        self.assertEqual(local_rows(rows, held_by),
                         [f'target-units: a row for a local item, which goes only with its holder ({f}#c/impl#[Kind]assign().): '
                          f'{f}#c/ByName#'])
        self.assertEqual(local_rows(rows[1:], held_by), [])



class OwnTypeMakers(unittest.TestCase):
    """A method building or returning its own type stays with its type, as a method (C-CTOR, the owner, 2026-12-17): its
    body builds it (`Self { .. }`, `Self(..)`, its name so), or what it returns names it (`Self`, its name). Its type is
    the impl's, of the method's own crate: the one in the method's file, else the only one of that name in the crate."""
    F, G, H = 'crates/store/src/c.rs', 'crates/store/src/g.rs', 'crates/core/src/r.rs'
    SRC = {F: ['/// Rules.',                                                    # 1
               'pub struct Rules(u32);',                                        # 2
               'impl Rules {',                                                  # 3
               '    /// New rules, by a {braced} word in Self\'s docs.',       # 4
               '    pub fn new(n: u32) -> Rules {',                             # 5
               '        Self(n)',                                               # 6
               '    }',                                                         # 7
               '    pub fn count(&self) -> u32 {',                              # 8
               '        self.0',                                                # 9
               '    }',                                                         # 10
               '}'],                                                            # 11
           G: ['impl Rules {',                                                  # 1
               '    pub fn with(self, n: u32) -> Result<Self> {',               # 2
               '        Ok(Rules::new(n))',                                     # 3
               '    }',                                                         # 4
               '}',                                                             # 5
               'impl Hub {',                                                    # 6
               '    pub fn open(path: &str) -> Result<()> {',                   # 7
               '        let hub = Hub { path: path.into() };',                  # 8
               '        hub.check()',                                           # 9
               '    }',                                                         # 10
               '    pub fn rules(&self) -> Rules {',                            # 11
               '        Rules::new(1)',                                         # 12
               '    }',                                                         # 13
               '}'],                                                            # 14
           H: ['pub struct Rules;']}
    UNITS = {F + '#c/Rules#': (F, 'store', 1, 2),
             F + '#c/impl#[Rules]new().': (F, 'store', 4, 4),       # returns its name, builds Self(..)
             F + '#c/impl#[Rules]count().': (F, 'store', 8, 3),     # neither
             G + '#g/impl#[Rules]with().': (G, 'store', 2, 3),      # its type in another file of its crate
             G + '#g/Hub#': (G, 'store', 20, 3),
             G + '#g/impl#[Hub]open().': (G, 'store', 7, 4),        # builds its type by its name
             G + '#g/impl#[Hub]rules().': (G, 'store', 11, 3),      # returns another type: not its own
             H + '#r/Rules#': (H, 'core', 1, 1)}                    # a namesake in another crate

    def text_of(self, f, first, n):
        return '\n'.join(self.SRC[f][first - 1:first - 1 + n])

    def test_a_method_building_or_returning_its_own_type_is_held_to_its_type(self):
        from ctor import makers
        F, G = self.F, self.G
        self.assertEqual(makers(self.UNITS, self.text_of), {F + '#c/impl#[Rules]new().': F + '#c/Rules#',
                                                            G + '#g/impl#[Rules]with().': F + '#c/Rules#',
                                                            G + '#g/impl#[Hub]open().': G + '#g/Hub#'})

    def test_a_type_named_twice_in_the_crate_and_not_in_the_file_is_none(self):
        from ctor import makers
        units = dict(self.UNITS, **{'crates/store/src/k.rs#k/Rules#': ('crates/store/src/k.rs', 'store', 1, 1)})
        self.assertNotIn(self.G + '#g/impl#[Rules]with().', makers(units, self.text_of))


class MoverFreeFunctions(unittest.TestCase):
    """Which methods away become free functions where they are placed, by the owner's verdicts: a lift (at the top), an
    `other` method whose verdict is `free` (rules/residue.tsv, 2026-12-10), and a hub's method taking no receiver. A
    `with-type` method stays with its type; one building its type from its fields is a finding (as a free function it
    would need them widened)."""
    PRE = 'rust-analyzer cargo fix 0.1.0 '
    F = 'crates/store/src/x.rs'
    SRC = {F: ['impl Hub {',                                                   # 0
               '    pub fn read_rows(&self) -> u32 { 1 }',                     # 1  a lift
               '    pub fn open_with(file: &str) -> Result<Self> { Self::open_as_is(file) }',  # 2  no receiver
               '    pub fn open_as_is(file: &str) -> Result<Self> {',          # 3  no receiver, builds Self
               '        Ok(Self { file: file.into() })',                       # 4
               '    }',                                                        # 5
               '    pub fn rows(&self) -> u32 { self.n }',                     # 6  a hub's method
               '}',                                                            # 7
               'impl Take {',                                                  # 8
               '    pub fn pair(&mut self, a: i64) { self.to.insert(a); }',    # 9  other, free
               '    pub fn new(n: u32) -> Self { Self { n } }',                # 10 other, free, builds Self
               '    pub fn length(&self) -> u32 { 4 }',                        # 11 other, with-type
               '}'],
           'crates/served/src/a.rs': ['pub fn page(db: &DiscographyDb, t: &mut Take) -> u32 {',
                                      '    t.pair(1); db.rows()', '}']}

    def refs(self):
        def m(name, line, end=None, sites=None):
            return {'file': self.F, 'line': line, 'span': [line, line if end is None else end], 'crate': 'store',
                    'sites': sites or {}}
        a = 'crates/served/src/a.rs'
        return {self.PRE + 'x/impl#[Hub]read_rows().': m('read_rows', 1, sites={a: [[1, 2, 6]]}),
                self.PRE + 'x/impl#[Hub]open_with().': m('open_with', 2, sites={a: [[1, 20, 29]]}),
                self.PRE + 'x/impl#[Hub]open_as_is().': m('open_as_is', 3, 5),
                self.PRE + 'x/impl#[Hub]rows().': m('rows', 6, sites={a: [[1, 18, 22]]}),
                self.PRE + 'x/impl#[Take]pair().': m('pair', 9, sites={a: [[1, 6, 10]]}),
                self.PRE + 'x/impl#[Take]new().': m('new', 10),
                self.PRE + 'x/impl#[Take]length().': m('length', 11, sites={a: [[1, 30, 36]]}),
                self.PRE + 'db/DiscographyDb#': {'file': 'crates/records/src/db.rs', 'line': 0, 'span': [0, 0], 'crate': 'records',
                                                 'refs': {a: [0]}},
                self.PRE + 'a/page().': {'file': a, 'line': 0, 'span': [0, 2], 'crate': 'served'}}

    def away(self):
        def r(name, ty, crate, kind, fields=''):
            return {'method': f'{self.F}#x/impl#[{ty}]{name}().', 'type': ty, 'type unit': f'{self.F}#x/{ty}#',
                    'method placed in': crate, 'kind': kind, 'private fields read': fields, 'private methods called': ''}
        return [r('read_rows', 'Hub', 'app^', 'lift'), r('open_with', 'Hub', 'discography', 'hub'),
                r('open_as_is', 'Hub', 'discography', 'hub', 'file'), r('rows', 'Hub', 'discography', 'hub', 'n'),
                r('pair', 'Take', 'discography', 'other', 'to'), r('new', 'Take', 'base', 'other', 'n'),
                r('length', 'Take', 'media', 'other')]

    FREE = frozenset({'crates/store/src/x.rs#x/impl#[Take]pair().', 'crates/store/src/x.rs#x/impl#[Take]new().'})

    def line_of(self, f, n):
        return self.SRC[f][n]

    def test_the_methods_becoming_free_functions_and_what_builds_its_type(self):
        from mover_tables import free_methods
        rows, findings = free_methods(self.refs(), self.away(), self.FREE, self.line_of)
        u = lambda ty, name: f'{self.F}#x/impl#[{ty}]{name}().'
        # read_rows, a lift taking self, is its owner's trait's (TraitTables), no free function.
        self.assertEqual(rows, [(u('Hub', 'open_with'), 'discography', "no receiver: a free function of discography's"),
                                (u('Take', 'pair'), 'discography', "a free function of discography's (the owner's verdict)")])
        self.assertEqual(findings, [f"{u('Hub', 'open_as_is')}: builds its type from its fields: as a free function of "
                                    "discography's it needs them widened, or it stays with its type",
                                    f"{u('Take', 'new')}: builds its type from its fields: as a free function of base's it "
                                    "needs them widened, or it stays with its type"])

    def test_the_calls_of_each_free_function_are_lifts_calls_rows(self):
        from mover_tables import lift_rows
        rows, _ = lift_rows(self.refs(), self.away(), self.FREE, self.line_of)
        a = 'crates/served/src/a.rs'
        self.assertEqual([(r[2], r[5].rsplit(']', 1)[1], r[6]) for r in rows if r[0] == a],
                         [(6, 'pair().', "a call of a method made a free function of discography's"),
                          (20, 'open_with().', "a call of a method made a free function of discography's")])

    def test_handles_hold_hubs_alone(self):
        from mover_tables import hubs, sites_of
        handles = {'discography': 'crates/records/src/db.rs#db/DiscographyDb#'}
        rows, _ = hubs(self.away(), handles)
        self.assertEqual(rows, [('discography', f'{self.F}#x/Hub#', 'hub')])
        calls, findings = sites_of(self.refs(), self.away(), handles, {'crates/served/src/a.rs#a/page().': 'served'}, self.line_of)
        self.assertEqual(calls, [])
        self.assertEqual(findings, [], 'rows: a hub method called through the handle the caller holds, under its own name')


class TestTool(unittest.TestCase):
    def test_every_module_of_the_tool_compiles(self):
        """The unit tests import the steps one by one: the runner and the steps alike compile, or the run dies at its start."""
        here = os.path.dirname(os.path.abspath(__file__))
        for d in (here, os.path.join(here, 'steps')):
            for name in sorted(n for n in os.listdir(d) if n.endswith('.py')):
                with self.subTest(name=name), open(os.path.join(d, name), encoding='utf-8') as f:
                    compile(f.read(), name, 'exec')


class UpReferences(unittest.TestCase):
    """The up-reference check (the owner, 2026-12-19, by question): every reference, after the move, from an item to one
    placed in a crate the item's own cannot see; a dry run waits for none from a staying item."""
    PRE = 'rust-analyzer cargo fix 0.1.0 '
    TIER = {'store': 3, 'discography': 5, 'listening': 6, 'records': 6, 'app': 9}
    R = 'crates/records/src/r.rs'

    def d(self, desc, line, span=None, refs=None, test=False, f=None):
        r = {'file': f or self.R, 'line': line, 'crate': 'records', 'refs': refs or {}}
        if span:
            r['span'] = span
        if test:
            r['test'] = True
        return self.PRE + desc, r

    def test_a_fn_local_item_named_is_no_up_reference(self):
        """Two fns' local structs may share one symbol (`discover/Search#`, as consts do): a line naming an item defined
        inside a fn's span names that fn's own, never one across crates (tables 132: records' mb_artist_by_name read as
        naming discover's Search)."""
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/a().', 2, [2, 8]), self.d('r/Search#', 3, [3, 4], {R: [5, 13]}),
                     self.d('r/b().', 12, [12, 16])])
        placed = {R + '#r/a().': 'records', R + '#r/Search#': 'app', R + '#r/b().': 'records'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}), [])

    def test_an_enums_variant_goes_where_its_enum_goes_not_its_file(self):
        """A variant (`Kind#Genre#`) is placed with its enum, as a member with its type, not by its file's row (tables 130:
        base's words Kind stays in base while its file goes to records; KINDS and Kind's methods read as naming records)."""
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/Kind#', 2, [2, 6]), self.d('r/Kind#Genre#', 3, [3, 3], {R: [11]}),
                     self.d('r/KINDS.', 11, [11, 11])])
        placed = {R: 'listening', R + '#r/Kind#': 'records', R + '#r/KINDS.': 'records'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}), [])

    def test_a_staying_item_naming_one_out_of_its_reach_is_listed_and_one_in_reach_is_not(self):
        """Out of reach: placed above, or in a peer (OWN-1). A use line outside any item is its file's; a test is where its
        row puts it; a field is placed with its type; a moving item's line is listed as moving, not staying."""
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/KIND.', 2, [2, 2], {R: [1, 12, 31]}),         # placed in listening: a peer of records
                     self.d('r/Check#state.', 4, [4, 4], {R: [13]}),            # its type placed in app: above
                     self.d('r/LOW.', 6, [6, 6], {R: [14]}),                    # placed in store: below, seen
                     self.d('r/keeps().', 10, [10, 15]),                         # stays in records
                     self.d('r/tests/goes().', 30, [30, 32], test=True),         # its row moves it to listening
                     self.d('r/leaves().', 20, [20, 22], {})])
        refs[self.PRE + 'r/leaves().']['refs'] = {}
        refs[self.PRE + 'r/KIND.']['refs'][R].append(21)                       # leaves() goes to app, which sees listening
        placed = {R + '#r/KIND.': 'listening', R + '#r/Check#': 'app', R + '#r/LOW.': 'store', R + '#r/leaves().': 'app', R: 'records'}
        homes = {R + '#r/tests/goes().': 'listening'}
        self.assertEqual(up_references(refs, placed, self.TIER, homes), [
            (R, 1, R, R + '#r/KIND.', 'listening', 'stays'),
            (R, 12, R + '#r/keeps().', R + '#r/KIND.', 'listening', 'stays'),
            (R, 13, R + '#r/keeps().', R + '#r/Check#state.', 'app', 'stays')])

    def test_an_item_moving_where_it_cannot_see_what_it_names_is_listed_as_moving(self):
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/LATE.', 2, [2, 2], {R: [11]}), self.d('r/goes().', 10, [10, 12])])
        placed = {R + '#r/goes().': 'store', R: 'records'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}), [(R, 11, R + '#r/goes().', R + '#r/LATE.', 'records', 'moves')])

    def test_a_staying_items_call_through_a_forwarder_is_in_reach(self):
        """trait-uses' `in_store` rows: the mover keeps the body in the hub's crate as `<name>_in_store` and the call names that.
        Another line naming the method with no such row is listed as any other."""
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/LATE.', 2, [2, 2], {R: [11, 12]}), self.d('r/keeps().', 10, [10, 15])])
        placed = {R + '#r/LATE.': 'app', R: 'records'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}, forwarded={(R, 11, R + '#r/LATE.')}),
                         [(R, 12, R + '#r/keeps().', R + '#r/LATE.', 'app', 'stays')])

    def test_what_compiles_today_or_names_a_module_is_not_listed(self):
        """A reference whose two ends keep their crates compiles today (a renamed crate keeps its own); one to a crate
        depended on today is in reach, a crate the tiers do not name (today's library, test-utils) included; a module is a
        path, not an item (B0 run on 124d: library, test-utils and `use` lines of modules out of reach)."""
        from up_references import up_references
        R, L = self.R, 'crates/library/src/l.rs'
        refs = dict([self.d('l/Lib#', 2, [2, 4], {R: [11]}, f=L), self.d('r/OLD.', 6, [6, 6], {R: [12]}),
                     self.d('l/', 1, [1, 9], {R: [1]}, f=L), self.d('r/keeps().', 10, [10, 15])])
        for k in refs:
            refs[k]['crate'] = 'library' if refs[k]['file'] == L else 'records'
        placed = {R + '#r/OLD.': 'listening'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}, {'records': {'library', 'listening'}}, {}), [])
        self.assertEqual(up_references(refs, placed, self.TIER, {}, {'records': {'library'}}, {'records': 'files'}), [
            (R, 12, R + '#r/keeps().', R + '#r/OLD.', 'listening', 'stays')])

    def test_a_use_whose_readers_have_all_left_is_dropped_not_listed(self):
        """A file's own line (a `use`) naming an item whose every reader in that file has moved is dropped by the mover, so
        it is no up-reference; one with a reader staying is (tables 128: requests' testing `use` of intake_card's Row)."""
        from up_references import up_references
        R = self.R
        refs = dict([self.d('r/Row#', 2, [2, 2], {R: [1, 11]}), self.d('r/Kind#', 3, [3, 3], {R: [1, 21]}),
                     self.d('r/by().', 10, [10, 12]), self.d('r/keeps().', 20, [20, 22])])
        placed = {R + '#r/Row#': 'listening', R + '#r/Kind#': 'listening', R + '#r/by().': 'app', R: 'records'}
        self.assertEqual(up_references(refs, placed, self.TIER, {}), [
            (R, 1, R, R + '#r/Kind#', 'listening', 'stays'), (R, 21, R + '#r/keeps().', R + '#r/Kind#', 'listening', 'stays')])

    def test_the_lines_read_as_asked(self):
        from up_references import lines
        self.assertEqual(lines([('a.rs', 3, 'a.rs#x().', 'b.rs#Y#', 'app', 'stays')]), ['a.rs:3  a.rs#x()  names b.rs#Y  placed in app'])


class SplitFiles(unittest.TestCase):
    def test_a_file_is_split_where_its_items_end_in_two_crates(self):
        """The owner's rule (2026-12-21): until the move has landed, a point release touches no file the move splits. One going
        whole, one staying whole, one in a crate only renamed and an item dissolved split nothing; a test leaving does."""
        from split_files import split_files
        units = [('a.rs#x', 'a.rs', 'store'), ('a.rs#y', 'a.rs', 'store'), ('whole.rs#x', 'whole.rs', 'store'),
                 ('stays.rs#x', 'stays.rs', 'gate'), ('named.rs#x', 'named.rs', 'old'), ('named.rs#y', 'named.rs', 'old'),
                 ('gone.rs#x', 'gone.rs', 'store'), ('gone.rs#y', 'gone.rs', 'store'), ('t.rs#x', 't.rs', 'store'),
                 ('part.rs#x', 'part.rs', 'store'), ('part.rs#y', 'part.rs', 'store')]
        moved = [('a.rs#x', 'store', 'index^'), ('whole.rs', 'store', 'core'), ('named.rs#x', 'new', 'new'),
                 ('gone.rs#x', 'store', '-'), ('part.rs', 'store', 'app'), ('part.rs#y', 'store', 'served')]
        tests = [('t.rs#tests/a', 't.rs', 'move', 'app'), ('t.rs#tests/b', 't.rs', 'stay', 'store'),
                 ('whole.rs#tests/a', 'whole.rs', 'b1b', '')]
        self.assertEqual(split_files(units, moved, tests, {'old': 'new'}), {
            'a.rs': ['index', 'store'], 'part.rs': ['app', 'served'], 't.rs': ['app', 'store']})


class DocExamples(unittest.TestCase):
    """What the doc examples prove, before and after a move (doc_examples)."""

    def test_an_example_is_known_by_its_code_less_paths_and_hidden_uses(self):
        was = ['fn f(c: &a_store::m::Cat) {', '    c.go();', '}']
        now = ['# use a_top::x::CatExt;', 'fn f(c: &a_top::n::Cat) {', '    c.go();', '}']
        self.assertEqual(key(was), key(now))
        lines = ['/// It.', '/// ```compile_fail', '/// go();', '/// ```', '    //! ```text', '    //! no', '    //! ```', '/// ```', '/// ok();', '/// ```']
        self.assertEqual(examples(lines), [(1, 'compile_fail', ['go();']), (7, '', ['ok();'])])

    def test_the_codes_are_each_examples_own(self):
        text = ('---- crates/a/src/x.rs - m::f (line 3) stdout ----\nerror[E0061]: takes 2\nerror[E0061]: takes 2\n'
                '---- crates/a/src/x.rs - m::g (line 9) stdout ----\nerror: expected one\nfailures:\nerror[E0001]: none\'s\n')
        self.assertEqual(codes(text), {('crates/a/src/x.rs', 3): ['E0061'], ('crates/a/src/x.rs', 9): ['?']})

    def test_an_example_guarding_nothing_after_the_move_is_named(self):
        fail = lambda found, at: ('compile_fail', found, at)  # noqa: E731
        same = {'k': [fail(['E0061'], 'a.rs:1')], 'r': [('no_run', [], 'a.rs:9')]}
        self.assertEqual(judge(same, same), [])
        self.assertEqual(judge(same, {**same, 'k': [fail(['E0599'], 'b.rs:2')]}), ['b.rs:2: must not compile: E0061 before, E0599 after'])
        self.assertEqual(judge({'k': [fail([], 'a.rs:1')]}, {'k': [fail([], 'b.rs:2')]}), ['b.rs:2: must not compile: compiles before, compiles after'])
        self.assertEqual(judge(same, {'k': same['k']}), ['1 before, 0 after: a.rs:9'])
        self.assertEqual(judge(same, {**same, 'r': [('no_run', ['E0599'], 'b.rs:4')]}), ['b.rs:4: fails: passes before, E0599 after'])


if __name__ == '__main__':
    unittest.main()
