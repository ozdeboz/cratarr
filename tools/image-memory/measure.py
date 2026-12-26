"""One image measured on the invented library (the memory step, docs/versions/0.20.md): the library read in once, by the first release
of the series; a copy of that opened once by each image; then one run at a time, each on a fresh copy of what its image opened.
The orders, the repeats and the verdict are the step's (scripts/gate/memory-step.mjs).

    python -I tools/image-memory/measure.py base <image> <new folder> <now, epoch seconds>
        the library, four accounts, every file read (a quarter of an hour, at the server's own pace) and what a server learns
        in weeks; prints the library's checksum
    python -I tools/image-memory/measure.py open <image> <base folder> <new folder>
        a copy of its data started by this image until it is at rest: what is new to it is worked out and written
    python -I tools/image-memory/measure.py run <image> <prepared folder> <load> <new folder for the run> [<ceiling> [cut]]
        a run of `quiet` or `busy`, its start measured too, or of `upgrade`: the image's first start on a folder another
        image prepared. Prints a line of JSON a load; the samples and the log stay in the run's folder, packed. After
        <ceiling> seconds it is ended as it stands, a job's wait for memory not counted; with `cut` also a minute into such a
        wait. Its record says so (`cut`)

The loads, as version LOADS; another list of them is another version, and its runs are never compared with these:
    start     the container's start on its own data, until it is at rest
    quiet     one new album, nobody there
    busy      the same, and once the build compares every row, four accounts' devices each ask for the whole library, the
              albums and what changed since they last asked, and thirty single albums' questions come beside them
    upgrade   the first start on data another version left
"""
import gzip
import json
import os
import random
import re
import secrets
import shutil
import signal
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import figures  # noqa: E402
import fill  # noqa: E402
import library  # noqa: E402
from figures import COMPARED, ENDS, FACTS  # noqa: E402
from server import Server, docker  # noqa: E402

LOADS = 1
LIMIT = 768
ADMIN = 'ann'
PEOPLE = (ADMIN, 'bob', 'cy', 'dee')
SINGLES = 30
# Seconds: how long a start may take, how long the first reading of every file, and how long nothing happens at rest.
START, READING, REST = 900, 2700, 25
# What is waited for beside a job that may wait a quarter of an hour for memory.
BUILD = START + figures.MOST_WAIT
# The first reading of 38,000 files is no load of the list: it has the room it asks for, in MB.
ROOM = 4096


def user():
    return f'{os.getuid()}:{os.getgid()}'


def signed_in(server, name, password):
    status, _, cookie = server.ask('POST', '/signin', {'username': name, 'password': password}, form=True)
    if status >= 400 or not cookie:
        raise RuntimeError(f'{name} is not signed in: {status}')
    return cookie


def must(answer):
    if answer[0] >= 300:
        raise RuntimeError(f'refused: {answer[0]} {answer[1][:200]}')
    return answer


def accounts(server):
    """Four accounts, the first the administrator, and the three folders as its libraries. Their passwords."""
    people = {name: secrets.token_urlsafe(18) for name in PEOPLE}
    must(server.ask('POST', '/api/users', {'name': ADMIN, 'admin': True, 'password': people[ADMIN]}))
    cookie = signed_in(server, ADMIN, people[ADMIN])
    for name in PEOPLE[1:]:
        must(server.ask('POST', '/api/users', {'name': name, 'admin': False, 'password': people[name]}, cookie))
    libraries = [{'id': '/music/music', 'kind': 'main'}, {'id': '/music/incoming', 'kind': 'incoming', 'fetcher': 'lidarr'}]
    source = {'id': 'cratarr', 'kind': 'cratarr', 'enabled': True, 'libraries': libraries,
              'values': {'folders': [one['id'] for one in libraries], 'own_music': '/music/own'}}
    for _ in range(20):
        answer = server.ask('PUT', '/api/settings', {'sources': [source]}, cookie)
        if answer[0] < 300:
            return people
        time.sleep(2)
    raise RuntimeError(f'the libraries were not taken: {answer[0]} {answer[1][:200]}')


