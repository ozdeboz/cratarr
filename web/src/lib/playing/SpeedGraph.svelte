<script lang="ts">
  // A speed over its time, drawn (Settings › Tape; the owner, 2026-10-27: a sleek way of showing it): the one look of a
  // hold's graph (lib/playing/HoldGraph) and winding's (lib/playing/WindGraph). Its frame, the floor and the speed limit
  // dashed, the speed's line with the area under it; the header and the notes each graph says, and the ticks of a wind cut
  // in pieces.
  /** A note under the graph, or (`top`) at the header's end: at a time drawn (ms), anchored there. */
  type Note = { at: number; text: string; anchor: 'middle' | 'end'; top?: boolean };

  let {
    label,
    head,
    span,
    level,
    notes,
    ticks = [],
  }: {
    /** What it says, read out in one line. */
    label: string;
    /** The header: its words, the strong part, and what follows it. */
    head: { lead: string; strong: string; tail?: string };
    /** The time drawn (ms). */
    span: number;
    /** The speed at a time (ms) as a part of the limit: 0 stopped, 1 at the limit. */
    level: (t: number) => number;
    notes: Note[];
    /** Times (ms) a tick marks on the floor. */
    ticks?: number[];
  } = $props();

  const W = 320, H = 96, L = 10, R = 10, T = 20, B = 22;
  const xs = (t: number) => L + (t / span) * (W - L - R);
  const ys = (h: number) => T + (1 - h) * (H - T - B);
  const curve = $derived.by(() => {
    let d = '';
    for (let i = 0; i <= 120; i++) {
      const t = (span * i) / 120;
      d += `${i ? 'L' : 'M'}${xs(t).toFixed(1)} ${ys(level(t)).toFixed(1)}`;
    }
    return d;
  });
</script>

<svg class="graph" viewBox="0 0 {W} {H}" role="img" aria-label={label}>
  <text class="head" x={L} y="12">{head.lead}<tspan class="strong">{head.strong}</tspan>{head.tail ?? ''}</text>
  {#each notes.filter((n) => n.top) as n, i (i)}<text class="note" x={xs(n.at)} y="12" text-anchor={n.anchor}>{n.text}</text>{/each}
  <line class="base" x1={L} y1={ys(0)} x2={W - R} y2={ys(0)} />
  <line class="limit" x1={L} y1={ys(1)} x2={W - R} y2={ys(1)} />
  <path class="area" d="{curve}L{xs(span)} {ys(0)}L{xs(0)} {ys(0)}Z" />
  <path class="line" d={curve} />
  {#each ticks as t, i (i)}<line class="tick" x1={xs(t)} y1={ys(0) - 5} x2={xs(t)} y2={ys(0) + 1} />{/each}
  {#each notes.filter((n) => !n.top) as n, i (i)}<text class="note" x={xs(n.at)} y={H - 6} text-anchor={n.anchor}>{n.text}</text>{/each}
</svg>

<style>
  .graph {
    display: block;
    width: 100%;
    height: auto;
    margin: 4px 0 8px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }

  .head {
    fill: var(--text);
    font-size: 11px;
  }

  .strong {
    font-weight: 600;
  }

  .note {
    fill: var(--muted);
    font-size: 9.5px;
  }

  .base {
    stroke: var(--border);
  }

  .limit {
    stroke: var(--muted);
    stroke-dasharray: 2 3;
    opacity: 0.6;
  }

  .area {
    fill: var(--accent);
    fill-opacity: 0.18;
  }

  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  .tick {
    stroke: var(--muted);
  }
</style>
