<!--
  One report on screen, from the same template as its PDF, CSV and printout:
  "Needs action" first (spec: exceptions only at the top), with its
  Recommendations beside it (batch R), then the trend, then the detail.

  Each recommendation names where it is done ("Open Inventory") and, when a
  goal fits, offers "Create Goal": a goal due in 90 days whose anti-vision is
  the exception that led to it. Nothing is added unless it is chosen.
  With nothing to act on: "All is well. Maintain current discipline."
-->
<script lang="ts">
  import { api, errorText, today, type Recommendation, type Report } from '../api';
  import { go, openGoals, openGuide, openMeals, screenDef, type ScreenId } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';
  import TrendChart from './TrendChart.svelte';
  import Cue from './Cue.svelte';
  import FavoriteStar from './FavoriteStar.svelte';

  // favorite: the star beside the title (batch G), where the screen offers one.
  let { report, favorite }: { report: Report; favorite?: { on: boolean; toggle: () => void } } = $props();

  const recs = $derived(report.recommendations ?? []);

  // Goals that already exist, by title, so a goal isn't made twice.
  let goalIds = $state<Record<string, string>>({});
  let goalsLoaded = false;
  $effect(() => {
    if (!recs.some((x) => x.goal) || goalsLoaded) return;
    goalsLoaded = true;
    api
      .goals()
      .then((gs) => {
        const m: Record<string, string> = {};
        for (const g of gs) if (g.status === 'active') m[g.title.toLowerCase()] = g.id;
        goalIds = { ...m, ...goalIds };
      })
      .catch(() => {});
  });

  const in90 = () => {
    const d = new Date(`${today()}T12:00:00`);
    d.setDate(d.getDate() + 90);
    return today(d);
  };
  let msg = $state('');
  let err = $state('');
  async function createGoal(x: Recommendation) {
    if (!x.goal) return;
    msg = err = '';
    try {
      const families = await api.suggestFamilies(x.goal).catch(() => []);
      const id = await api.saveGoal(null, {
        title: x.goal,
        kind: x.goalKind,
        maslowTier: x.maslowTier,
        targetDate: in90(),
        resources: [],
        families,
        notes: x.text,
        antiVision: x.because ? `If nothing changes: ${x.because}` : null,
        measure: x.measure ?? null,
        targetAmount: x.targetAmount ?? null,
        targetUnit: x.targetUnit ?? null,
      });
      goalIds = { ...goalIds, [x.goal.toLowerCase()]: id };
      msg = `Goal created: ${x.goal}, due in 90 days.`;
      announce(msg);
    } catch (e) {
      err = errorText(e);
    }
  }
  const goalId = (x: Recommendation) => (x.goal ? goalIds[x.goal.toLowerCase()] : undefined);
  // "meals" is Inventory › Meals, a page inside Inventory rather than a screen of its own.
  const place = (s: string | null) => (s === 'meals' ? 'Meals' : s ? screenDef(s as ScreenId).title : '');
  const goScreen = (s: string) => (s === 'meals' ? openMeals() : go(s as ScreenId));
  type Link = { row: number; col: number; screen: string; guide?: string };
  const cellLink = (r: number, k: number, links: Link[] | undefined) => links?.find((l) => l.row === r && l.col === k) ?? null;
  // A book link opens that book in the Library; any other link opens its screen.
  const follow = (l: Link, cell: string) => (l.guide ? openGuide(l.guide, cell) : goScreen(l.screen));
  const linkLabel = (l: Link, cell: string) => (l.guide ? `${cell} (open the book in the Library)` : `${cell} (open ${place(l.screen)})`);
</script>

