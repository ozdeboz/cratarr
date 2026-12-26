"""The invented library's vectors: the same every time, whenever it is made. Run: python -I tools/image-memory/test_library.py"""
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import library  # noqa: E402

SMALL = {'music': 60, 'incoming': 30, 'own/bob': 20}
NOW = 1_800_000_000


class Library(unittest.TestCase):
    def setUp(self):
        self.at = tempfile.TemporaryDirectory()
        self.addCleanup(self.at.cleanup)

    def made(self, name, seed=7, now=NOW):
        root = Path(self.at.name) / name
        library.make(root, seed, now, SMALL)
        return root

    def test_the_same_seed_is_the_same_library_whenever_it_is_made(self):
        first = library.checksum(self.made('a'), NOW)
        self.assertEqual(len(first), 64)
        later = NOW + 200 * 86_400 + 17
        self.assertEqual(first, library.checksum(self.made('b', now=later), later))

    def test_another_seed_another_byte_another_age_are_other_libraries(self):
        root = self.made('a')
        first = library.checksum(root, NOW)
        self.assertNotEqual(first, library.checksum(self.made('b', seed=8), NOW))
        self.assertNotEqual(first, library.checksum(root, NOW + 1))
        song = next(root.rglob('*.flac'))
        was = song.stat().st_mtime
        song.write_bytes(song.read_bytes() + b'\0')
        os.utime(song, (was, was))
        self.assertNotEqual(first, library.checksum(root, NOW))

    def test_each_folder_has_the_songs_asked_for(self):
        root = self.made('a')
        for folder, want in SMALL.items():
            songs = len(list((root / folder).rglob('*.flac')))
            self.assertTrue(want <= songs < want + 24, f'{folder}: {songs}')

    def test_a_second_copy_is_the_same_record_in_another_folder(self):
        made = library.make(Path(self.at.name) / 'a', 7, NOW, {'music': 400, 'incoming': 400})
        self.assertGreater(made.copies, 0)
        self.assertLess(made.copies, made.albums / 4)

    def test_the_new_album_is_the_same_every_time_and_new_to_the_library(self):
        root = self.made('a')
        before = set((root / 'incoming').rglob('*'))
        added = library.new_album(root / 'incoming', NOW)
        self.assertEqual(len(list(added.glob('*.flac'))), 12)
        self.assertNotIn(added, before)
        again = library.new_album(self.made('b') / 'incoming', NOW)
        self.assertEqual(library.checksum(added, NOW), library.checksum(again, NOW))

    def test_a_song_is_a_flac_stream_with_its_tags_and_no_sound(self):
        song = min((self.made('a') / 'music').rglob('*.flac'))
        data = song.read_bytes()
        self.assertEqual(data[:4], b'fLaC')
        for tag in (b'TITLE=', b'ARTIST=', b'ALBUMARTIST=', b'TRACKNUMBER=', b'GENRE='):
            self.assertIn(tag, data)
        self.assertLess(len(data), 4096)


if __name__ == '__main__':
    unittest.main()
