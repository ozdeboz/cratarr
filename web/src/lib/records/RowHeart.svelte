<script lang="ts">
  // Finamp's heart on a list's row (decision 0023): filled for a favourite; a tap opens the track's playlists, a
  // long-press (right-click) opens the one track sheet at its Feel step (the owner, 2026-10-19; SCENARIOS-DC1b TK1, lib/records/TrackMenu):
  // Favourite, the Excludes that apply where the row is (`outs`: a crate's), and Exclude everywhere.
  import type { RowHeartProps } from '../ui/slots';
  import { isFavorite } from '../core/hearts.svelte';
  import { flipFavorite } from '../playing/hearts.svelte';
  import TrackMenu from './TrackMenu.svelte';
  import Icon from '../ui/Icon.svelte';
  import { longpress } from '../ui/longpress';
  import { BANDCAMP } from '../playing/bandcampPreview';

  let {
    source,
    id,
    name,
    artist = null,
    album = null,
    outs = [],
    onopen,
  }: RowHeartProps = $props();
  let sheet = $state(false);
</script>

<!-- A Bandcamp track has no heart here (the owner, 2026-10-26): crossed out, said so. -->
{#if source === BANDCAMP}
  <span class="rheart off" role="img" aria-label="On Bandcamp" title="On Bandcamp"><Icon name="heartOff" size={24} /></span>
{:else}
<button
  class="rheart"
  class:on={isFavorite(source, id)}
  aria-label={`Add ${name} to a playlist`}
  onclick={() => (navigator.vibrate?.(8), onopen())}
  use:longpress={() => (navigator.vibrate?.(8), (sheet = true))}><Icon name="heart" size={24} /></button
>
{/if}
{#if sheet}
  <TrackMenu start="feel" track={{ source, id, name, artist, album: null, album_id: album ?? null }} feelOuts={outs} onclose={() => (sheet = false)} />
{/if}

<style>
  .rheart {
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: var(--art-accent, var(--accent));
    cursor: pointer;
  }

  .rheart.on :global(svg) {
    fill: currentColor;
  }

  .rheart.off {
    color: var(--muted);
    cursor: default;
  }
</style>
