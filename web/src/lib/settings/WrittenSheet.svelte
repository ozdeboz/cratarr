<script lang="ts">
  // Written to files (decision 0097), a sheet in Catalogue: what of Cratarr's own is written into the files' tags, a switch each
  // (`WRITTEN`). Nothing is written without you: Health counts the records whose files differ, and its review writes them.
  // Types and years are one switch, which also writes Classical as a genre.
  import Asking from '../ui/Asking.svelte';
  import MenuSheet from '../ui/MenuSheet.svelte';
  import { kindOf, setWrite, words } from '../library/words.svelte';
  import { WRITTEN } from './written';
  import Group from '../ui/Group.svelte';
  import Item from '../ui/Item.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const MORE =
    "Cratarr's types and years written into its files' tags, in every library, so other apps read them as Cratarr does. Nothing is written without you: Health says how many records' files differ, and writes those you tick when you tap Write.";
</script>

<MenuSheet label="Written to files" title="Written to files" {onclose}>
  <div class="rows">
    <Group more={MORE}>
      {#each WRITTEN as r (r.kind)}
        {@const k = kindOf(r.kind)}
        {#if k}
          <Item name={r.name} line={r.field} toggle={{ checked: k.write, onchange: (on) => void setWrite(r.kind, on) }} />
        {/if}
      {/each}
    </Group>
    {#if words.error && !words.value}<Group><Item lead="bad" name={words.error} wrap /></Group>{:else if !words.value}<Asking />{/if}
  </div>
</MenuSheet>

<style>
  .rows {
    padding: 0 16px 16px;
  }
</style>
