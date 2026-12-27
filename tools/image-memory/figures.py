"""A measured run's figures from its samples, its log and its asks: pure, no Docker and no clock (the memory step,
docs/versions/0.20.md)."""
import re
from typing import NamedTuple

# The peak that comes with the build's end is a burst of its own, far steadier than the whole run's most.
BURST = 2.0
COLOURS = re.compile(r'\x1b\[[0-9;]*m')
LINE = re.compile(r'^\S+Z\s+(?P<level>[A-Z]+)\s+(?:\w+\{[^}]*\}: )?(?P<target>[\w:]+): (?P<said>.*)$')
FIELD = re.compile(r'\s(\w+)=("[^"]*"|\S+)')
# The log's lines that say the server is at work on the library, as it writes them (scripts/gate/memory-step.test.mjs holds them
# to its source: a line reworded there is met here).
FACTS = 'crate facts built'
COMPARED = 'built by comparing every row'
BEGINS = 'the folder pass begins'
ENDS = 'the folder pass ends'
# A job held back for want of memory, let go as there is room again, or after its quarter of an hour (the server's rule:
# domain/src/pace.rs, `let_in`).
ROOM = 'waiting for room'
AGAIN = 'room again: the job goes'
GOES = 'room without the reserve'
# As a job ends, its waits: those too short for a line of their own are told here alone.
TOLD = 'waited for room'
WORK = (FACTS, COMPARED, BEGINS, ENDS, 'library built', 'memory jumped')
# Memory that moved by no more than so many MB stood still.
STILL = 12
# A song's path in a line's text, from the text's first colon (a name can hold colons too) to the one after it.
SONG = re.compile(r'(?<=: )[^"]*\.(?:flac|mp3|m4a|opus|ogg)(?=: |$)')
# The fields that make a kind of warning; a number, an address or a request's id does not.
KINDS = ('kind', 'reason', 'source')
# Seconds into a wait where a run told to ends: the load's peak and its asks are over by then (3 s after the wait began at the
# latest, nine runs of 2026-12-25).
WAITED = 65
# The most a job waits, which is no part of a run's ceiling.
MOST_WAIT = 900


class Ask(NamedTuple):
    """One request: its name, its status or why it had none, and when it was sent and answered."""
    name: str
    status: object
    sent: float
    answered: float


class Run(NamedTuple):
    """`samples` as (seconds, MB) in order; the load from `since` to `until`; `trigger` when what it waits for was seen, or None."""
    samples: list
    since: float
    until: float
    trigger: object
    rested: bool
    asks: list
    log: list


def at_rest(log, samples, now, seconds):
    """Whether for `seconds` until `now` no work was said and the memory stood still, and no folder pass is under way: the first
    one reads every file's tags at the server's own pace, minutes with nothing said. `log` and `samples` as (seconds, ...)."""
    since = now - seconds
    if not samples or samples[0][0] > since or samples[-1][0] < now - 1:
        return False
    if sum(BEGINS in line for _, line in log) > sum(ENDS in line for _, line in log):
        return False
    if any(at > since and any(text in line for text in WORK) for at, line in log):
        return False
    held = [mb for at, mb in samples[-round(seconds * 40):] if at > since]
    return max(held) - min(held) <= STILL


def waits_of(log):
    """Each wait of a job for memory: the job (None: a log up to 0.20.1 names none), the MB it needed, the MB then in use, and the
    seconds it waited (None: its end not seen). Then what the job told as it ended: how many `times` it waited, the longest."""
    found, waiting = [], {}
    for line in (COLOURS.sub('', raw) for raw in log):
        if not any(text in line for text in (ROOM, AGAIN, GOES, TOLD)):
            continue
        said = dict(FIELD.findall(line))
        job = said['job'].strip('"') if 'job' in said else None
        if TOLD in line:
            found.append({'job': job, 'need': int(said['need_mb']), 'used': int(said['mb']), 'seconds': int(said['longest_s']), 'times': int(said['times'])})
        elif ROOM in line:
            used = max(int(said['mb']), int(said['charged_mb']))
            waiting[job] = {'job': job, 'need': int(said['need_mb']), 'used': used, 'seconds': None}
            found.append(waiting[job])
        elif job in waiting:
            waiting.pop(job)['seconds'] = int(said['waited_s'])
    return found


def cut(log, now, since, ceiling, at_wait):
    """Why a run ends before it is at rest, or None. `log` as (seconds, line) from the load on; `since` its start; `ceiling` the
    seconds it may take, None for no end; `at_wait` whether a job's wait for memory ends it."""
    waits = [at for at, line in log if ROOM in line]
    if at_wait and waits and now >= waits[0] + WAITED:
        return 'at the wait'
    if ceiling is not None and now >= since + ceiling + (MOST_WAIT if waits else 0):
        return 'at the ceiling'
    return None


def longest_gap(samples, since, until):
    """The longest time without a sample from `since` to `until`, its ends counted."""
    times = [since, *(t for t, _ in samples if since < t < until), until]
    return round(max(b - a for a, b in zip(times, times[1:])), 2)


def warnings_and_errors(log):
    """How often each kind of warning came, and every error or panic once."""
    warned, errors = {}, []
    for line in (COLOURS.sub('', raw) for raw in log):
        if re.match(r"^thread '.*' panicked at ", line):
            errors.append(line)
            continue
        parts = LINE.match(line)
        if not parts or parts['level'] not in ('WARN', 'ERROR'):
            continue
        said = f"{parts['target']}: {FIELD.split(parts['said'], maxsplit=1)[0]}"
        said = SONG.sub('<file>', said)
        if parts['level'] == 'ERROR':
            errors.append(said)
            continue
        kind = ' '.join([said, *(f'{key}={value}' for key, value in FIELD.findall(parts['said']) if key in KINDS)])
        warned[kind] = warned.get(kind, 0) + 1
    return warned, list(dict.fromkeys(errors))


def of(run):
    """The record's figures: MB at `rest` before the load, the `most` in it, the `burst` after its trigger, the longest ask
    `took` in seconds, and what decides whether the run counts."""
    before = [mb for t, mb in run.samples if t < run.since]
    during = [(t, mb) for t, mb in run.samples if run.since <= t <= run.until]
    warned, errors = warnings_and_errors(run.log)
    refused = [f'{a.name} {a.status}' for a in run.asks if a.status != 200]
    found = {
        'rested': run.rested, 'triggered': run.trigger is not None, 'gap': longest_gap(run.samples, run.since, run.until),
        'asked': len(run.asks), 'refused': list(dict.fromkeys(refused)), 'warned': warned, 'errors': errors, 'waits': waits_of(run.log),
    }
    if before:
        found['rest'] = before[-1]
    if during:
        found['most'] = max(mb for _, mb in during)
    burst = [mb for t, mb in during if run.trigger is not None and run.trigger <= t <= run.trigger + BURST]
    if burst:
        found['burst'] = max(burst)
    answered = [a.answered - a.sent for a in run.asks if a.status == 200]
    if answered:
        found['took'] = round(max(answered), 1)
    return found
