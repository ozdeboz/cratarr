<script lang="ts">
  // Winding's envelope, drawn (the owner, 2026-10-27: a sleek way of showing it), above its sliders, in the one look of
  // lib/playing/SpeedGraph: a tap rewind of the track playing now (else from 3:20) at the settings as they are, its speed over
  // its time: the spin-up, the speed limit held, the brake; where it is cut, a tick for each piece; a short one peaking below
  // the limit.
  import { duration, playing, position } from './remote.svelte';
  import type { Wind } from './startStop';
  import { clockText } from './remote.svelte';
  import SpeedGraph from './SpeedGraph.svelte';
  import { rate, tapPlan } from './windShape';

  /** `dir`: rewind's (from where it plays back to the start) or fast-forward's (on to the end). */
  let { wind, dir = 'back' }: { wind: Wind; dir?: 'back' | 'fwd' } = $props();

  const at = $derived(playing() && duration() ? Math.max(1, position()) : 200);
  /** How far a tap winds: back to the start, or on to the end. */
  const from = $derived(dir === 'back' ? at : Math.max(1, (playing() && duration() ? (duration() ?? 0) : 320) - at));
  const plan = $derived(tapPlan(wind, from));
  /** Where a cut one's pieces meet, between spin-up and brake. */
  const ticks = $derived(
    plan.cut && plan.pieces > 1 ? Array.from({ length: plan.pieces - 1 }, (_, i) => wind.attackMs + ((plan.D - wind.attackMs - wind.releaseMs) * (i + 1)) / plan.pieces) : [],
  );
  const secs = (ms: number) => `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)} s`;
</script>

<!-- Its top speed at the header's end, the dashed line under it; whether it skips (a cut one: heard in short pieces, the rest
     jumped over) between spin-up and brake: a count of pieces said nothing to a listener (2026-10-28). -->
<SpeedGraph
  label="{dir === 'back' ? 'A rewind' : 'A fast-forward'} from {clockText(at)} takes {secs(plan.D)}"
  head={{ lead: `${dir === 'back' ? `From ${clockText(at)} to the start` : `From ${clockText(at)} to the end`}: `, strong: secs(plan.D) }}
  span={plan.D}
  level={(t) => rate(wind, plan.D, t)}
  notes={[
    { at: plan.D, text: `top ${wind.speed}×`, anchor: 'end', top: true },
    { at: plan.D / 2, text: plan.cut && plan.pieces > 1 ? 'skips through' : 'plays through', anchor: 'middle' },
    { at: Math.min(wind.attackMs, plan.D / 2) / 2, text: 'spin-up', anchor: 'middle' },
    { at: plan.D - Math.min(wind.releaseMs, plan.D / 2) / 2, text: 'brake', anchor: 'middle' },
  ]}
  {ticks}
/>
