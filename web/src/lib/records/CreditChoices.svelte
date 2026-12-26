<script lang="ts">
  // A Bandcamp credit's name shared on MusicBrainz (BCA.5, BCA.8): its artists, a menu's entries; the one tapped kept for every
  // account (`page`: the album's Bandcamp page) and opened by its id. `chosen`: the one kept now, checked (null: none kept yet; left out: not a choice).
  import MenuEntry from '../ui/MenuEntry.svelte';
  import { toast } from '../core/toast.svelte';
  import { openArtistPage } from '../library/albums.svelte';
  import type { BandcampCandidate } from '../generated/BandcampCandidate';
  import { candidateLine } from './artistIds';
  import { pickCredit } from './calls';

  let { candidates, page, chosen, onpicked }: { candidates: readonly BandcampCandidate[]; page: string; chosen?: string | null; onpicked: () => void } = $props();
</script>

{#each candidates as c (c.mbid)}
  <MenuEntry
    icon="user"
    label={candidateLine(c)}
    checked={chosen === undefined ? null : c.mbid === chosen}
    onclick={() => {
      onpicked();
      pickCredit(page, c.mbid)
        .then(() => openArtistPage({ mbid: c.mbid, name: c.name }))
        .catch((e) => toast.fail(e, "It couldn't be chosen"));
    }}
  />
{/each}
