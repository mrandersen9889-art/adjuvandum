<!--
  The Social Map (2026-11-23, step 3; under Network). Everyone the household
  knows, in rings from the household outward: one ring per tier (Household,
  Extended family, Close friends, Friends, Neighbors, Parish, town and civic).
  Faint zones behind the rings carry Bronfenbrenner's names, in his spirit
  rather than his letter; in high-contrast mode they become outlines.

    line weight  = tie strength (help given and received: untested, tested, strong)
    line dashes  = crisis trust ("Would they show up?")
    square       = an organization; circle = a person; † = has died
    house shape  = a paired household (Phase 9 stage 2), in its own color: Fellowship on Close friends,
                   Village on Neighbors, a group's household on Parish, town and civic
    time slider  = the chronosystem: each tier as it was on a date (tier history,
                   0032); those who have died show until their death date

  Reading a crowded map (user request 2026-11-23, "like Obsidian's graph"):
  names in a crowded ring appear as you zoom in; hovering or focusing a person
  lights them and everyone they know, dims the rest, and shows a card with who
  they know. People who know each other sit side by side in their ring, and a
  crowded ring spreads into lanes. Lines and names keep their size on screen as
  you zoom, so zooming in opens the map up.

  Pan by dragging the background (or arrow keys on the map), zoom with the
  wheel or the buttons. Drag a person to place them (or focus them and use the
  arrow keys); the place is remembered until "Tidy up". Enter or a click opens
  their profile. A table view lists the same people for screen readers.
  Nothing animates and nothing runs between inputs.
