"""The figures' vectors: a run's record from its samples, its log and its asks. Run: python -I tools/image-memory/test_figures.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import figures  # noqa: E402
from figures import Ask, Run  # noqa: E402

BUILT = '2026-12-25T00:46:40.006441Z  INFO library: crate facts built files=36720 ms=3465 why="first"'
CUT = '2026-12-25T00:46:41Z  WARN server: job ended in error job=17 kind="matching" by="Cratarr" reason="MusicBrainz asked to wait"'
SLOW = ('2026-12-25T00:46:42Z  WARN request{request=5fbdd5}: server: slow response client="192.0.2.4" path="POST /api/filter" '
        'status=200 ms=1893')


def samples(*parts):
    """Every 50 ms from 100 s on: (seconds, MB) parts one after another."""
    found, at = [], 100.0
    for seconds, mb in parts:
        for _ in range(round(seconds / 0.05)):
            found.append((round(at, 2), mb))
            at += 0.05
    return found


class Figures(unittest.TestCase):
    def run_of(self, **over):
        # Ten seconds at rest, then from 110 on: 300, its trigger at 112, 440 for a second, 550 later, and down again.
        whole = {'samples': samples((10, 250), (2, 300), (1, 440), (3, 350), (1, 550), (5, 260)), 'since': 110.0, 'until': 122.0,
                 'trigger': 112.0, 'rested': True, 'asks': [], 'log': [BUILT]}
        return Run(**{**whole, **over})

    def test_the_most_the_burst_and_the_rest(self):
        said = figures.of(self.run_of())
        self.assertEqual((said['rest'], said['most'], said['burst']), (250, 550, 440))
        self.assertEqual((said['rested'], said['triggered'], said['gap']), (True, True, 0.05))

    def test_a_trigger_not_seen_has_no_burst(self):
        said = figures.of(self.run_of(trigger=None))
        self.assertFalse(said['triggered'])
        self.assertNotIn('burst', said)

    def test_a_gap_in_the_samples_is_said_also_at_the_window_s_ends(self):
        whole = self.run_of().samples
        self.assertEqual(figures.of(self.run_of(samples=[s for s in whole if not 113 < s[0] < 114.5]))['gap'], 1.5)
        self.assertEqual(figures.of(self.run_of(samples=[s for s in whole if s[0] < 119]))['gap'], 3.05)
        self.assertEqual(figures.of(self.run_of(samples=[]))['gap'], 12.0)

    def test_the_asks_their_time_and_what_was_refused(self):
        asks = [Ask('filter', 200, 112.0, 115.5), Ask('albums', 200, 112.0, 118.0), Ask('changes', 410, 112.0, 112.1),
                Ask('changes', 410, 112.0, 112.1), Ask('health', 'timed out', 112.0, 172.0)]
        said = figures.of(self.run_of(asks=asks))
        self.assertEqual(said['asked'], 5)
        self.assertEqual(said['refused'], ['changes 410', 'health timed out'])
        # The longest that was answered.
        self.assertEqual(said['took'], 6.0)
        self.assertNotIn('took', figures.of(self.run_of()))

    def test_warnings_by_kind_without_what_changes(self):
        other = CUT.replace('job=17', 'job=18')
        said = figures.of(self.run_of(log=[BUILT, CUT, other, SLOW, SLOW.replace('5fbdd5', 'c0ffee')]))
        self.assertEqual(said['warned'], {
            'server: job ended in error kind="matching" reason="MusicBrainz asked to wait"': 2, 'server: slow response': 2})
        self.assertEqual(said['errors'], [])

    def test_a_warning_that_names_a_file_is_one_kind(self):
        log = [f'2026-12-25T00:46:42Z  WARN app::analysis_pass: analysis: An Artist/An Album: Two (1953)/{n}.flac: unexpected end of file'
               for n in ('12 One', '11 Two: again')]
        self.assertEqual(figures.of(self.run_of(log=log))['warned'], {'app::analysis_pass: <file>: unexpected end of file': 2})

    def test_an_error_and_a_panic_are_errors(self):
        log = ['2026-12-25T00:46:42Z ERROR store: the catalogue is broken file="catalogue.sqlite"',
               "thread 'tokio-runtime-worker' panicked at crates/served/src/a.rs:12:5:",
               'called `Option::unwrap()` on a `None` value']
        self.assertEqual(figures.of(self.run_of(log=log))['errors'], [
            'store: the catalogue is broken', "thread 'tokio-runtime-worker' panicked at crates/served/src/a.rs:12:5:"])

    def test_a_log_s_colours_are_no_part_of_it(self):
        coloured = '\x1b[2m2026-12-25T00:46:42Z\x1b[0m \x1b[33m WARN\x1b[0m \x1b[2mserver\x1b[0m\x1b[2m:\x1b[0m slow response'
        self.assertEqual(figures.of(self.run_of(log=[coloured]))['warned'], {'server: slow response': 1})

    def test_at_rest_when_nothing_was_said_or_moved_for_so_long(self):
        flat = [(100 + n / 20, 250 + n % 3) for n in range(1200)]
        built = [(110.0, 'crate facts built'), (112.0, 'memory mb=250')]
        self.assertFalse(figures.at_rest(built, flat, 134.0, 25))
        self.assertTrue(figures.at_rest(built, flat, 135.5, 25))
        # A line of another kind is no work; memory that moves is.
        self.assertFalse(figures.at_rest(built, [(t, mb + (40 if t > 130 else 0)) for t, mb in flat], 140.0, 25))
        # Too few samples to know it by.
        self.assertFalse(figures.at_rest(built, flat[:300], 140.0, 25))
        self.assertFalse(figures.at_rest([], [], 140.0, 25))

    def test_never_at_rest_while_a_folder_pass_is_under_way(self):
        # The first pass reads every file's tags at the server's own pace: minutes with nothing said and the memory level.
        flat = [(100 + n / 20, 250) for n in range(12000)]
        log = [(101.0, 'the folder pass begins why="start"'), (102.0, 'crate facts built'), (650.0, 'the folder pass ends')]
        self.assertFalse(figures.at_rest(log[:2], flat, 600.0, 25))
        self.assertFalse(figures.at_rest(log, flat, 660.0, 25))
        self.assertTrue(figures.at_rest(log, flat, 676.0, 25))
        self.assertFalse(figures.at_rest([*log, (677.0, 'the folder pass begins why="timer"')], flat, 699.0, 25))


if __name__ == '__main__':
    unittest.main()
