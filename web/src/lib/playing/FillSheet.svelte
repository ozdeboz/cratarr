<script lang="ts">
  // Whether the queue fills itself again once nothing is left to come (lib/playing/fillAsk, MORE-9): App's, one for every clear and
  // removal.
  import MenuEntry from '../ui/MenuEntry.svelte';
  import MenuSheet from '../ui/MenuSheet.svelte';
  import { fillAsk } from './fillAsk.svelte';
</script>

{#if fillAsk.value}
  {@const a = fillAsk.value}
  {@const icon = a.what === 'Repeat' ? 'repeat' : 'infinity'}
  <MenuSheet label="The queue goes on by itself" {icon} title="Stop after this track?" chips={[`${a.what} is on`]} onclose={a.closed}>
    <MenuEntry icon="pause" label="Stop after this track" onclick={() => a.choose(true)} />
    <MenuEntry {icon} label="Keep going" onclick={() => a.choose(false)} />
  </MenuSheet>
{/if}
