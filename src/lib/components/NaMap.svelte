<!--
  North America, clickable and zoomable (batch W). Natural Earth's states,
  provinces and countries (public domain), projected Albers equal-area conic
  as the USGS does for North America (tools/na-convert).

  The mouse: the wheel zooms around the pointer, dragging pans, and a click
  (a press that doesn't move) gives that point (onpoint) and picks its state,
  province or country (onregion). The keyboard and Narrator: Zoom in, Zoom out
  and Whole map buttons, and the menu below, which also zooms to the place
  chosen. Markers show home, where the household is, and towns in reach.
-->
<script lang="ts">
  import type { MapRegion, NaMapData } from '../api';

  /** walk1: a day's walk (blue circle); walk3: three days' walk (green square); drive: by car (grey diamond). */
  type Marker = { lat: number; lon: number; label: string; kind: 'here' | 'home' | 'town' | 'walk1' | 'walk3' | 'drive' };
  let {
    map,
    markers = [],
    region = '',
    onregion,
    onpoint,
    drive = '',
  }: { map: NaMapData; markers?: Marker[]; region?: string; onregion?: (id: string) => void; onpoint?: (lat: number, lon: number) => void; drive?: string } = $props();

  const rad = Math.PI / 180;
  const p = $derived(map.projection);
  const n = $derived((Math.sin(p.p1 * rad) + Math.sin(p.p2 * rad)) / 2);
  const C = $derived(Math.cos(p.p1 * rad) ** 2 + 2 * n * Math.sin(p.p1 * rad));
  const rho0 = $derived((p.radiusKm * Math.sqrt(C - 2 * n * Math.sin(p.lat0 * rad))) / n);

  /** Latitude and longitude to the map's coordinates. */
  function project(lat: number, lon: number): [number, number] {
    const l = lon > 100 ? lon - 360 : lon;
    const rho = (p.radiusKm * Math.sqrt(C - 2 * n * Math.sin(lat * rad))) / n;
    const th = n * (l * rad - p.lon0 * rad);
    return [(rho * Math.sin(th) - p.minX) * p.scale, (p.maxY - (rho0 - rho * Math.cos(th))) * p.scale];
  }
  /** The map's coordinates back to latitude and longitude (the inverse Albers). */
  function unproject(vx: number, vy: number): [number, number] {
    const x = vx / p.scale + p.minX;
    const y = p.maxY - vy / p.scale;
    const rho = Math.sqrt(x * x + (rho0 - y) ** 2);
    const th = Math.atan2(x, rho0 - y);
    return [Math.asin((C - ((rho * n) / p.radiusKm) ** 2) / (2 * n)) / rad, p.lon0 + th / n / rad];
  }

  // ----- zoom and pan: the view box -----
  const MAX_ZOOM = 12;
  // The map file never changes while the panel is open: its size is read once.
  // svelte-ignore state_referenced_locally
  let vb = $state({ x: 0, y: 0, w: map.width, h: map.height });
  const zoom = $derived(map.width / vb.w);
  function setView(x: number, y: number, w: number) {
    const ww = Math.min(map.width, Math.max(map.width / MAX_ZOOM, w));
    const hh = (ww * map.height) / map.width;
    vb = { x: Math.min(Math.max(x, -ww * 0.25), map.width - ww * 0.75), y: Math.min(Math.max(y, -hh * 0.25), map.height - hh * 0.75), w: ww, h: hh };
  }
  /** Zoom by a factor about a point of the map (default: the middle of the view). */
  function zoomBy(f: number, cx = vb.x + vb.w / 2, cy = vb.y + vb.h / 2) {
    const w = vb.w / f;
    setView(cx - ((cx - vb.x) / vb.w) * w, cy - ((cy - vb.y) / vb.h) * ((w * map.height) / map.width), w);
  }
  function whole() {
    vb = { x: 0, y: 0, w: map.width, h: map.height };
  }

  /** A region's bounds, read from its path. */
  function bounds(r: MapRegion): [number, number, number, number] {
    const nums = r.d.match(/-?\d+(\.\d+)?/g)?.map(Number) ?? [];
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i + 1 < nums.length; i += 2) {
      x0 = Math.min(x0, nums[i]);
      x1 = Math.max(x1, nums[i]);
      y0 = Math.min(y0, nums[i + 1]);
      y1 = Math.max(y1, nums[i + 1]);
    }
    return [x0, y0, x1, y1];
  }
  function zoomTo(id: string) {
    const r = map.regions.find((x) => x.id === id);
    if (!r) return whole();
    const [x0, y0, x1, y1] = bounds(r);
    const pad = 0.15;
    const w = Math.max((x1 - x0) * (1 + 2 * pad), ((y1 - y0) * (1 + 2 * pad) * map.width) / map.height);
    setView((x0 + x1) / 2 - w / 2, (y0 + y1) / 2 - (w * map.height) / map.width / 2, w);
  }

  let svg: SVGSVGElement | undefined = $state();
  function toMap(e: { clientX: number; clientY: number }): { x: number; y: number } | null {
    if (!svg) return null;
    const m = svg.getScreenCTM();
    if (!m) return null;
    const pt = svg.createSVGPoint();
    pt.x = e.clientX;
    pt.y = e.clientY;
    return pt.matrixTransform(m.inverse());
  }
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const at = toMap(e);
    zoomBy(e.deltaY < 0 ? 1.25 : 0.8, at?.x, at?.y);
  }
  // A press that moves more than a few pixels pans; one that doesn't is a click.
  let press: { x: number; y: number; vx: number; vy: number; moved: boolean } | null = null;
  function ondown(e: PointerEvent) {
    press = { x: e.clientX, y: e.clientY, vx: vb.x, vy: vb.y, moved: false };
    svg?.setPointerCapture?.(e.pointerId);
  }
  function onmove(e: PointerEvent) {
    if (!press || !svg) return;
    const dx = e.clientX - press.x;
    const dy = e.clientY - press.y;
    if (!press.moved && Math.hypot(dx, dy) < 4) return;
    press.moved = true;
    const k = vb.w / (svg.getBoundingClientRect().width || 1);
    setView(press.vx - dx * k, press.vy - dy * k, vb.w);
  }
  function onup(e: PointerEvent) {
    const was = press;
    press = null;
    if (!was || was.moved) return;
    const target = (e.target as Element | null)?.closest?.('[data-region]');
    const id = target?.getAttribute('data-region') ?? null;
    const at = toMap(e);
    if (id) onregion?.(id);
    if (at) {
      const [lat, lon] = unproject(at.x, at.y);
      if (Number.isFinite(lat) && Number.isFinite(lon)) onpoint?.(+lat.toFixed(5), +lon.toFixed(5));
    }
  }

  const COUNTRY_LABEL: Record<string, string> = { US: 'United States', CA: 'Canada', MX: 'Mexico' };
  const groups = $derived(
    ['US', 'CA', 'MX', 'other'].map((c) => ({
      label: c === 'other' ? 'Central America, the Caribbean, Greenland and Bermuda' : COUNTRY_LABEL[c],
      items: map.regions.filter((r) => (c === 'other' ? !COUNTRY_LABEL[r.country] : r.country === c)).sort((a, b) => a.name.localeCompare(b.name)),
    })),
  );
  const chosen = $derived(map.regions.find((r) => r.id === region));
  // Markers keep their size on screen at any zoom.
  const k = $derived(1 / zoom);
