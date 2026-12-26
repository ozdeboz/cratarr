<script lang="ts">
  // A menu's Add to playlist steps (an album's, an artist's; lib/records/tracksToPlaylist, lib/playlists/addToPlaylist): the playlists as toggle cards, each
  // ticked when it holds them all, and when one holds some already the question: add them all again, or only the others.
  import MenuEntry from '../ui/MenuEntry.svelte';
  import { type PlaylistsStepProps, type ToPlaylistStep } from '../ui/slots';
  import PlaylistToggles from '../records/PlaylistToggles.svelte';
  import { addAgain, addOthers, addTo } from './addToPlaylist';

  let { to, step = $bindable(), onclose }: PlaylistsStepProps = $props();

  $effect(() => {
    if (step === 'lists') to.ask(to.ids());
  });
  const go = (s: ToPlaylistStep) => (step = s);
</script>

{#if step === 'again' && to.again}
  {@const g = to.again}
  <div class="heading">{g.already === g.of ? `${g.p.name} holds ${to.whole}` : `${g.already} of these ${g.of} tracks are in ${g.p.name}`}</div>
  <div role="group" aria-label="Add again">
    <MenuEntry icon="listAdd" label="Add again" busy={to.adding === g.p.id} disabled={to.adding !== null} onclick={() => addAgain(to, g.p, onclose)} />
    {#if g.already < g.of}
      <MenuEntry icon="check" label="Add only the others" disabled={to.adding !== null} onclick={() => addOthers(to, g.p, go)} />
    {/if}
  </div>
{:else}
  <PlaylistToggles title="Add to playlist" playlists={to.playlists} ticked={to.holds}>
    {#snippet entry(p)}
      <MenuEntry label={p.name} checked={to.holds(p)} busy={to.adding === p.id} disabled={to.adding !== null && to.adding !== p.id} onclick={() => addTo(to, p, go)} />
    {/snippet}
  </PlaylistToggles>
{/if}

<style>
  .heading {
    padding: 0 16px 12px;
    font-size: 18px;
    text-align: center;
  }
</style>
