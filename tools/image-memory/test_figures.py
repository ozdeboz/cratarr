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


ROOM = '2026-12-25T15:20:21.817075Z  INFO memory: waiting for room job="crate:facts" mb=440 charged_mb=409 limit_mb=768 need_mb=134 waited_s=5'
JOBS = ('2026-12-25T15:20:21.106648Z  INFO memory: memory mb=441 charged_mb=410 limit_mb=768 threads=22 requests=0 oldest_s=0 waiting= '
        'jobs=artists 12s, crate:facts 5s kept=alike 15 MB')
AGAIN = ('2026-12-25T15:20:31.836012Z  INFO memory: room again: the job goes job="crate:facts" mb=380 charged_mb=349 limit_mb=768 need_mb=134 '
         'waited_s=15')
GOES = ('2026-12-25T15:35:17.036012Z  INFO memory: room without the reserve: the job goes job="crate:facts" mb=429 charged_mb=397 limit_mb=768 '
        'need_mb=134 waited_s=900')
TOLD = '2026-12-25T15:40:02.114903Z  INFO memory: waited for room job="analysis" times=7 waited_s=35 longest_s=5 need_mb=310 mb=455'


class Waits(unittest.TestCase):
    """A job held back for want of memory: the server's own rule, a quarter of an hour at most."""

    def test_a_wait_names_its_job_its_need_and_what_was_in_use(self):
        self.assertTrue(hasattr(figures, 'waits_of'), 'no wait for memory is on the record')
        self.assertEqual(figures.waits_of([BUILT, ROOM, JOBS, GOES]), [{'job': 'crate:facts', 'need': 134, 'used': 440, 'seconds': 900}])
        self.assertEqual(figures.waits_of([ROOM, JOBS, AGAIN]), [{'job': 'crate:facts', 'need': 134, 'used': 440, 'seconds': 15}])
        # A run ended meanwhile.
        self.assertEqual(figures.waits_of([ROOM, JOBS]), [{'job': 'crate:facts', 'need': 134, 'used': 440, 'seconds': None}])
        self.assertEqual(figures.waits_of([BUILT, JOBS]), [])

    def test_a_wait_whose_line_names_no_job_is_no_job_s(self):
        # Up to 0.20.1 the line said none, and the jobs of the minute's line are no word of who waited.
        unnamed = ROOM.replace('job="crate:facts" ', '')
        self.assertEqual(figures.waits_of([unnamed, JOBS]), [{'job': None, 'need': 134, 'used': 440, 'seconds': None}])

    def test_two_waits_are_each_told_how_long_by_their_job(self):
        other = ROOM.replace('crate:facts', 'analysis')
        self.assertEqual([(w['job'], w['seconds']) for w in figures.waits_of([ROOM, other, AGAIN])], [('crate:facts', 15), ('analysis', None)])
        self.assertEqual([w['seconds'] for w in figures.waits_of([ROOM, AGAIN, ROOM, GOES])], [15, 900])

    def test_the_waits_too_short_for_a_line_are_told_as_the_job_ends(self):
        told = {'job': 'analysis', 'need': 310, 'used': 455, 'seconds': 5, 'times': 7}
        self.assertEqual(figures.waits_of([BUILT, TOLD]), [told])
        self.assertEqual(figures.waits_of([ROOM, AGAIN, TOLD]), [{'job': 'crate:facts', 'need': 134, 'used': 440, 'seconds': 15}, told])

    def test_a_run_s_record_holds_its_waits(self):
        run = Run(samples((10, 250), (10, 300)), 110.0, 120.0, 112.0, True, [], [ROOM, GOES])
        self.assertEqual(len(figures.of(run).get('waits', [])), 1)

    def test_a_run_ends_a_minute_into_a_wait_where_told_to_and_at_its_ceiling(self):
        self.assertTrue(hasattr(figures, 'cut'), 'nothing ends a run that hangs')
        log = [(100.0, BUILT), (280.0, ROOM)]
        cut = lambda now, **over: figures.cut(**{'log': log, 'now': now, 'since': 0, 'ceiling': 700, 'at_wait': True, **over})  # noqa: E731
        self.assertIsNone(cut(344.0))
        self.assertEqual(cut(346.0), 'at the wait')
        # Told to run out: the wait's quarter of an hour is no part of the ceiling.
        self.assertIsNone(cut(1599.0, at_wait=False))
        self.assertEqual(cut(1661.0, at_wait=False), 'at the ceiling')
        self.assertIsNone(cut(699.0, log=log[:1]))
        self.assertEqual(cut(701.0, log=log[:1]), 'at the ceiling')
        self.assertIsNone(cut(9999.0, log=log[:1], ceiling=None))


if __name__ == '__main__':
    unittest.main()