-->
<script lang="ts">
  import { api, errorText, today, type MapNode, type SocialMap } from '../api';
  import { go, openPerson, openReport } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';
  import { prefs } from '../stores/prefs.svelte';

  let m = $state<SocialMap | null>(null);
  let loadError = $state('');
  async function load() {
    try {
      m = await api.socialMap();
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  // ----- geometry (map units; the household at 0, 0)
  const CORE = 70; // the household's circle
  const BAND = 80; // each outer tier
  const outer = (rank: number) => (rank === 0 ? CORE : CORE + rank * BAND);
  const inner = (rank: number) => (rank === 0 ? 0 : outer(rank - 1));
  const MACRO = outer(5) + 70;
  const SPACING = 56; // the arc each person wants in a ring before it spreads into lanes
  const LABEL_ROOM = 90; // the arc (screen pixels at 100% text) a name wants before names wait for zoom or hover

  // ----- the time slider (chronosystem)
  const day = 86_400_000;
  const toMs = (d: string) => Date.parse(`${d}T12:00:00Z`);
  const toDate = (ms: number) => new Date(ms).toISOString().slice(0, 10);
  const first = $derived(m?.since && m.since < today() ? m.since : today());
  const span = $derived(Math.max(0, Math.round((toMs(today()) - toMs(first)) / day)));
  let offset = $state<number | null>(null); // days after `first`; null = today
  const asOf = $derived(offset == null || offset >= span ? today() : toDate(toMs(first) + offset * day));

  /** Each person's tier on the date shown, or null if not known yet, or died by then. */
  function rankOn(n: MapNode, d: string): number | null {
    if (n.diedOn && n.diedOn <= d) return null;
    let c: string | null = null;
    for (const h of n.history) if (h.fromOn <= d) c = h.circleId;
    if (c == null) return null;
    return m!.rings.find((r) => r.circleId === c)?.rank ?? 5;
  }

  let showIndirect = $state(false);

  // Dragged places, as saved, plus any move in progress.
  let moved = $state<Record<string, { x: number; y: number }>>({});

  // Who knows whom (every kind of link), for clustering, highlighting and the card.
  const adjacent = $derived.by(() => {
    const a = new Map<string, Set<string>>();
    for (const l of m?.links ?? []) {
      if (!a.has(l.a)) a.set(l.a, new Set());
      if (!a.has(l.b)) a.set(l.b, new Set());
      a.get(l.a)!.add(l.b);
      a.get(l.b)!.add(l.a);
    }
    return a;
  });
  /** A cluster key per person: people who know each other (directly or in a chain) share one. */
  const cluster = $derived.by(() => {
    const parent = new Map<string, string>();
    const find = (x: string): string => {
      while (parent.get(x) !== x) x = parent.get(x) ?? x;
      return x;
    };
    for (const n of m?.nodes ?? []) parent.set(n.id, n.id);
    for (const l of m?.links ?? []) {
      const [ra, rb] = [find(l.a), find(l.b)];
      if (ra !== rb) parent.set(ra < rb ? rb : ra, ra < rb ? ra : rb);
    }
    const name = new Map((m?.nodes ?? []).map((n) => [n.id, n.name]));
    const label = new Map<string, string>();
    for (const n of m?.nodes ?? []) {
      const r = find(n.id);
      const nm = name.get(n.id)!;
      if (!label.has(r) || nm.localeCompare(label.get(r)!) < 0) label.set(r, nm);
    }
    return new Map((m?.nodes ?? []).map((n) => [n.id, label.get(find(n.id))!]));
  });

  type Placed = { n: MapNode; rank: number; x: number; y: number };
  const layout = $derived.by((): { placed: Placed[]; count: number[]; room: number[] } => {
    if (!m) return { placed: [], count: [], room: [] };
    const shown = m.nodes
      .map((n) => ({ n, rank: rankOn(n, asOf) }))
      .filter((p): p is { n: MapNode; rank: number } => p.rank != null && (showIndirect || !p.n.indirect));
    const placed: Placed[] = [];
    const count: number[] = [];
    const roomAt: number[] = [];
    for (let rank = 0; rank <= 5; rank++) {
      const here = shown
        .filter((p) => p.rank === rank)
        .sort((a, b) => (cluster.get(a.n.id) ?? '').localeCompare(cluster.get(b.n.id) ?? '') || a.n.name.localeCompare(b.n.name));
      const mid = rank === 0 ? (here.length > 1 ? 38 : 0) : (inner(rank) + outer(rank)) / 2;
      const room = 2 * Math.PI * Math.max(mid, 1);
      count[rank] = here.length;
      roomAt[rank] = room;
      const lanes = rank === 0 ? 1 : Math.min(3, Math.max(1, Math.ceil((here.length * SPACING) / room)));
      here.forEach((p, i) => {
        const a = -Math.PI / 2 + rank * 0.45 + (2 * Math.PI * i) / Math.max(1, here.length);
        const lane = i % lanes;
        const r = mid + (lanes === 1 ? 0 : -26 + (52 * lane) / (lanes - 1));
        const own = moved[p.n.id] ?? (p.n.x != null && p.n.y != null && p.rank === p.n.rank ? { x: p.n.x, y: p.n.y } : null);
        placed.push({ ...p, x: own?.x ?? r * Math.cos(a), y: own?.y ?? r * Math.sin(a) });
      });
    }
    return { placed, count, room: roomAt };
  });
  const placed = $derived(layout.placed);
  const at = $derived(new Map(placed.map((p) => [p.n.id, p])));
  // Relations are drawn as the household's ties (below); the other links are who knows whom.
  const links = $derived(m ? m.links.filter((l) => l.kind !== 'relation' && at.has(l.a) && at.has(l.b)) : []);
  const kindOf = $derived(new Map((m?.links ?? []).flatMap((l) => [[l.a + '|' + l.b, l.kind], [l.b + '|' + l.a, l.kind]] as const)));
  /** The household's tie from each contact: to each member who holds a relationship with them, else to the center. */
  type Tie = { key: string; p: Placed; x: number; y: number; to: string | null };
  const ties = $derived.by((): Tie[] => {
    const out: Tie[] = [];
    for (const p of placed) {
      if (p.rank === 0 || p.n.indirect) continue;
      const members = [...(adjacent.get(p.n.id) ?? [])].filter((id) => kindOf.get(p.n.id + '|' + id) === 'relation' && at.get(id)?.rank === 0);
      if (members.length) for (const id of members) out.push({ key: p.n.id + '|' + id, p, x: at.get(id)!.x, y: at.get(id)!.y, to: id });
      else out.push({ key: p.n.id + '|hub', p, x: 0, y: 0, to: null });
    }
    return out;
  });

  // ----- hover and focus: light one person and everyone they know
  let hot = $state<string | null>(null);
  let card = $state<string | null>(null);
  const lit = $derived.by(() => {
    if (!hot || !at.has(hot)) return null;
    return new Set([hot, ...[...(adjacent.get(hot) ?? [])].filter((x) => at.has(x))]);
  });
  function light(id: string | null) {
    hot = id;
    if (id) card = id;
  }
  // A ring's names show once each has its room on screen (zoom in, or hover, for the rest).
  const showLabel = (p: Placed) => (lit ? lit.has(p.n.id) : layout.count[p.rank] <= 1 || layout.count[p.rank] * LABEL_ROOM * px <= layout.room[p.rank]);
  const showLink = (l: { a: string; b: string }) => (lit ? l.a === hot || l.b === hot : showIndirect);
  const dim = (id: string) => !!lit && !lit.has(id);

  const cardNode = $derived(card ? m?.nodes.find((n) => n.id === card) ?? null : null);
  const nameOf = (id: string) => m?.nodes.find((n) => n.id === id)?.name ?? '';
  const byName = (a: string, b: string) => nameOf(a).localeCompare(nameOf(b));
  const cardNear = $derived(cardNode ? [...(adjacent.get(cardNode.id) ?? [])].filter((x) => x !== cardNode.metThrough).sort(byName) : []);
  const cardRelated = $derived(cardNear.filter((x) => kindOf.get(cardNode!.id + '|' + x) === 'relation'));
  const cardKnows = $derived(cardNear.filter((x) => kindOf.get(cardNode!.id + '|' + x) !== 'relation'));
  /** Who could be linked from the card: anyone else alive and not linked yet. */
  const linkable = $derived(
    cardNode && !cardNode.diedOn && cardNode.kind !== 'household'
      ? m!.nodes.filter((n) => n.id !== cardNode.id && !n.diedOn && n.kind !== 'household' && !(adjacent.get(cardNode.id)?.has(n.id))).sort((a, b) => a.name.localeCompare(b.name))
      : [],
  );
  let linkTo = $state('');
  async function setKnows(other: string, on: boolean) {
    if (!cardNode || !other) return;
    try {
      await api.setKnows(cardNode.id, other, on);
      announce(on ? `${cardNode.name} knows ${nameOf(other)}.` : `Link between ${cardNode.name} and ${nameOf(other)} removed.`);
      linkTo = '';
      await load();
    } catch (e) {
      loadError = errorText(e);
    }
  }

  // ----- line styles
  const WEIGHT = [1.2, 2.6, 4.5];
  const STRENGTH = ['Untested', 'Tested (helped 1 or 2 times)', 'Strong (helped 3 times or more)'];
  const DASH: Record<string, string> = { yes: '', likely: '10 5', unsure: '4 5', no: '1 7' };
  const dash = (t: string | null) => (t ? DASH[t] : '2 3');

  // ----- pan and zoom
  let tx = $state(0);
  let ty = $state(0);
  let k = $state(1);
  let svg = $state<SVGSVGElement | null>(null);
  function zoom(f: number) {
    k = Math.min(5, Math.max(0.4, k * f));
  }
  function resetView() {
    tx = ty = 0;
    k = 1;
  }
  // Names keep the same size on screen at any zoom and follow the text-size slider:
  // px is one screen pixel (at 100% text) in map units inside the zoomed group.
  let frameW = $state(0);
  function measure(node: HTMLElement) {
    if (typeof ResizeObserver === 'undefined') return; // test DOMs have none: names keep the map-unit size
    const ro = new ResizeObserver(() => (frameW = node.clientWidth));
    ro.observe(node);
    return { destroy: () => ro.disconnect() };
  }
  const px = $derived(((2 * MACRO + 20) / (frameW || 2 * MACRO + 20)) * (prefs.textScale / 100) / k);
  const fs = $derived(14 * px);
  const capFs = $derived(12 * px);
  // Ring and zone names show only when they fit in the narrowest band (70 units, outside the last ring); zoom in for them.
  const ringText = $derived(capFs * 1.6 <= 70);
  const dot = $derived(1 / Math.sqrt(k));
  /** Screen point → map units (the viewBox, then the pan and zoom). */
  function toMap(cx: number, cy: number): { x: number; y: number } | null {
    const ctm = svg?.getScreenCTM?.();
    if (!svg || !ctm) return null;
    const p = new DOMPoint(cx, cy).matrixTransform(ctm.inverse());
    return { x: (p.x - tx) / k, y: (p.y - ty) / k };
  }
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    zoom(e.deltaY < 0 ? 1.15 : 1 / 1.15);
  }
  // Not passive, so the wheel zooms the map instead of scrolling the page.
  $effect(() => {
    const el = svg;
    if (!el) return;
    el.addEventListener('wheel', onwheel, { passive: false });
    return () => el.removeEventListener('wheel', onwheel);
  });

  // One pointer at a time: panning the background, or dragging a person.
  let drag: { id: string | null; sx: number; sy: number; ox: number; oy: number; movedPx: number } | null = null;
  function downBackground(e: PointerEvent) {
    drag = { id: null, sx: e.clientX, sy: e.clientY, ox: tx, oy: ty, movedPx: 0 };
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
  }
  function downNode(e: PointerEvent, p: Placed) {
    e.stopPropagation();
    drag = { id: p.n.id, sx: e.clientX, sy: e.clientY, ox: p.x, oy: p.y, movedPx: 0 };
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
  }
  function onmove(e: PointerEvent) {
    if (!drag) return;
    drag.movedPx = Math.max(drag.movedPx, Math.hypot(e.clientX - drag.sx, e.clientY - drag.sy));
    if (drag.id == null) {
      const ctm = svg?.getScreenCTM?.();
      const s = ctm ? ctm.a : 1;
      tx = drag.ox + (e.clientX - drag.sx) / s;
      ty = drag.oy + (e.clientY - drag.sy) / s;
    } else if (drag.movedPx > 3) {
      const q = toMap(e.clientX, e.clientY);
      if (q) moved = { ...moved, [drag.id]: q };
    }
  }
  async function onup() {
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.id == null) {
      // A click on the background (not a pan) puts the card away.
      if (d.movedPx <= 3) card = null;
      return;
    }
    const p = at.get(d.id);
    if (!p) return;
    if (d.movedPx > 3) await savePlace(p.n, p.x, p.y);
    else openNode(p.n);
  }
  async function savePlace(n: MapNode, x: number, y: number) {
    try {
      await api.setMapPosition(n.id, Math.round(x * 10) / 10, Math.round(y * 10) / 10);
    } catch (e) {
      loadError = errorText(e);
    }
  }
  /** The profile: Household for a member, Relationships for others; In memory (Household) for those who have died. */
  function openNode(n: MapNode) {
    if (n.diedOn) go('household');
    else if (n.kind === 'household') go(n.circle === 'Close friends' ? 'fellowship' : 'community');
    else openPerson(n.id, n.kind === 'member');
  }

  // Keyboard: arrows on a person move them; on the map they pan; + and - zoom.
  function nodeKey(e: KeyboardEvent, p: Placed) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      openNode(p.n);
      return;
    }
    if (e.key === 'Escape') {
      light(null);
      card = null;
      return;
    }
    const step = e.shiftKey ? 40 : 10;
    const d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (!d) return;
    e.preventDefault();
    e.stopPropagation();
    const q = { x: p.x + d[0], y: p.y + d[1] };
    moved = { ...moved, [p.n.id]: q };
    savePlace(p.n, q.x, q.y);
  }
  function mapKey(e: KeyboardEvent) {
    const d = { ArrowLeft: [40, 0], ArrowRight: [-40, 0], ArrowUp: [0, 40], ArrowDown: [0, -40] }[e.key];
    if (d) {
      e.preventDefault();
      tx += d[0];
      ty += d[1];
    } else if (e.key === '+' || e.key === '=') {
      e.preventDefault();
      zoom(1.25);
    } else if (e.key === '-') {
      e.preventDefault();
      zoom(0.8);
    } else if (e.key === '0') {
      e.preventDefault();
      resetView();
    }
  }

  async function tidy() {
    try {
      await api.tidySocialMap();
      moved = {};
      await load();
      announce('Everyone is back in the automatic layout.');
    } catch (e) {
      loadError = errorText(e);
    }
  }

  const describe = (p: Placed) => {
    const died = p.n.diedOn ? `; died ${p.n.diedOn}` : '';
    if (p.n.kind === 'member') return `${p.n.name}, Household${died}`;
    if (p.n.kind === 'household') return `${p.n.name}, paired household; ${p.n.trustLabel.toLowerCase()}; ${STRENGTH[p.n.strength].toLowerCase()}`;
    return `${p.n.name}, ${p.n.kind === 'organization' ? 'organization, ' : ''}${m!.rings[p.rank].name}; would they show up: ${p.n.trustLabel.toLowerCase()}; ${STRENGTH[p.n.strength].toLowerCase()}${p.n.indirect ? '; known through someone' : ''}${died}`;
  };
  const zoneFill = (key: string) => `var(--zone-${key})`;
  const counts = $derived(m ? m.rings.map((r) => ({ ...r, n: placed.filter((p) => p.rank === r.rank).length })) : []);
