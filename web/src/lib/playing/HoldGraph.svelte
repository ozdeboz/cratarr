<script lang="ts">
  // A hold, drawn (Settings › Tape; the owner, 2026-10-27), as winding's graph is (lib/playing/WindGraph), both in the one
  // look of lib/playing/SpeedGraph: its speed over the first seconds held: spun up to where it starts, then ever faster,
  // doubling, until its top speed.
  import type { HoldWind } from './startStop';
  import SpeedGraph from './SpeedGraph.svelte';

  let { hold }: { hold: HoldWind } = $props();

  /** How long until it is at its top (ms): the spin-up, then the doublings. */
  const reach = $derived(hold.attackMs + hold.doublingS * 1000 * Math.max(0, Math.log2(hold.top / hold.speed)));
  /** The time drawn: past the top a little. */
  const span = $derived(Math.max(2000, reach * 1.25));
  const speedAt = (t: number) =>
    t < hold.attackMs ? (hold.speed * (1 - Math.cos((Math.PI * t) / hold.attackMs))) / 2 : Math.min(hold.top, hold.speed * 2 ** ((t - hold.attackMs) / (hold.doublingS * 1000)));
  const secs = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
</script>

<SpeedGraph
  label="Held: {hold.speed}× at once, {hold.top}× after {secs(reach)}"
  head={{ lead: `${hold.speed}× → `, strong: `${hold.top}×`, tail: ` in ${secs(reach)}` }}
  {span}
  level={(t) => speedAt(t) / hold.top}
  notes={[
    { at: Math.min(hold.attackMs, span / 2) / 2, text: 'spin-up', anchor: 'middle' },
    { at: span, text: 'held', anchor: 'end' },
  ]}
/>
