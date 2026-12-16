<!--
  Reports (spec, "Reports"; Phase 8). Thirteen one-page reports, chosen from a
  list grouped as Readiness, Planning, Household and Complexity. Each opens with what
  needs action, then a trend from the monthly snapshots, then the detail. Each
  can be printed (the Windows print dialog) or saved as PDF or CSV, only when
  asked. Household strengths, from skills, hobbies and profile tags, follow.
-->
<script lang="ts">
  import WhereThisSits from '../components/WhereThisSits.svelte';
  import { api, errorText, type Report, type ReportInfo, type SkillLibrary, type Strengths } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { printHtml } from '../print';
  import ReportView from '../components/ReportView.svelte';
  import FavoriteStar from '../components/FavoriteStar.svelte';
  import StewardPanel from '../components/StewardPanel.svelte';
  import { pending } from '../stores/nav.svelte';

  let list = $state<ReportInfo[]>([]);
  // Arriving from a link (e.g. the Social Map → Welcome and Orientation): open that report.
  let chosen = $state(pending.report ?? 'readiness');
  pending.report = null;
  let report = $state<Report | null>(null);
  let loadError = $state('');
  let msg = $state('');
  api.reportsList().then((l) => (list = l)).catch((e) => (loadError = errorText(e)));
  // Favorites (batch G): starred in the menu or on the report itself; listed first.
  let favs = $state<string[]>([]);
  api.reportFavorites().then((f) => (favs = f)).catch(() => {});
  async function star(r: { key: string; title: string }) {
    const on = !favs.includes(r.key);
    try {
      favs = await api.setReportFavorite(r.key, on);
      announce(on ? `${r.title} added to favorites.` : `${r.title} removed from favorites.`);
    } catch (e) {
      msg = errorText(e);
    }
  }
  const favItems = $derived(favs.map((k) => list.find((r) => r.key === k)).filter((r): r is ReportInfo => !!r));
  $effect(() => {
    const key = chosen;
    report = null;
    api.report(key).then((r) => {
      if (chosen === key) report = r;
    }).catch((e) => (loadError = errorText(e)));
  });
  // The sidebar's order (author, 2026-12-03): Parameters, then Assessment, then Planning.
  const groups = $derived(['Household', 'Village', 'Readiness', 'Complexity', 'Planning', 'Stewardship', 'Game theory', 'Principles'].map((g) => ({ g, items: list.filter((r) => r.group === g) })));

  /** After a count, a settling or a close: the report again, with the new figures. */
  function reloadReport() {
    const key = chosen;
    api.report(key).then((r) => {
      if (chosen === key) report = r;
    }).catch((e) => (loadError = errorText(e)));
  }
  function pick(r: ReportInfo) {
    chosen = r.key;
    msg = '';
    queueMicrotask(() => document.getElementById(`rp-${r.key}-h`)?.focus());
  }
  async function print() {
    msg = '';
    try {
      await printHtml(await api.reportsHtml([chosen]));
    } catch (e) {
      msg = errorText(e);
    }
  }
  /** The four reports kept in the grid-down binder, on their own. */
  async function printBinder() {
    msg = '';
    try {
      await printHtml(await api.reportsHtml(list.filter((r) => r.binder).map((r) => r.key)));
    } catch (e) {
      msg = errorText(e);
    }
  }
  async function save(format: 'pdf' | 'csv') {
    if (!report) return;
    msg = '';
    const name = `adjuvandum-${report.key}-${report.madeOn}.${format}`;
    try {
      const path = await api.chooseReportPath(name, format);
      if (!path) return;
      await api.exportReport(report.key, path, format);
      msg = `Saved ${report.title} as ${format.toUpperCase()}: ${path}`;
      announce(msg);
    } catch (e) {
      msg = errorText(e);
    }
  }

  let st = $state<Strengths | null>(null);
  let lib = $state<SkillLibrary | null>(null);
  Promise.all([api.strengths(), api.skillLibrary()]).then(([a, b]) => {
    st = a;
    lib = b;
  }).catch((e) => (loadError = errorText(e)));
  const TAG_FIELD: Record<string, string> = { allergies: 'Allergies', diet: 'Diet restrictions', medical: 'Medical' };
  /** A person's ways of thinking, strongest first. */
  const ways = (t: Record<string, number>) =>
    Object.entries(t).sort((a, b) => b[1] - a[1]).map(([k]) => lib?.thinking[k] ?? k).join(', ');
</script>

<h1 id="screen-title" tabindex="-1">Reports</h1>
<WhereThisSits here="reports" />
<p class="hint">Each report opens with what needs action; the full detail follows. Print it, or save it as PDF or CSV. Nothing is saved outside the app unless you ask.</p>

