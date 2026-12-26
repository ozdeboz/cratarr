"""An invented music library of production's size, the same every time: FLAC files that hold a stream header, tags and a little
padding, no sound. The memory step (docs/versions/0.20.md) measures every image on it.

Every name, id and length comes from the seed; every file's time is counted back from `now`, so the library is as old whenever it
is made and nothing the server clears by age is another load next year. `checksum` is of the names, the bytes and the ages: with
another one a new series starts.

    python -I tools/image-memory/library.py make <new folder> <now, epoch seconds>    prints the checksum
    python -I tools/image-memory/library.py album <folder> <now>                      one more album; prints its folder
"""
import hashlib
import os
import random
import struct
import sys
from pathlib import Path
from typing import NamedTuple

SEED = 7
ALBUM_SEED = 4242
# Songs a folder, as production's libraries: the owner's music, what is incoming, a second account's own.
WANTED = {'music': 27_769, 'incoming': 6_136, 'own/bob': 4_083}
DAY = 86_400
# The first album is this old, each next one five hours younger.
OLDEST = 900 * DAY
STEP = 18_000

SYLLABLES = (
    'ka ro mi vel dor sha lin tor ne bra sol qui ma len fa gru hel ix jo ku pla re sto tha um yo zen ae ber cor dra el fri gal '
    'har in jan'
).split()
GENRES = (
    'Rock Jazz Electronic Folk Soul Classical Ambient Techno House Dub Reggae Metal Blues Pop Funk Hip-Hop Latin Country Punk Disco'
).split()
STYLES = (
    'Dub Techno,Post-Punk,Deep House,Modern Jazz,Chamber Folk,Art Rock,Drone,Krautrock,Trip Hop,Bossa Nova,Shoegaze,Free Jazz,'
    'Minimal,Synth-pop,Afrobeat,Slowcore'
).split(',')
VARIOUS = ('Various Artists', '89ad4ac3-39f7-470e-963a-56509c546377')
VENDOR = b'reference libFLAC 1.4.3 20230623'
# The smallest whole JPEG: one grey pixel.
JPEG = bytes.fromhex(
    'ffd8ffe000104a46494600010100000100010000ffdb004300080606070605080707070909080a0c140d0c0b0b0c1912130f141d1a1f1e1d1a1c1c'
    '20242e2720222c231c1c2837292c30313434341f27393d38323c2e333432ffc0000b080001000101011100ffc4001f000001050101010101010000'
    '0000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d010203000411051221314106135161072271143281'
    '91a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a63646566676869'
    '6a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7'
    'd8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffda0008010100003f00fbd3ffd9'
)


class Made(NamedTuple):
    albums: int
    copies: int
    songs: int


def uuid(r):
    h = '%032x' % r.getrandbits(128)
    return f'{h[:8]}-{h[8:12]}-4{h[13:16]}-a{h[17:20]}-{h[20:]}'


def word(r):
    return ''.join(r.choice(SYLLABLES) for _ in range(2 + r.randrange(3)))


def name(r, words):
    return ' '.join(word(r).capitalize() for _ in range(words))


def artists_of(r, count):
    return [(name(r, 1 + r.randrange(2)), uuid(r)) for _ in range(count)]


def write_song(path, r, song, tags, at):
    """A FLAC stream of `song`'s length: its header, its tags, and a frame's first bytes."""
    rate, bits = 44_100, 16
    samples = song['ms'] * rate // 1000
    header = struct.pack('>HH', 4096, 4096) + b'\0' * 6
    header += struct.pack('>Q', (rate << 44) | (1 << 41) | ((bits - 1) << 36) | samples) + r.getrandbits(128).to_bytes(16, 'big')
    lines = [f'{key}={value}'.encode() for key, value in tags]
    comments = struct.pack('<I', len(VENDOR)) + VENDOR + struct.pack('<I', len(lines))
    comments += b''.join(struct.pack('<I', len(line)) + line for line in lines)
    blocks = b'\0' + len(header).to_bytes(3, 'big') + header + b'\x84' + len(comments).to_bytes(3, 'big') + comments
    path.write_bytes(b'fLaC' + blocks + b'\xff\xf8' + b'\0' * 126)
    os.utime(path, (at, at))


