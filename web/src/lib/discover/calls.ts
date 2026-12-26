import { route } from '../core/route';
import { request, type SpotifyTrack, type SpotifyPlaylist } from '../core/api';
import type { SpotifyAlbumsAnswer } from '../generated/SpotifyAlbumsAnswer';
import type { SpotifyArtistsAnswer } from '../generated/SpotifyArtistsAnswer';
import type { SpotifyPlaylistsAnswer } from '../generated/SpotifyPlaylistsAnswer';
import type { SpotifyState } from '../generated/SpotifyState';
import type { SpotifyTracksAnswer } from '../generated/SpotifyTracksAnswer';


export const getSpotify = () => request<SpotifyState>(route('/api/spotify'));
export const getSpotifyAlbums = () => request<SpotifyAlbumsAnswer>(route('/api/spotify/albums'));
export const getSpotifyTracks = () => request<SpotifyTracksAnswer>(route('/api/spotify/tracks'));
export const getSpotifyPlaylists = () => request<SpotifyPlaylistsAnswer>(route('/api/spotify/playlists'));
export const getSpotifyPlaylist = (id: string) => request<SpotifyPlaylist & { tracks: SpotifyTrack[] }>(route('/api/spotify/playlists/{id}', id));
export const getSpotifyArtists = () => request<SpotifyArtistsAnswer>(route('/api/spotify/artists'));