{#if loadError}<p class="error" role="alert">{loadError}</p>{/if}

<nav class="card picker" aria-label="Choose a report">
  {#snippet entry(r: ReportInfo)}
    <li>
      <button type="button" class="open" class:on={r.key === chosen} aria-pressed={r.key === chosen} onclick={() => pick(r)} title={r.shows}>{r.title}</button>
      <FavoriteStar name={r.title} on={favs.includes(r.key)} toggle={() => star(r)} />
    </li>
  {/snippet}
  <div class="favs">
    <h2 class="group" id="rp-favs-h">Favorites</h2>
    {#if favItems.length}
      <ul aria-labelledby="rp-favs-h">{#each favItems as r (r.key)}{@render entry(r)}{/each}</ul>
    {:else}
      <p class="hint">Star a report to keep it here, at the top.</p>
    {/if}
  </div>
  {#each groups as { g, items } (g)}
    <div>
      <h2 class="group">{g}</h2>
      <ul>
        {#each items as r (r.key)}{@render entry(r)}{/each}
      </ul>
    </div>
  {/each}
</nav>

<section class="card" aria-label="The chosen report">
  <div class="row actions">
    <button type="button" onclick={print} disabled={!report}>Print</button>
    <button type="button" onclick={() => save('pdf')} disabled={!report}>Save as PDF</button>
    <button type="button" onclick={() => save('csv')} disabled={!report}>Save as CSV</button>
    <button type="button" onclick={printBinder} disabled={!list.length}>Print the binder's four reports</button>
  </div>
  <p class="hint">The binder's four (Readiness dashboard, Inventory by location, Medicines and medical safety, Emergency plans and drills) also print at the front of the whole binder, from the Library.</p>
  {#if msg}<p role="status">{msg}</p>{/if}
  {#if report}<ReportView {report} favorite={{ on: favs.includes(report.key), toggle: () => star(report!) }} />{:else}<p role="status">Loading…</p>{/if}
  {#if report && (report.key === 's_reconcile' || report.key === 's_report')}
    {#key report.key}<StewardPanel which={report.key} onchanged={reloadReport} />{/key}
  {/if}
</section>

<section class="card" aria-labelledby="strengths-h">
  <h2 id="strengths-h">Household strengths</h2>
  <p class="hint">From each person's skills (Practiced or better) and hobbies, mapped through the skills library (a draft). Ways of thinking are a lens for strengths, not a score.</p>
  {#if !st || !lib}
    {#if !loadError}<p role="status">Loading…</p>{/if}
  {:else}
    {#if st.people.length === 0}
      <p class="hint">Add skills or hobbies to household profiles to see strengths.</p>
    {:else}
      <table class="data">
        <caption class="sr-only">Capacities the household brings, and who brings each</caption>
        <thead><tr><th scope="col">Capacity</th><th scope="col">Who</th></tr></thead>
        <tbody>
          {#each Object.entries(st.capacities) as [k, who] (k)}
            <tr><th scope="row">{lib.capacities[k] ?? k}</th><td>{who.join(', ')}</td></tr>
          {/each}
        </tbody>
      </table>
      {#if st.missing.length}
        <p><strong>Nobody brings yet:</strong> {st.missing.map((k) => lib!.capacities[k] ?? k).join(', ')}.</p>
      {/if}
      <h3>Ways of thinking</h3>
      <ul>{#each st.people as p (p.person)}<li><strong>{p.person}:</strong> {ways(p.thinking)}</li>{/each}</ul>
      {#if st.unmapped.length}
        <p class="hint">Not in the library yet, so not mapped: {st.unmapped.join(', ')}.</p>
      {/if}
    {/if}
    {#if Object.keys(st.tags).length}
      <h3>Allergies, diets and medical needs</h3>
      {#each Object.entries(st.tags) as [field, m] (field)}
        <p><strong>{TAG_FIELD[field] ?? field}:</strong> {Object.entries(m).map(([t, who]) => `${t} (${who.join(', ')})`).join('; ')}</p>
      {/each}
    {/if}
  {/if}
</section>

<style>
  .picker {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(15rem, 100%), 1fr));
    gap: 0.5rem 1.5rem;
  }
  .group {
    font-size: 1rem;
    margin: 0 0 0.3rem;
  }
  .picker ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .picker li {
    margin: 0.2rem 0;
    display: flex;
    gap: 0.25rem;
    align-items: stretch;
  }
  .picker button.open {
    flex: 1;
    text-align: left;
  }
  .favs {
    grid-column: 1 / -1;
  }
  .favs ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0 1.5rem;
  }
  .picker button.on {
    border: 2px solid var(--accent);
    font-weight: 700;
  }
  .actions {
    gap: 0.5rem;
  }
  @media (forced-colors: active) {
    .picker button.on {
      border-color: Highlight;
    }
  }
</style>