def opened(image, data, music, times=1):
    """The data started by the image until it is at rest, and stopped, so many times."""
    for _ in range(times):
        with Server(image, data, music, ROOM, user()) as server:
            if server.seen(FACTS, 0, START) is None or not server.at_rest(REST, START):
                raise RuntimeError(f'{image} did not come to rest on its data')
            server.stop()


def base(image, folder, now):
    folder.mkdir(parents=True)
    data, music = folder / 'data', folder / 'music'
    data.mkdir()
    made = library.make(music, library.SEED, now)
    checksum = library.checksum(music, now)
    print(f'{made.songs} songs on {made.albums} albums', file=sys.stderr)
    with Server(image, data, music, ROOM, user()) as server:
        if server.healthy(START) is None:
            raise RuntimeError('the server did not answer')
        people = accounts(server)
        server.stop()
    # Started again it knows the accounts' own folders too: one pass reads them all.
    with Server(image, data, music, ROOM, user()) as server:
        if server.seen(ENDS, 0, READING) is None or not server.at_rest(REST, START):
            raise RuntimeError('the library was not read in')
        server.stop()
    filled = fill.fill(data, now)
    if filled != made.songs:
        raise RuntimeError(f'{filled} of {made.songs} songs were read in')
    opened(image, data, music, 2)
    (folder / 'people.json').write_text(json.dumps(people))
    (folder / 'people.json').chmod(0o600)
    return checksum


def opened_copy(image, source, folder):
    """The base's data as this image leaves it; its music is the base's own."""
    folder.mkdir(parents=True)
    shutil.copytree(source / 'data', folder / 'data')
    shutil.copy2(source / 'people.json', folder / 'people.json')
    (folder / 'music').symlink_to((source / 'music').resolve())
    opened(image, folder / 'data', (folder / 'music').resolve())


def stands_at(server, cookie):
    """Where a device of the account stands: a device from before all that is kept is told to start again, and from where."""
    status, body, _ = server.ask('GET', '/api/index/changes?since=0', cookie=cookie)
    return json.loads(body)['rev'] if status == 410 else 0


def questions(server, cookies):
    """The busy load's questions, each a name and how it is asked."""
    _, body, _ = must(server.ask('GET', '/api/albums', cookie=cookies[ADMIN]))
    text = gzip.decompress(body) if body[:2] == b'\x1f\x8b' else body
    albums = sorted({found.decode() for found in re.findall(rb'"(al-\d+)"', text)})
    found = []
    for name in PEOPLE:
        rev = stands_at(server, cookies[name])
        found += [('filter', 'POST', '/api/filter', {'list': {'kind': 'library'}}, cookies[name]),
                  ('albums', 'GET', '/api/albums', None, cookies[name]),
                  ('changes', 'GET', f'/api/index/changes?since={rev}', None, cookies[name])]
    r = random.Random(3)
    for n in range(SINGLES):
        kind = ('cover', 'similar', 'health')[n % 3]
        # An album's health is the administrator's alone.
        who = ADMIN if kind == 'health' else PEOPLE[n % len(PEOPLE)]
        found.append((kind, 'GET', f'/api/albums/cratarr/{r.choice(albums)}/{kind}', None, cookies[who]))
    return found


def asked(server, wanted):
    """All of them at once, and each answer; nothing changed for a device (204) is an answer as good as 200."""
    answers = []

    def one(name, method, path, body, cookie):
        sent = time.time()
        try:
            status = server.ask(method, path, body, cookie)[0]
        except (OSError, ValueError) as problem:
            status = type(problem).__name__
        answers.append(figures.Ask(name, 200 if status == 204 else status, sent, time.time()))

    threads = [threading.Thread(target=one, args=each) for each in wanted]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return answers


