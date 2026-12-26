// What a hearts change while the page was away asks again (lib/core/hearts; decision 0087, lib/changes): the change log's
// favourites named, each kind's owner asked for those of its kind; the log saying all, every list known. Each owner says
// how its kind is asked (provideHeartAsks); here they only note what they are asked.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';

const { albumsSaid, keepArtistHeart, provideHeartAsks, setFavorite, setPlaylistHeart } = await import('../../src/lib/core/hearts.svelte.ts');
const { emit } = await import('../../src/lib/core/events.svelte.ts');

const asked: unknown[][] = [];
provideHeartAsks({
  tracks: (source, ids) => asked.push(['tracks', source, ids]),
  albums: (source) => asked.push(['albums', source]),
  artists: (source) => asked.push(['artists', source]),
  artistHearts: (named) => asked.push(['artistHearts', named]),
  playlists: () => asked.push(['playlists']),
});
/** The asks a hearts change brings, the log naming `ids` (none: all). */
function changed(ids?: string[] | null) {
  asked.length = 0;
  emit('changed', { area: 'favourites', ids });
  return [...asked];
}

// Hearts heard: two servers' tracks, one server's favourite albums (in the same map as the tracks'), an artist by id, a
// playlist.
setFavorite('cratarr', 'tr-1', true);
setFavorite('cratarr', 'tr-2', false);
setFavorite('jelly', 'tr-9', true);
albumsSaid('cratarr', ['al-1']);
keepArtistHeart('cratarr', 'ar-1', true);
setPlaylistHeart('Morning', true);

test("the log saying all: every track heard but the albums, by server; each server's albums; the artists both ways; the playlists", () => {
  assert.deepEqual(changed(null), [
    ['tracks', 'cratarr', ['tr-1', 'tr-2']],
    ['tracks', 'jelly', ['tr-9']],
    ['albums', 'cratarr'],
    ['artists', null],
    ['artistHearts', null],
    ['playlists'],
  ]);
  assert.deepEqual(changed(undefined), changed(null), 'no ids: all');
});

test('the log naming some: only their kinds asked, the tracks named by server, the artists by their id', () => {
  assert.deepEqual(changed(['track:cratarr/tr-5', 'track:jelly/tr-6', 'track:cratarr/tr-7']), [
    ['tracks', 'cratarr', ['tr-5', 'tr-7']],
    ['tracks', 'jelly', ['tr-6']],
  ]);
  assert.deepEqual(changed(['album:cratarr/al-2']), [['albums', 'cratarr']]);
  assert.deepEqual(changed(['artist:cratarr/ar-1', 'track:cratarr/tr-5']), [
    ['tracks', 'cratarr', ['tr-5']],
    ['artists', null],
    ['artistHearts', [{ what: 'artist', source: 'cratarr', id: 'ar-1' }]],
  ]);
  assert.deepEqual(changed(['playlist:Morning']), [['playlists']]);
  assert.deepEqual(changed(['nonsense', 'track:']), [], 'what the log names unreadably asks nothing');
});

test("another area's change asks no heart again", () => {
  asked.length = 0;
  emit('changed', { area: 'crates', ids: null });
  assert.deepEqual(asked, []);
});