def invented_album(r, artists, labels, tracks):
    """An album's facts. One in forty a compilation, two in three with MusicBrainz's ids, a guest on one song in ten."""
    compilation = r.randrange(40) == 0
    # The lower of two: a few artists have many albums, most have few.
    lead = artists[min(r.randrange(len(artists)), r.randrange(len(artists)))]
    album = {
        'by': VARIOUS if compilation else lead,
        'title': name(r, 1 + r.randrange(4)),
        'year': 1950 + r.randrange(76),
        'release': uuid(r),
        'group': uuid(r),
        'label': r.choice(labels),
        'number': f'{word(r)[:3].upper()} {r.randrange(9999):04d}',
        'genres': r.sample(GENRES, 1 + r.randrange(2)) + r.sample(STYLES, r.randrange(2)),
        'ids': r.random() < 0.68,
        'songs': [],
    }
    for n in range(1, tracks + 1):
        album['songs'].append({
            'n': n,
            'title': name(r, 1 + r.randrange(4)),
            'by': r.choice(artists) if compilation or r.randrange(12) == 0 else lead,
            'guest': r.choice(artists) if r.randrange(10) == 0 else None,
            'recording': uuid(r),
            'track': uuid(r),
            'ms': r.randrange(120_000, 480_000),
        })
    return album


def tags_of(album, song):
    n = song['n']
    guest = f" feat. {song['guest'][0]}" if song['guest'] else ''
    tags = [
        ('TITLE', song['title']), ('ARTIST', song['by'][0] + guest), ('ALBUMARTIST', album['by'][0]), ('ALBUM', album['title']),
        ('TRACKNUMBER', n), ('TOTALTRACKS', len(album['songs'])), ('DISCNUMBER', 1),
        ('DATE', f"{album['year']}-0{1 + n % 9}-1{n % 9}"), ('ORIGINALDATE', album['year']),
        *(('GENRE', genre) for genre in album['genres']),
        ('LABEL', album['label']), ('CATALOGNUMBER', album['number']), ('MEDIA', 'CD'),
    ]
    if album['ids']:
        tags += [
            ('MUSICBRAINZ_TRACKID', song['recording']), ('MUSICBRAINZ_RELEASETRACKID', song['track']),
            ('MUSICBRAINZ_ALBUMID', album['release']), ('MUSICBRAINZ_ARTISTID', song['by'][1]),
            ('MUSICBRAINZ_ALBUMARTISTID', album['by'][1]), ('MUSICBRAINZ_RELEASEGROUPID', album['group']),
        ]
    return tags


def write_album(root, r, album, at):
    """The album's folder, its songs a second apart from `at` on; None where the library has one of that name."""
    folder = root / album['by'][0] / f"{album['title']} ({album['year']})"
    if folder.exists():
        return None
    folder.mkdir(parents=True)
    for song in album['songs']:
        write_song(folder / f"{song['n']:02d} {song['title']}.flac", r, song, tags_of(album, song), at + song['n'])
    cover = folder / 'cover.jpg'
    cover.write_bytes(JPEG)
    os.utime(cover, (at, at))
    return folder


def make(root, seed, now, wanted=WANTED):
    """The library's folders under `root`, each with at least the songs `wanted` of it, and what was made. Every eighth album
    outside the first folder is a second copy of one of the first's."""
    r = random.Random(seed)
    artists, labels = artists_of(r, 4200), [name(r, 1 + r.randrange(2)) for _ in range(1000)]
    first, *_ = wanted
    albums = copies = total = 0
    held = []
    for folder, want in wanted.items():
        (root / folder).mkdir(parents=True, exist_ok=True)
        songs = 0
        while songs < want:
            copy = folder != first and r.randrange(8) == 0
            album = r.choice(held) if copy else invented_album(r, artists, labels, max(2, min(24, int(r.gauss(11, 4)))))
            if write_album(root / folder, r, album, now - OLDEST + albums * STEP) is None:
                continue
            if folder == first:
                held.append(album)
            albums, copies, songs = albums + 1, copies + copy, songs + len(album['songs'])
        total += songs
    return Made(albums, copies, total)


def new_album(folder, now):
    """One more album of twelve songs by artists the library has not, an hour and a half old: its folder."""
    r = random.Random(ALBUM_SEED)
    album = invented_album(r, artists_of(r, 6), [name(r, 1)], 12)
    return write_album(folder, r, album, now - 5400)


def checksum(root, now):
    """Of every file under `root`: its path there, its age at `now` in seconds, its bytes."""
    whole = hashlib.sha256()
    for path in sorted(p for p in root.rglob('*') if p.is_file()):
        whole.update(f'{path.relative_to(root).as_posix()}\n{now - int(path.stat().st_mtime)}\n'.encode())
        whole.update(hashlib.sha256(path.read_bytes()).digest())
    return whole.hexdigest()


def main(args):
    if len(args) != 3 or args[0] not in ('make', 'album'):
        sys.exit('usage: library.py make <new folder> <now> | album <folder> <now>')
    what, root, now = args[0], Path(args[1]), int(args[2])
    if what == 'album':
        print(new_album(root, now))
        return
    if root.exists():
        sys.exit(f'{root} is there already')
    made = make(root, SEED, now)
    print(f'{made.songs} songs on {made.albums} albums, {made.copies} of them second copies', file=sys.stderr)
    print(checksum(root, now))


if __name__ == '__main__':
    main(sys.argv[1:])
