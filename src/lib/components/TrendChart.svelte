<!--
  A small line chart drawn as SVG: no chart library, nothing to load, and the
  same picture on screen, in print and in the PDF. Lines differ by dash as
  well as shade, so they read in grayscale and high contrast. The figures are
  also given as a table for screen readers (and anyone who prefers numbers).
-->
<script lang="ts">
  import type { Trend } from '../api';

  let { trend, id }: { trend: Trend; id: string } = $props();

  const W = 560;
  const H = 150;
  const L = 40;
  const B = 22;
  const dates = $derived([...new Set(trend.series.flatMap((s) => s.points.map((p) => p[0])))].sort());
  const max = $derived(Math.max(1, ...trend.series.flatMap((s) => s.points.map((p) => p[1]))));
  const x = (d: string) => L + (dates.length > 1 ? (dates.indexOf(d) / (dates.length - 1)) * (W - L - 10) : (W - L) / 2);
  const y = (v: number) => H - B - (v / max) * (H - B - 10);
  const DASH = ['', '6 3', '2 3', '8 3 2 3'];
  const path = (pts: [string, number][]) => pts.map((p, i) => `${i ? 'L' : 'M'}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join(' ');
  const fmt = (n: number) => (Math.round(n * 10) / 10).toString();
</script>

<figure class="trend" aria-labelledby={`${id}-cap`}>
  <figcaption id={`${id}-cap`}>{trend.title}</figcaption>
  <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${trend.title}: line chart. The figures are in the table that follows.`}>
    <line x1={L} y1={H - B} x2={W - 6} y2={H - B} class="axis" />
    <line x1={L} y1={8} x2={L} y2={H - B} class="axis" />
    <text x={L - 6} y={14} text-anchor="end" class="tick">{fmt(max)}</text>
    <text x={L - 6} y={H - B} text-anchor="end" class="tick">0</text>
    {#if dates.length}
      <text x={L} y={H - 6} class="tick">{dates[0]}</text>
      {#if dates.length > 1}<text x={W - 6} y={H - 6} text-anchor="end" class="tick">{dates[dates.length - 1]}</text>{/if}
    {/if}
    {#each trend.series as s, k (s.label)}
      {#if s.points.length === 1}
        <circle cx={x(s.points[0][0])} cy={y(s.points[0][1])} r="3" class={`s${k % 4}`} />
      {:else}
        <path d={path(s.points)} class={`line s${k % 4}`} stroke-dasharray={DASH[k % 4]} />
      {/if}
    {/each}
  </svg>
  <ul class="legend" aria-hidden="true">
    {#each trend.series as s, k (s.label)}
      <li><svg width="26" height="8"><line x1="0" y1="4" x2="26" y2="4" class={`line s${k % 4}`} stroke-dasharray={DASH[k % 4]} /></svg>{s.label}</li>
    {/each}
  </ul>
  {#if trend.sinceLast.length}
    <p class="since">{#each trend.sinceLast as [label, change] (label)}<span>{label}: {change > 0 ? '+' : ''}{fmt(change)} {trend.unit} since last month.</span> {/each}</p>
  {/if}
  <div class="sr-only"><table>
    <caption>{trend.title} ({trend.unit})</caption>
    <thead><tr><th scope="col">Date</th>{#each trend.series as s (s.label)}<th scope="col">{s.label}</th>{/each}</tr></thead>
    <tbody>
      {#each dates as d (d)}
        <tr><th scope="row">{d}</th>{#each trend.series as s (s.label)}<td>{s.points.find((p) => p[0] === d)?.[1] ?? '—'}</td>{/each}</tr>
      {/each}
    </tbody>
  </table></div>
</figure>

<style>
  .trend {
    margin: 0.5rem 0 1rem;
    max-width: 40rem;
  }
  figcaption {
    font-weight: 700;
  }
  svg {
    width: 100%;
    height: auto;
    display: block;
  }
  .axis {
    stroke: var(--text-muted);
    stroke-width: 1;
  }
  .tick {
    fill: var(--text-muted);
    font-size: 0.625rem; /* follows the text-size slider */
  }
  .line {
    fill: none;
    stroke-width: 2;
  }
  .s0 {
    stroke: var(--text);
    fill: var(--text);
  }
  .s1 {
    stroke: var(--accent);
    fill: var(--accent);
  }
  .s2 {
    stroke: var(--text-muted);
    fill: var(--text-muted);
  }
  .s3 {
    stroke: var(--text);
    fill: var(--text);
  }
  path.line {
    fill: none;
  }
  .legend {
    list-style: none;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
    font-size: 0.9rem;
  }
  .legend li {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
  }
  .legend svg {
    width: 26px;
  }
  .since span {
    margin-right: 1rem;
  }
  @media (forced-colors: active) {
    .s0,
    .s1,
    .s2,
    .s3,
    .axis {
      stroke: CanvasText;
      fill: CanvasText;
    }
    path.line {
      fill: none;
    }
    .tick {
      fill: CanvasText;
    }
  }
</style>
