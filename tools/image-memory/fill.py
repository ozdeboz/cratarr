"""What a server learns of its music over weeks, put into an invented data folder at once: loudness, waves, beats, sounds and the
words of the outside sources, each the size production's are. The server is stopped; every value is made up and every time is
counted back from `now`. It names each table and column it writes: a version that moved one stops the step here, loudly."""
import math
import random
import sqlite3
import struct
from contextlib import closing

DAY = 86_400
# Production's analysis_shape.blocks: 1,390 bytes a song, as pairs of a loudness step and how often it came.
PAIRS = 238
NOTES = [f'{key} {mode}' for key in 'C C# D D# E F F# G G# A A# B'.split() for mode in ('major', 'minor')]
SOUNDS = (
    'rock pop alternative indie electronic jazz soul folk ambient metal punk blues funk chillout dance guitar instrumental '
    'experimental acoustic 80s 90s oldies beautiful catchy sexy heard'
).split()
MOODS = ('danceable', 'aggressive', 'happy', 'party', 'relaxed', 'sad')
WORDS = [f'{a} {b}' for a in 'slow late dub deep post free nordic tape field modal cold warm'.split()
         for b in 'house punk jazz ambient folk soul wave drone step rock pop noise'.split()]
SOURCES = {'lastfm': (('tag',), 5), 'discogs': (('genre', 'style'), 5), 'musicbrainz': (('genre', 'tag'), 4)}


def opened(path):
    """A store written past its triggers, which keep a running server's own counts."""
    db = sqlite3.connect(path)
    db.setconfig(sqlite3.SQLITE_DBCONFIG_ENABLE_TRIGGER, False)
    return db


def put(db, table, **row):
    """One row, in place of the one of its key."""
    db.execute(f"INSERT OR REPLACE INTO {table} ({', '.join(row)}) VALUES ({', '.join('?' * len(row))})", tuple(row.values()))


def loudness(r, ms):
    """A song's mean loudness and the counts of its tenths of a second by loudness, as a bell."""
    count, mean, spread = ms / 100, r.gauss(-14, 3), r.uniform(0.7, 1.3) * PAIRS / 60
    pairs = b'\x01'
    for step in range(max(0, int((mean - 3 * spread + 70) * 10)), min(750, int((mean + 3 * spread + 70) * 10))):
        n = count * 0.1 / (spread * 2.5066) * math.exp(-(((step / 10 - 70) - mean) / spread) ** 2 / 2)
        if n > 0.35:
            pairs += struct.pack('<HI', step, max(1, round(n)))
    return mean, pairs


def every(ms, step):
    """A position each `step` ms, as the beats are kept."""
    return b''.join(struct.pack('<I', at) for at in range(0, ms, step))


def a_song(db, r, now, folder, rel, size, mtime, ms):
    mean, blocks = loudness(r, ms)
    at = {'folder': folder, 'rel': rel}
    put(db, 'analysis', **at, size=size, mtime=mtime, version=1, duration_secs=ms / 1000, loudness_lufs=mean, track_gain_db=-18 - mean,
        track_peak=r.uniform(0.7, 1.1), bpm=r.uniform(60, 180), bpm_confidence=r.uniform(0.5, 1), analysed_at=now - DAY, complete=1, four=r.random())
    put(db, 'analysis_shape', **at, waveform=r.randbytes(512), blocks=blocks)
    put(db, 'analysis_band_wave', **at, form=1, band_wave=b'\x01' + r.randbytes(1536))
    put(db, 'beat_this', **at, size=size, mtime=mtime, beats=every(ms, 500), downbeats=every(ms, 2000), at=now - DAY, meter=4, meter_sure=0.9)
    last = db.execute('SELECT max(n) FROM tags WHERE folder = ? AND rel = ?', (folder, rel)).fetchone()[0] or 0
    gain = {'REPLAYGAIN_TRACK_GAIN': f'{-18 - mean:.2f} dB', 'REPLAYGAIN_TRACK_PEAK': f'{r.uniform(0.7, 1):.6f}'}
    for n, (raw, value) in enumerate(gain.items(), last + 1):
        put(db, 'tags', **at, n=n, raw=raw, name=raw.lower(), value=value)


def songs(db, r, now):
    """Every file's analysis, and five songs in six what they sound like."""
    files = db.execute('SELECT folder, rel, size, mtime, duration_ms, track FROM files WHERE state = 1 ORDER BY folder, rel').fetchall()
    for folder, rel, size, mtime, ms, _ in files:
        a_song(db, r, now, folder, rel, size, mtime, ms or 200_000)
    for track in sorted({row[5] for row in files if row[5]}):
        if r.random() > 0.83:
            continue
        put(db, 'audiomuse', track=track, energy=r.random(), key=r.choice(NOTES),
            style=','.join(f'{s}:{r.uniform(0.02, 0.6):.3f}' for s in r.sample(SOUNDS, 5)),
            moods=','.join(f'{m}:{r.uniform(0.5, 0.65):.2f}' for m in MOODS), embedding=struct.pack('<200f', *(r.gauss(0, 1) for _ in range(200))))
    return len(files)


def words(db, r, now, records):
    """What three sources call each record."""
    for record in records:
        subject = f'album:al-{record}'
        for source, (kinds, most) in SOURCES.items():
            for word in r.sample(WORDS, r.randrange(1, most)):
                put(db, 'words', subject=subject, source=source, word=word, kind=r.choice(kinds), weight=r.uniform(0.1, 1), at=now - DAY)
            put(db, 'words_asked', subject=subject, source=source, at=now - DAY, ok=1)


def fill(data, now):
    """The data folder of a stopped server filled: how many songs."""
    r = random.Random(11)
    with closing(opened(data / 'catalogue.sqlite')) as catalogue, closing(opened(data / 'userdata.sqlite')) as userdata:
        count = songs(catalogue, r, now)
        catalogue.commit()
        records = [row[0] for row in catalogue.execute('SELECT DISTINCT record FROM tracks WHERE record IS NOT NULL ORDER BY record')]
        words(userdata, r, now, records)
        userdata.commit()
    return count