def start(server):
    """The start measured: its figures, the memory at rest after it."""
    healthy = server.healthy(START)
    built = server.seen(FACTS, 0, BUILD)
    calm = server.at_rest(REST, START)
    # From the first sample: before it Docker made the container, and nothing of the server ran.
    since = server.samples[0][0] if server.samples else server.started
    asks = [figures.Ask('health', 200, server.started, healthy)] if healthy else []
    said = figures.of(figures.Run(list(server.samples), since, time.time(), built, calm, asks, [line for _, line in server.lines]))
    # Nothing came before it to be at rest from, and the end of its build is no burst of a load's.
    said.pop('burst', None)
    if server.samples:
        said['rest'] = server.samples[-1][1]
    return said


def new_album(server, load, music, people):
    """The album put there and the server told: its figures from then until it is at rest again."""
    cookies = {name: signed_in(server, name, password) for name, password in people.items()}
    wanted = questions(server, cookies) if load == 'busy' else []
    calm = server.at_rest(REST, START)
    since, first = time.time(), len(server.lines)
    added = library.new_album(music / 'incoming', int(since))
    try:
        told = f"/rest/startScan?u={ADMIN}&p={people[ADMIN]}&v=1.16.1&c=memory&f=json"
        must(server.ask('GET', told))
        compared = server.seen(COMPARED, first, START)
        asks = asked(server, wanted) if compared else []
        built = server.seen(FACTS, first, BUILD)
        calm = server.at_rest(REST, START) and calm and built is not None
        until = time.time()
        return figures.of(figures.Run(list(server.samples), since, until, compared, calm, asks, [line for _, line in server.lines[first:]]))
    finally:
        shutil.rmtree(added)
        if not any(added.parent.iterdir()):
            added.parent.rmdir()


def run(image, prepared, load, out, ceiling=None, at_wait=False):
    """A run's records, one a load it measured, without what the step adds: whose image, where and when."""
    out.mkdir(parents=True)
    data, music = out / 'data', (prepared / 'music').resolve()
    shutil.copytree(prepared / 'data', data)
    people = json.loads((prepared / 'people.json').read_text())
    records = []
    try:
        with Server(image, data, music, LIMIT, user()) as server:
            if not server.alive() and not server.ended()['exit']:
                raise RuntimeError('not measured here: this machine does not show a container\'s memory in /proc')
            server.ceiling = ceiling
            records.append({'load': 'upgrade' if load == 'upgrade' else 'start', **start(server)})
            if load != 'upgrade' and server.alive() and not server.cut():
                server.wait_from = len(server.lines) if at_wait else None
                records.append({'load': load, **new_album(server, load, music, people)})
            # Whatever ended it did so in the last load begun.
            records[-1] |= {'ended': True, 'lasted': round(time.time() - server.started), **server.ended()}
            if not records[-1]['rested'] and server.cut():
                records[-1]['cut'] = server.cut()
            for earlier in records[:-1]:
                earlier |= {'ended': True, 'killed': False, 'restarts': 0, 'exit': 0}
            with gzip.open(out / 'samples.tsv.gz', 'wt') as packed:
                packed.writelines(f'{at:.3f}\t{mb}\n' for at, mb in server.samples)
            with gzip.open(out / 'server.log.gz', 'wt') as packed:
                packed.writelines(f'{line}\n' for _, line in server.lines)
    finally:
        shutil.rmtree(data, ignore_errors=True)
    return records


def main(args):
    # Ended from outside, its container goes with it.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit('ended from outside'))
    if len(args) == 4 and args[0] == 'base':
        print(base(args[1], Path(args[2]).resolve(), int(args[3])))
    elif len(args) == 4 and args[0] == 'open':
        opened_copy(args[1], Path(args[2]).resolve(), Path(args[3]).resolve())
    elif 5 <= len(args) <= 7 and args[0] == 'run' and args[3] in ('quiet', 'busy', 'upgrade') and args[6:] in ([], ['cut']):
        image = docker('inspect', '-f', '{{.Id}}', args[1])
        ceiling = int(args[5]) if len(args) > 5 else None
        for record in run(args[1], Path(args[2]).resolve(), args[3], Path(args[4]).resolve(), ceiling, len(args) > 6):
            print(json.dumps({'image': image, 'limit': LIMIT, 'loads': LOADS, **record}))
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main(sys.argv[1:])