</script>

<div class="na-map">
  <div class="row tools" role="group" aria-label="Map view">
    <button type="button" onclick={() => zoomBy(1.6)} disabled={zoom >= MAX_ZOOM - 0.01}>Zoom in</button>
    <button type="button" onclick={() => zoomBy(1 / 1.6)} disabled={zoom <= 1.001}>Zoom out</button>
    <button type="button" onclick={whole} disabled={zoom <= 1.001}>Whole map</button>
    {#if markers.some((m) => m.kind !== 'town')}
      <button type="button" onclick={() => { const m = markers.find((x) => x.kind === 'here') ?? markers[0]; const [x, y] = project(m.lat, m.lon); setView(x - map.width / 16, y - map.height / 16, map.width / 8); }}>Zoom to {markers.some((x) => x.kind === 'here') ? 'where you are' : 'home'}</button>
    {/if}
    <span class="hint" aria-live="polite">{zoom > 1.01 ? `Zoomed ${zoom.toFixed(1)} times. Drag to move the map.` : 'Scroll to zoom; drag to move.'}</span>
  </div>
  <!-- The map is for the mouse; the buttons and the menu give the same to the keyboard and Narrator. -->
  <svg
    bind:this={svg}
    viewBox={`${vb.x} ${vb.y} ${vb.w} ${vb.h}`}
    role="img"
    aria-label="Map of North America: click a place to choose it"
    {onwheel}
    onpointerdown={ondown}
    onpointermove={onmove}
    onpointerup={onup}
  >
    <rect x={-map.width} y={-map.height} width={map.width * 3} height={map.height * 3} class="sea" />
    {#each map.regions as r (r.id)}
      <path d={r.d} data-region={r.id} class="land" class:picked={r.id === region} class:us={r.country === 'US'} class:ca={r.country === 'CA'} class:mx={r.country === 'MX'} vector-effect="non-scaling-stroke"><title>{r.name}</title></path>
    {/each}
    {#if zoom >= 3}
      {#each map.regions as r (r.id)}
        <text x={r.cx} y={r.cy} class="label" font-size={11 * k} text-anchor="middle">{r.name}</text>
      {/each}
    {/if}
    <!-- Towns first, so home and here sit on top. Shapes as well as colors: never color alone. -->
    {#each markers.filter((m) => m.kind === 'drive' || m.kind === 'walk3' || m.kind === 'walk1' || m.kind === 'town') as m, i (i)}
      {@const [x, y] = project(m.lat, m.lon)}
      {#if m.kind === 'drive'}
        <rect x={x - 4 * k} y={y - 4 * k} width={8 * k} height={8 * k} transform={`rotate(45 ${x} ${y})`} class="m-drive" stroke-width={1 * k}><title>{m.label}</title></rect>
      {:else if m.kind === 'walk3'}
        <rect x={x - 4 * k} y={y - 4 * k} width={8 * k} height={8 * k} class="m-walk3" stroke-width={1 * k}><title>{m.label}</title></rect>
      {:else if m.kind === 'walk1'}
        <circle cx={x} cy={y} r={4.5 * k} class="m-walk1" stroke-width={1 * k}><title>{m.label}</title></circle>
      {:else}
        <circle cx={x} cy={y} r={3 * k} class="m-town"><title>{m.label}</title></circle>
      {/if}
    {/each}
    {#each markers.filter((m) => m.kind === 'here' || m.kind === 'home') as m, i (i)}
      {@const [x, y] = project(m.lat, m.lon)}
      <circle cx={x} cy={y} r={6 * k} class={m.kind === 'here' ? 'm-here' : 'm-home'} stroke-width={2 * k}><title>{m.label}</title></circle>
    {/each}
  </svg>
  <p class="legend hint">
    <span class="dot here" aria-hidden="true"></span> Where you are · <span class="dot home" aria-hidden="true"></span> Home
    {#if markers.some((m) => m.kind === 'walk1')} · <span class="key walk1" aria-hidden="true"></span> A day's walk (circle){/if}
    {#if markers.some((m) => m.kind === 'walk3')} · <span class="key walk3" aria-hidden="true"></span> Three days' walk (square){/if}
    {#if markers.some((m) => m.kind === 'drive')} · <span class="key drive" aria-hidden="true"></span> {drive || 'By car'} (diamond){/if}
    {#if markers.some((m) => m.kind === 'town')} · <span class="dot town" aria-hidden="true"></span> Towns in reach{/if}.
    Map: Natural Earth.
  </p>
  <div class="field">
    <label for="na-region">State, province or country</label>
    <select
      id="na-region"
      value={region}
      onchange={(e) => {
        onregion?.(e.currentTarget.value);
        zoomTo(e.currentTarget.value);
      }}
    >
      <option value="">All of North America</option>
      {#each groups as g (g.label)}
        <optgroup label={g.label}>
          {#each g.items as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
        </optgroup>
      {/each}
    </select>
    {#if chosen}<span class="hint">Town searches look in {chosen.name} only; the map shows it.</span>{/if}
  </div>
</div>

<style>
  .na-map svg {
    width: 100%;
    height: 26rem;
    display: block;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .na-map svg:active {
    cursor: grabbing;
  }
  .tools {
    flex-wrap: wrap;
    align-items: center;
    margin-bottom: 0.4rem;
  }
  .sea {
    fill: var(--surface);
  }
  .land {
    fill: color-mix(in srgb, var(--text) 10%, var(--surface));
    stroke: var(--text-muted);
    stroke-width: 0.7;
  }
  .land.us {
    fill: color-mix(in srgb, var(--accent) 14%, var(--surface));
  }
  .land.ca {
    fill: color-mix(in srgb, var(--ok, green) 14%, var(--surface));
  }
  .land.mx {
    fill: color-mix(in srgb, var(--danger) 10%, var(--surface));
  }
  .land:hover {
    fill: color-mix(in srgb, var(--accent) 30%, var(--surface));
  }
  .land.picked {
    fill: color-mix(in srgb, var(--accent) 45%, var(--surface));
    stroke: var(--text);
    stroke-width: 1.5;
  }
  .label {
    fill: var(--text);
    pointer-events: none;
    font-family: inherit;
  }
  .m-here {
    fill: var(--danger);
    stroke: var(--surface);
  }
  .m-home {
    fill: var(--accent);
    stroke: var(--surface);
  }
  .m-town {
    fill: var(--text);
    stroke: none;
  }
  /* Blue, green and grey, as the author chose; each with its own shape too. */
  .m-walk1 {
    fill: #1f6fd1;
    stroke: var(--surface);
  }
  .m-walk3 {
    fill: #2e8b3d;
    stroke: var(--surface);
  }
  .m-drive {
    fill: #7a7a7a;
    stroke: var(--surface);
  }
  .key {
    display: inline-block;
    width: 0.65rem;
    height: 0.65rem;
    vertical-align: middle;
  }
  .key.walk1 {
    background: #1f6fd1;
    border-radius: 50%;
  }
  .key.walk3 {
    background: #2e8b3d;
  }
  .key.drive {
    background: #7a7a7a;
    transform: rotate(45deg) scale(0.85);
  }
  .legend {
    margin: 0.3rem 0 0.6rem;
  }
  .dot {
    display: inline-block;
    width: 0.7rem;
    height: 0.7rem;
    border-radius: 50%;
    vertical-align: middle;
  }
  .dot.here {
    background: var(--danger);
  }
  .dot.home {
    background: var(--accent);
  }
  .dot.town {
    background: var(--text);
    width: 0.4rem;
    height: 0.4rem;
  }
  @media (forced-colors: active) {
    .land {
      fill: Canvas;
      stroke: CanvasText;
    }
    .land.picked {
      fill: Highlight;
    }
    .label,
    .m-here,
    .m-home,
    .m-town,
    .m-walk1,
    .m-walk3,
    .m-drive {
      fill: CanvasText;
    }
  }
</style>