<article class="report" aria-labelledby={`rp-${report.key}-h`}>
  <div class="title">
    <h2 id={`rp-${report.key}-h`} tabindex="-1">{report.title}</h2>
    {#if favorite}<FavoriteStar name={report.title} on={favorite.on} toggle={favorite.toggle} />{/if}
  </div>
  <p class="hint">{report.group} · made {report.madeOn}. {report.purpose}</p>
  {#if report.howToRead?.length}
    <details class="how">
      <summary>How to read this</summary>
      <ul>{#each report.howToRead as l, i (i)}<li>{l}</li>{/each}</ul>
    </details>
  {/if}

  <section class="needs" aria-labelledby={`rp-${report.key}-na`}>
    <h3 id={`rp-${report.key}-na`}>Needs action</h3>
    {#if report.exceptions.length === 0 && recs.length === 0}
      <p><Cue status="ok" label="ALL WELL" /> All is well. Maintain current discipline.</p>
    {:else}
      {#if report.exceptions.length}
        <ul>{#each report.exceptions as e, i (i)}<li>{e}</li>{/each}</ul>
      {:else}
        <p>Nothing urgent, but the steps below are still open.</p>
      {/if}
      {#if recs.length}
        <section class="recs" aria-labelledby={`rp-${report.key}-rc`}>
          <h3 id={`rp-${report.key}-rc`}>Recommendations</h3>
          <ol>
            {#each recs as x, i (i)}
              <li>
                <span>{x.text}</span>
                <span class="acts">
                  {#if x.screen}
                    <button type="button" class="linkish" onclick={() => goScreen(x.screen!)} aria-label={`Open ${place(x.screen)}: ${x.text}`}>Open {place(x.screen)}</button>
                  {/if}
                  {#if x.goal}
                    {#if goalId(x)}
                      <span class="hint">A goal already.</span>
                      <button type="button" class="linkish" onclick={() => openGoals(goalId(x)!)} aria-label={`Open the goal: ${x.goal}`}>Open the goal</button>
                    {:else}
                      <button type="button" onclick={() => createGoal(x)} aria-label={`Create Goal: ${x.goal}`}>Create Goal</button>
                    {/if}
                  {/if}
                </span>
              </li>
            {/each}
          </ol>
          {#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
          {#if err}<p class="error" role="alert">{err}</p>{/if}
        </section>
      {/if}
    {/if}
  </section>

  {#if report.trend}<TrendChart trend={report.trend} id={`rp-${report.key}-tr`} />{/if}

  <details open={report.exceptions.length === 0}>
    <summary>Full detail</summary>
    {#each report.sections as s, i (i)}
      <section aria-labelledby={`rp-${report.key}-s${i}`}>
        <h3 id={`rp-${report.key}-s${i}`}>{s.title}</h3>
        {#if s.note}<p class="hint">{s.note}</p>{/if}
        {#if s.lines.length}<ul>{#each s.lines as l, j (j)}<li>{l}</li>{/each}</ul>{/if}
        {#if s.table}
          {@const links = s.table.links}
          <div class="scroll">
            <table class="data">
              <caption class="sr-only">{s.title}</caption>
              <thead><tr>{#each s.table.columns as c, k (k)}<th scope="col" class:num={s.table.numeric[k]}>{c}</th>{/each}</tr></thead>
              <tbody>
                {#each s.table.rows as row, r (r)}
                  <tr>
                    {#each row as cell, k (k)}
                      {@const to = cellLink(r, k, links)}
                      {#if k === 0}<th scope="row">{cell}</th>
                      {:else}<td class:num={s.table.numeric[k]}>{#if to}<button type="button" class="linkish" onclick={() => follow(to, cell)} aria-label={linkLabel(to, cell)}>{cell}</button>{:else}{cell}{/if}</td>{/if}
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {/each}
    {#if report.sources.length}
      <h3>Sources</h3>
      <ol class="sources">{#each report.sources as s, i (i)}<li>{s}</li>{/each}</ol>
    {/if}
  </details>
</article>

<style>
  .title {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .title h2 {
    margin-right: 0;
  }
  .needs {
    padding: 0.5rem 0.9rem;
    border: 2px solid var(--accent);
    border-radius: 0.3rem;
    margin: 0.5rem 0 1rem;
    max-width: 48rem;
  }
  .needs h3 {
    margin-top: 0.2rem;
  }
  .recs {
    border-top: 1px solid var(--divider);
    margin-top: 0.6rem;
    padding-top: 0.2rem;
  }
  .recs li {
    margin: 0.35rem 0;
  }
  .acts {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.3rem 0.8rem;
    align-items: baseline;
    margin-left: 0.5rem;
  }
  details summary {
    cursor: pointer;
    font-weight: 700;
    min-height: 2rem;
  }
  .scroll {
    overflow-x: auto;
  }
  .sources {
    font-size: 0.9rem;
  }
  @media (forced-colors: active) {
    .needs {
      border-color: CanvasText;
    }
  }
</style>