</script>

<h1 id="screen-title" tabindex="-1">Social Map</h1>
<p class="hint">
  Everyone the household knows, in rings from the household outward. Thicker lines are ties that have been tested by
  help given or received; the dashes show whether they would show up in a crisis. Squares are organizations; † marks
  those who have died. Point to someone (or Tab to them) to light up everyone they know; zoom in to read every name.
  Drag a person to place them; click or press Enter to open their profile.
  <button type="button" class="linkish" onclick={() => go('network')}>Back to Network</button>
  · <button type="button" class="linkish" onclick={() => openReport('orientation')}>Welcome and Orientation report</button> (who in the network could fill a role nobody in the house holds)
</p>

{#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
{#if !m}
  {#if !loadError}<p role="status">Loading…</p>{/if}
{:else}
  <div class="tools" role="group" aria-label="Map controls">
    <button type="button" onclick={() => zoom(1.25)} aria-label="Zoom in">+</button>
    <button type="button" onclick={() => zoom(0.8)} aria-label="Zoom out">−</button>
    <button type="button" onclick={resetView}>Reset view</button>
    <button type="button" onclick={tidy}>Tidy up</button>
    <label class="check"><input type="checkbox" bind:checked={showIndirect} /> Show people known only through someone, and who knows whom</label>
  </div>

  <div class="slider">
    <label for="sm-when">Chronosystem: the circles as of <strong>{asOf}</strong></label>
    <input
      id="sm-when"
      type="range"
      min="0"
      max={span}
      step="1"
      value={offset ?? span}
      oninput={(e) => (offset = Number((e.currentTarget as HTMLInputElement).value))}
      aria-valuetext={asOf}
      disabled={span === 0}
    />
    <span class="hint">{first} to today{span === 0 ? ' (tier changes are recorded from now on)' : ''}</span>
  </div>

  <div class="stage">
    <!-- The map pans by keyboard, so the frame takes focus and keys. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="frame" use:measure tabindex="0" role="region" aria-label="Social Map: drag or use the arrow keys to pan, plus and minus to zoom" onkeydown={mapKey}>
      <svg
        bind:this={svg}
        viewBox={`${-MACRO - 10} ${-MACRO - 10} ${2 * MACRO + 20} ${2 * MACRO + 20}`}
        role="group"
        aria-label={`The circles as of ${asOf}`}
        class:lit={!!lit}
        onpointerdown={downBackground}
        onpointermove={onmove}
        onpointerup={onup}
        onpointercancel={() => (drag = null)}
      >
        <g transform={`translate(${tx} ${ty}) scale(${k})`}>
          <!-- Bronfenbrenner's zones, faint, behind everything -->
          {#each [...m.zones].reverse() as z (z.key)}
            <circle class="zone" r={z.key === 'macro' ? MACRO : outer(z.toRank)} style:fill={zoneFill(z.key)} />
          {/each}
          {#each ringText ? m.zones : [] as z (z.key)}
            <text class="caption" x={0} y={-(z.key === 'macro' ? MACRO : outer(z.toRank)) + capFs * 1.4} text-anchor="middle" font-size={capFs}>{z.name}: {z.caption}</text>
          {/each}
          <!-- the six tiers -->
          {#each m.rings as r (r.circleId)}
            <circle class="ring" r={outer(r.rank)} vector-effect="non-scaling-stroke" />
            {#if r.rank > 0 && ringText}<text class="ring-name" x={0} y={outer(r.rank) - capFs * 0.5} text-anchor="middle" font-size={capFs}>{r.name}</text>{/if}
          {/each}
          <!-- the household's ties: weight = strength, dashes = trust -->
          {#each ties as t (t.key)}
            <line
              class="tie"
              class:dim={!!lit && !(lit.has(t.p.n.id) && (t.to == null || lit.has(t.to)))}
              x1={t.x}
              y1={t.y}
              x2={t.p.x}
              y2={t.p.y}
              stroke-width={WEIGHT[t.p.n.strength]}
              stroke-dasharray={dash(t.p.n.trust)}
              vector-effect="non-scaling-stroke"
            />
          {/each}
          {#each links.filter(showLink) as l (`${l.a}-${l.b}`)}
            {@const a = at.get(l.a)!}
            {@const b = at.get(l.b)!}
            <line class="link {l.kind}" class:hot={!!lit} x1={a.x} y1={a.y} x2={b.x} y2={b.y} vector-effect="non-scaling-stroke"
              ><title>{l.kind === 'group' ? `Both in ${l.label}` : l.kind === 'through' ? 'Known through' : l.kind === 'paired' ? `Of the ${l.label} household` : 'Know each other'}</title></line
            >
          {/each}
          <circle class="hub" r={5 * dot} />
          <!-- people and organizations -->
          {#each placed as p (p.n.id)}
            {@const s = (p.n.kind === 'member' ? 11 : 8) * dot}
            <g
              class="node {p.n.kind}"
              class:indirect={p.n.indirect}
              class:deceased={!!p.n.diedOn}
              class:dim={dim(p.n.id)}
              class:hot={hot === p.n.id}
              transform={`translate(${p.x} ${p.y})`}
              tabindex="0"
              role="button"
              aria-label={describe(p)}
              onpointerdown={(e) => downNode(e, p)}
              onpointerenter={() => light(p.n.id)}
              onpointerleave={() => light(null)}
              onfocus={() => light(p.n.id)}
              onblur={() => light(null)}
              onkeydown={(e) => nodeKey(e, p)}
            >
              {#if p.n.kind === 'organization'}<rect x={-s} y={-s} width={2 * s} height={2 * s} vector-effect="non-scaling-stroke" />
              {:else if p.n.kind === 'household'}<polygon points={`0,${-1.25 * s} ${1.1 * s},${-0.2 * s} ${1.1 * s},${s} ${-1.1 * s},${s} ${-1.1 * s},${-0.2 * s}`} vector-effect="non-scaling-stroke" />
              {:else}<circle r={s} vector-effect="non-scaling-stroke" />{/if}
              {#if showLabel(p)}
                <text y={s + fs * 1.05} text-anchor="middle" font-size={fs} style:stroke-width={3 / k} class:strong={hot === p.n.id}>{p.n.name}{p.n.diedOn ? ' †' : ''}</text>
              {/if}
            </g>
          {/each}
        </g>
      </svg>
    </div>

    <aside class="card about" aria-live="polite" aria-label="About this person">
      {#if cardNode}
        <h2>{cardNode.name}{cardNode.diedOn ? ' †' : ''}</h2>
        <p class="hint">
          {cardNode.kind === 'member' ? 'Household member' : cardNode.kind === 'household' ? `Paired household · ${cardNode.circle === 'Close friends' ? 'Fellowship' : 'Village'}` : `${cardNode.kind === 'organization' ? 'Organization' : 'Person'} · ${cardNode.circle}`}
        </p>
        {#if cardNode.diedOn}<p>Died {cardNode.diedOn}. Kept on the map until that day, to show who knew them.</p>{/if}
        {#if cardNode.kind !== 'member'}
          <p>Would they show up: {cardNode.trustLabel}<br />{STRENGTH[cardNode.strength]}</p>
        {/if}
        {#if cardNode.metThrough}<p>Known through {nameOf(cardNode.metThrough)}.</p>{/if}
        {#if cardRelated.length}
          <p><strong>{cardNode.kind === 'member' ? 'Related to:' : 'In the household:'}</strong> {cardRelated.map(nameOf).join(', ')}</p>
        {/if}
        {#if cardKnows.length}
          <p class="knows-h"><strong>Knows:</strong></p>
          <ul class="knows">
            {#each cardKnows as x (x)}
              <li>
                {nameOf(x)}
                {#if kindOf.get(`${cardNode.id}|${x}`) === 'knows'}
                  <button type="button" class="linkish" onclick={() => setKnows(x, false)} aria-label={`Remove the link between ${cardNode.name} and ${nameOf(x)}`}>Remove</button>
                {/if}
              </li>
            {/each}
          </ul>
        {:else if !cardRelated.length}
          <p>Knows no one else on the map yet.</p>
        {/if}
        {#if linkable.length}
          <form class="connect" onsubmit={(e) => { e.preventDefault(); setKnows(linkTo, true); }}>
            <label for="sm-link">{cardNode.name} also knows</label>
            <select id="sm-link" bind:value={linkTo}>
              <option value="">Choose…</option>
              {#each linkable as n (n.id)}<option value={n.id}>{n.name}</option>{/each}
            </select>
            <button type="submit" disabled={!linkTo}>Connect</button>
          </form>
        {/if}
        <button type="button" onclick={() => openNode(cardNode)}>{cardNode.diedOn ? 'Open In memory' : cardNode.kind === 'household' ? (cardNode.circle === 'Close friends' ? 'Open Fellowship' : 'Open Village') : 'Open the profile'}</button>
      {:else}
        <p class="hint">Point to someone, or Tab to them, to see who they know.</p>
      {/if}
    </aside>
  </div>

  <div class="legend" aria-label="Legend" role="group">
    <h2 class="sr-only">Legend</h2>
    <svg viewBox="0 0 320 118" aria-hidden="true">
      {#each STRENGTH as s, i (i)}
        <line class="tie" x1="6" y1={14 + i * 18} x2="56" y2={14 + i * 18} stroke-width={WEIGHT[i]} />
        <text x="64" y={18 + i * 18}>{s}</text>
      {/each}
      {#each [['yes', 'Would show up: yes'], ['likely', 'Likely'], ['unsure', 'Unsure'], ['no', 'No'], ['', 'Not rated']] as [t, label], i (i)}
        <line class="tie" x1={i < 3 ? 6 : 166} y1={74 + (i % 3) * 18} x2={i < 3 ? 56 : 216} y2={74 + (i % 3) * 18} stroke-width="2" stroke-dasharray={dash(t || null)} />
        <text x={i < 3 ? 64 : 224} y={78 + (i % 3) * 18}>{label}</text>
      {/each}
    </svg>
    <p class="hint">Circle: a person. Square: an organization. Filled: a household member. House shape, in its own color: a paired household (Fellowship or Village). Dashed outline: known through someone. †: has died.</p>
  </div>

  <details class="list">
    <summary>The same people as a table</summary>
    {#each counts.filter((c) => c.n) as c (c.circleId)}
      <h3>{c.name} ({c.n})</h3>
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">{c.name}</caption>
        <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th scope="col">Would they show up</th><th scope="col">Tie</th><th scope="col">Knows</th><th scope="col">Since</th><th scope="col"><span class="sr-only">Open</span></th></tr></thead>
        <tbody>
          {#each placed.filter((p) => p.rank === c.rank) as p (p.n.id)}
            <tr>
              <th scope="row">{p.n.name}{p.n.indirect ? ' (known through someone)' : ''}{p.n.diedOn ? ` (died ${p.n.diedOn})` : ''}</th>
              <td>{p.n.kind === 'member' ? 'Household member' : p.n.kind === 'organization' ? 'Organization' : p.n.kind === 'household' ? 'Paired household' : 'Person'}</td>
              <td>{p.n.kind === 'member' ? '—' : p.n.trustLabel}</td>
              <td>{p.n.kind === 'member' ? '—' : `${STRENGTH[p.n.strength]}`}</td>
              <td>{[...(adjacent.get(p.n.id) ?? [])].map(nameOf).sort().join(', ') || '—'}</td>
              <td>{[...p.n.history].reverse().find((h) => h.fromOn <= asOf)?.fromOn ?? ''}</td>
              <td><button type="button" class="linkish" onclick={() => openNode(p.n)} aria-label={`Open ${p.n.name}'s profile`}>Open</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/each}
  </details>
{/if}

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 0.8rem;
    align-items: center;
    margin: 0.5rem 0;
  }
  .check {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
  }
  .slider {
    display: grid;
    gap: 0.2rem;
    max-width: 40rem;
    margin: 0.5rem 0 0.8rem;
  }
  .stage {
    display: grid;
    grid-template-columns: minmax(0, 52rem) minmax(12rem, 18rem);
    gap: 1rem;
    align-items: start;
  }
  @media (max-width: 1100px) {
    .stage {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .about {
    margin: 0;
  }
  .about h2 {
    margin: 0 0 0.2rem;
    font-size: 1.15rem;
  }
  .knows-h {
    margin-bottom: 0.1rem;
  }
  .knows {
    margin-top: 0;
    padding-left: 1.2rem;
  }
  .connect {
    display: grid;
    gap: 0.3rem;
    margin: 0.6rem 0;
  }
  .connect button {
    justify-self: start;
  }
  .frame {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    touch-action: none;
    --zone-micro: rgba(59, 130, 246, 0.1);
    --zone-meso: rgba(34, 160, 90, 0.1);
    --zone-exo: rgba(214, 150, 20, 0.1);
    --zone-macro: rgba(128, 128, 128, 0.08);
  }
  .frame:focus-visible {
    outline: 3px solid var(--accent);
    outline-offset: 2px;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
    max-height: 78vh;
    user-select: none;
  }
  .frame svg {
    cursor: grab;
  }
  /* Faint Bronfenbrenner zones: colors at low strength, names at full contrast. */
  .zone {
    stroke: none;
  }
  .caption {
    fill: var(--text-muted);
    font-style: italic;
  }
  .ring {
    fill: none;
    stroke: var(--divider);
    stroke-width: 1;
  }
  .ring-name {
    fill: var(--text-muted);
  }
  .tie {
    stroke: var(--accent);
    fill: none;
  }
  .link {
    stroke: var(--text-muted);
    stroke-width: 1;
  }
  .link.group {
    stroke-dasharray: 1 3;
  }
  .link.through {
    stroke-dasharray: 6 3;
  }
  .link.hot {
    stroke: var(--accent-strong, var(--accent));
    stroke-width: 2.5;
  }
  .hub {
    fill: var(--accent);
  }
  .node {
    cursor: pointer;
  }
  .node circle,
  .node rect {
    fill: var(--surface);
    stroke: var(--text);
    stroke-width: 2;
  }
  .node.member circle {
    fill: var(--accent);
  }
  /* Paired households: their own color, the same in light and dark (with the house shape for those who can't tell colors). */
  .node polygon {
    fill: #0e8a7e;
    stroke: var(--text);
    stroke-width: 2;
  }
  .node.hot polygon,
  .node:focus-visible polygon {
    stroke: var(--accent);
  }
  .node.indirect circle,
  .node.indirect rect {
    stroke-dasharray: 3 2;
  }
  .node.deceased circle,
  .node.deceased rect {
    stroke: var(--text-muted);
    fill: var(--bg);
  }
  .node text {
    fill: var(--text);
    paint-order: stroke;
    stroke: var(--bg);
    stroke-linejoin: round;
  }
  .node text.strong {
    font-weight: 700;
  }
  .node.hot circle,
  .node.hot rect {
    stroke: var(--accent);
    stroke-width: 4;
  }
  /* Hovering one person: everyone else steps back. */
  .dim {
    opacity: 0.15;
  }
  .node:focus-visible {
    outline: none;
  }
  .node:focus-visible circle,
  .node:focus-visible rect {
    stroke: var(--accent);
    stroke-width: 4;
  }
  .legend {
    margin: 0.6rem 0;
  }
  /* The legend is drawn at 12 units in a 20rem box, so it grows whole with the text-size slider. */
  .legend svg {
    width: 20rem;
    max-width: 100%;
    height: auto;
  }
  .legend text {
    fill: var(--text);
    font-size: 12px;
  }
  .list h3 {
    margin: 0.8rem 0 0.3rem;
  }
  @media (forced-colors: active) {
    .zone {
      fill: none !important;
      stroke: CanvasText;
      stroke-dasharray: 2 4;
    }
    .tie,
    .link,
    .link.hot {
      stroke: CanvasText;
    }
    .node circle,
    .node rect,
    .node.deceased circle,
    .node.deceased rect {
      fill: Canvas;
      stroke: CanvasText;
    }
    .node.member circle,
    .hub {
      fill: CanvasText;
    }
    .node polygon {
      fill: Canvas;
      stroke: CanvasText;
    }
    .node.hot circle,
    .node.hot rect {
      stroke: Highlight;
    }
    .node text,
    .caption,
    .ring-name,
    .legend text {
      fill: CanvasText;
    }
    .dim {
      opacity: 0.35;
    }
  }
</style>
