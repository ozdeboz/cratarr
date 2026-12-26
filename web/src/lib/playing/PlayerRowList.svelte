<script lang="ts">
  // The player's row (the owner, 2026-10-19): which facts show beside its info button, in the user's order
  // (lib/ui/OrderList). A fact a track has no value for is left out there.
  import { FACTS } from '../core/facts';
  import { playerPrefs } from './playerPrefs';
  import OrderList from '../ui/OrderList.svelte';
</script>

<OrderList items={FACTS} on={playerPrefs.playerFacts} label="Facts beside the info button" onchange={(v) => (playerPrefs.playerFacts = v)} />
