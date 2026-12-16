<!--
  Small medieval line pictures beside each sidebar entry (author, 2026-12-02). Drawn here as SVG
  paths, bundled with the app (nothing fetched), in the current text color, so they
  follow light, dark and high-contrast themes. Decorative: hidden from Narrator, since
  each entry's name is already read.
-->
<script lang="ts" module>
  /** A circle as a path. */
  const c = (x: number, y: number, r: number) => `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
  /** A rounded rectangle as a path. */
  const r = (x: number, y: number, w: number, h: number, q = 2) =>
    `M${x + q} ${y}h${w - 2 * q}a${q} ${q} 0 0 1 ${q} ${q}v${h - 2 * q}a${q} ${q} 0 0 1 ${-q} ${q}h${-(w - 2 * q)}a${q} ${q} 0 0 1 ${-q} ${-q}v${-(h - 2 * q)}a${q} ${q} 0 0 1 ${q} ${-q}z`;

  /**
   * Medieval-themed (author, 2026-12-02): each picture is something a village of the
   * Middle Ages would know, chosen for what the screen does.
   */
  export const ICONS: Record<string, string[]> = {
    // The keep: the whole holding seen from the tower.
    dashboard: ['M5 9V4h3v2h2V4h4v2h2V4h3v5z', 'M6 9v12h12V9', 'M10 21v-3.5a2 2 0 0 1 4 0V21', 'M10 12.5h.01', 'M14 12.5h.01'],
    // A timber-framed cottage with its chimney.
    household: ['M3 11l9-7 9 7', 'M5 9.5V20h14V9.5', 'M15.5 6.5V3.5h2v4.5', 'M5 13.5h14', 'M5 13.5l4 6.5', 'M19 13.5l-4 6.5', 'M10.5 20v-3.5h3V20'],
    // The apothecary's mortar and pestle.
    medicines: ['M3 11h18', 'M4 11c0 4.4 3.6 7 8 7s8-2.6 8-7', 'M9 18l-1 3h8l-1-3', 'M13.5 11l5-8', 'M17.2 2.3l2.6 1.6'],
    // Two hooded figures.
    relationships: [c(9, 8, 3), 'M3 21v-3.5a6 6 0 0 1 12 0V21', c(17, 8.5, 2.5), 'M16.5 13.2A5 5 0 0 1 21 18v3'],
    // Houses round the parish church.
    community: ['M1.5 21h21', 'M2.5 21v-6l3.5-3 3.5 3v6', 'M9.5 21V11.5l4.5-4 4.5 4V21', 'M14 7.5V2.5', 'M12.5 4h3', 'M12.8 21v-3a1.2 1.2 0 0 1 2.4 0v3', 'M18.5 21v-5l2-1.6 2 1.6'],
    // The round table.
    fellowship: [c(12, 12, 4.5), c(12, 3.5, 1.5), c(12, 20.5, 1.5), c(3.5, 12, 1.5), c(20.5, 12, 1.5), c(6, 6, 1.2), c(18, 18, 1.2)],
    // A wooden signpost at the crossroads.
    villageguide: ['M12 3v18', 'M5 5h11l3 2.5L16 10H5z', 'M19 12H8l-3 2.5L8 17h11z', 'M8.5 21h7'],
    // A storehouse barrel.
    inventory: ['M6.5 3.5h11', 'M6.5 20.5h11', 'M6.5 3.5c-2 5.7-2 11.3 0 17', 'M17.5 3.5c2 5.7 2 11.3 0 17', 'M5 8.5h14', 'M5 15.5h14'],
    // A coin purse for market day.
    shopping: ['M8 7.5c-3 2-4.5 5-4.5 7.5a6 6 0 0 0 6 6h5a6 6 0 0 0 6-6c0-2.5-1.5-5.5-4.5-7.5', 'M8 7.5h8', 'M9 7.5L7.5 3.5', 'M15 7.5l1.5-4', c(12, 14.5, 2.2)],
    // A lit campfire: two crossed logs and the flame (author, 2026-12-11).
    fuel: ['M3.5 20.5l17-4', 'M3.5 16.5l17 4', 'M12 15.5c-3.2-1-4-4.3-1.8-7 .3 1.7 1.3 2.4 2 2.5-.5-2.4.6-5 2.8-6.5-.2 2.6 1.7 4.2 1.7 6.7 0 2.6-2 4.1-4.7 4.3z'],
    // A boundary stone with its carved mark: where each thing is kept (Locations, author 2026-12-14).
    locations: ['M7 21V8.5a5 5 0 0 1 10 0V21', 'M4.5 21h15', 'M12 9.5v6', 'M9.5 12.5h5'],
    // A traveller's satchel.
    kits: [r(3, 8, 18, 13, 2.5), 'M7.5 8V6.5a4.5 4.5 0 0 1 9 0V8', 'M3 12c4 2.5 14 2.5 18 0', r(10.5, 13.5, 3, 3, 0.5)],
    // A heraldic shield with a cross.
    readiness: ['M4 4h16v6.5c0 5.5-3.6 9-8 10.5-4.4-1.5-8-5-8-10.5z', 'M12 6.5v12', 'M7.5 10.5h9'],
    // Hunker down: the castle gate with its portcullis.
    // Risk: a warning triangle with a mark.
    risk: ['M12 3 2 20h20Z', 'M12 9v5', 'M12 17v.5'],
    testrun: ['M4 21V11a8 8 0 0 1 16 0v10', 'M8 4.2V21', 'M12 3v18', 'M16 4.2V21', 'M4 12.5h16', 'M4 17h16'],
    // Bug-out test: a swallow-tailed banner.
    bugouttest: ['M5 21V3', 'M5 4h14l-3 3.5 3 3.5H5', 'M3 21h5'],
    // Links of a chain.
    network: [r(2, 8.5, 11.5, 7, 3.5), r(10.5, 8.5, 11.5, 7, 3.5)],
    // A T-O map, as the medieval world maps were drawn.
    socialmap: [c(12, 12, 9), 'M3 11h18', 'M12 11v10'],
    // A scroll.
    reports: ['M6 3h12a2 2 0 0 1 0 4H6a2 2 0 0 1 0-4z', 'M6 17h12a2 2 0 0 1 0 4H6a2 2 0 0 1 0-4z', 'M5 7v10', 'M19 7v10', 'M8.5 10h7', 'M8.5 13.5h5'],
    // A charter with its wax seal.
    plans: [r(4, 3, 16, 14, 1.5), 'M7 7h10', 'M7 10h10', 'M7 13h5', c(16, 17.5, 3), 'M14.5 20.2l-1 2.8', 'M17.5 20.2l1 2.8'],
    // Quill and inkpot.
    tasks: ['M20.5 2.5c-6.5 1-10.5 5-12.5 12l1.5 1.5c7-2 11-6 11-13.5z', 'M9.5 16L6 20', 'M3 21h8', 'M4 21v-3h6v3'],
    // The smith's anvil: a craft learned.
    skills: ['M3 8h13a4.5 4.5 0 0 0 5 4h-5v3.5H8V12H6a3 3 0 0 1-3-3z', 'M9.5 15.5L8 20h8l-1.5-4.5', 'M6.5 20h11'],
    // An archery butt with an arrow in the gold.
    goals: [c(10, 14, 7), c(10, 14, 3.3), 'M10 14L20 4', 'M17 3.5l3 .5.5 3'],
    // A loaf of bread to share.
    giving: ['M3 15.5c0-4.3 4-7.5 9-7.5s9 3.2 9 7.5V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M8 11l1.5 2.5', 'M12 10.3l1.2 2.7', 'M16 11l1 2.5'],
    // A bound codex with its clasp.
    library: [r(4, 3, 15, 18, 1.5), 'M7.5 3v18', 'M19 10h2.5v4H19', c(13.2, 12, 2.4)],
    // A pocket calculator: its window and keys.
    calculator: [r(5, 2, 14, 20, 2), r(8, 5, 8, 4, 0.5), 'M8.5 13h.01', 'M12 13h.01', 'M15.5 13h.01', 'M8.5 16.5h.01', 'M12 16.5h.01', 'M15.5 16.5h3', 'M8.5 19.5h.01', 'M12 19.5h.01'],
    // Out through the gate.
    bugout: ['M2.5 21V11a5.5 5.5 0 0 1 11 0v10', 'M1 21h14', 'M9 15.5h13', 'M19 12.5l3 3-3 3'],
    // A compass rose.
    where: ['M12 2l2.5 7.5L22 12l-7.5 2.5L12 22l-2.5-7.5L2 12l7.5-2.5z', c(12, 12, 1.5)],
    // A signal beacon.
    emergency: ['M12 2.5c1.5 2.5 4 4.5 4 7a4 4 0 0 1-8 0c0-1.7.9-3 2-4 .2 1.4.9 2.3 2 2.5-.3-2 .1-3.8 0-5.5z', 'M4.5 13.5h15l-2 4h-11z', 'M8.5 17.5L7 21.5', 'M15.5 17.5l1.5 4'],
    // A child's crown.
    kids: ['M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5z', 'M5 19h14', c(12, 15, 1)],
    // A reading glass.
    search: [c(10.5, 10.5, 6.5), 'M15.2 15.2L21 21', 'M7.5 9a3.2 3.2 0 0 1 2-2'],
    // The skeleton key.
    lock: [c(7, 7, 4), c(7, 7, 1.3), 'M10 10l11 11', 'M16.5 16.5l-2.5 2.5', 'M19 19l-2 2'],
    // A mill wheel.
    settings: [c(12, 12, 8.5), c(12, 12, 2.5), 'M12 3.5v6', 'M12 14.5v6', 'M3.5 12h6', 'M14.5 12h6', 'M6 6l4.2 4.2', 'M13.8 13.8L18 18', 'M18 6l-4.2 4.2', 'M10.2 13.8L6 18'],
    // A candle: the light the name asks for.
    about: ['M12 2.5c1.6 2 2.2 3.2 2.2 4.3a2.2 2.2 0 0 1-4.4 0c0-1.1.6-2.3 2.2-4.3z', r(9, 10, 6, 10, 0.5), 'M5.5 21h13'],
    // A folded map with a road across it: the Menu map.
    menumap: ['M3 6l6-2.5 6 2.5 6-2.5v14.5l-6 2.5-6-2.5-6 2.5z', 'M9 3.5V18', 'M15 6v14.5', 'M5 15c2-1 3-3.5 5.5-3.5S14 14 19 9'],
    // A lantern to light the way: the Tutorial.
    tutorial: ['M10 2.5h4', 'M12 2.5V4', 'M8 7.5L9.5 4h5L16 7.5z', r(7, 7.5, 10, 11, 1), 'M8 18.5v2h8v-2', 'M12 10c1.3 1.5 1.8 2.4 1.8 3.2a1.8 1.8 0 0 1-3.6 0c0-.8.5-1.7 1.8-3.2z'],
  };
</script>

<script lang="ts">
  let { name, size = 18 }: { name: string; size?: number } = $props();
  const paths = $derived(ICONS[name] ?? []);
</script>

{#if paths.length}
  <svg class="menu-icon" style:width={`${size / 16}rem`} style:height={`${size / 16}rem`} viewBox="0 0 24 24" aria-hidden="true" focusable="false">
    {#each paths as d, i (i)}<path {d} />{/each}
  </svg>
{/if}

<style>
  .menu-icon {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
