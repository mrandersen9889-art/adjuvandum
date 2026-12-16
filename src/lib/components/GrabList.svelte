<!--
  The grab list, on the Bug out screen (bug-out part B). Whole kits and items
  marked "Grab when leaving", sorted by time to leave:
    Grab first (the 5 P's) · Then (secondary items) · If time allows
  each with who grabs or carries it, plus the household's own time target for
  each tier, set against the last evacuation drill. Sorting is saved once.
-->
<script lang="ts">
  import { api, errorText, stamp, type GrabList, type GrabTier } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { weightText } from '../units';
  import Cue from './Cue.svelte';
  import type { Snippet } from 'svelte';

  // afterFirst: shown right after the first tier (Bug out puts the hand check of documents and
  // cash there, author 2026-12-03: the grab order first, the papers right after the first grab).
  let { people, afterFirst }: { people: { id: string; name: string }[]; afterFirst?: Snippet } = $props();

  let g = $state<GrabList | null>(null);
  let err = $state('');
  let msg = $state('');
  let draft = $state<Record<string, { tier: GrabTier | null; whoId: string | null }>>({});
  let targets = $state<{ first: number | null; then: number | null; ifTime: number | null }>({ first: null, then: null, ifTime: null });

  async function load() {
    try {
      g = await api.grabList();
      draft = Object.fromEntries(g.rows.map((r) => [`${r.kind}:${r.id}`, { tier: r.tier, whoId: r.whoId }]));
      targets = { ...g.targets };
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const keyOf = (r: { kind: string; id: string }) => `${r.kind}:${r.id}`;
  const SECTIONS = $derived<[GrabTier | null, string, string][]>([...(g?.tiers ?? []), [null, 'Not sorted yet', 'Choose a tier for each.']]);
  const inTier = (t: GrabTier | null) => (g?.rows ?? []).filter((r) => (r.tier ?? null) === t);
  const tierWeight = (t: GrabTier | null) => inTier(t).reduce((s, r) => s + (r.weightG ?? 0), 0);
  const dirty = $derived(
    !!g && (g.rows.some((r) => draft[keyOf(r)] && (draft[keyOf(r)].tier !== r.tier || draft[keyOf(r)].whoId !== r.whoId)) ||
      targets.first !== g.targets.first || targets.then !== g.targets.then || targets.ifTime !== g.targets.ifTime),
  );

  async function save(e: Event) {
    e.preventDefault();
    if (!g) return;
    err = '';
    const num = (v: number | null) => (v == null || (v as unknown) === '' ? null : Number(v));
    try {
      await api.sortGrab(
        g.rows.map((r) => ({ kind: r.kind, id: r.id, tier: draft[keyOf(r)].tier || null, whoId: draft[keyOf(r)].whoId || null })),
        { first: num(targets.first), then: num(targets.then), ifTime: num(targets.ifTime) },
      );
      await load();
      msg = 'Grab list saved.';
      announce(msg);
    } catch (e2) {
      err = errorText(e2);
    }
  }
  const targetKey = (t: GrabTier) => (t === 'if_time' ? 'ifTime' : t) as 'first' | 'then' | 'ifTime';
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if g}
  <form onsubmit={save} aria-label="The grab list">
    {#if g.rows.length === 0}
      <p class="hint">Nothing to take yet. Make kits under <strong>Kits</strong>, and mark items <strong>Grab when leaving</strong> on their page in Inventory.</p>
    {/if}
    {#each SECTIONS as [t, label, hint], si (label)}
      {@const rows = inTier(t)}
      {#if t !== null || rows.length}
        <section class="card tier" class:unsorted={t === null} aria-labelledby={`tier-${t ?? 'none'}`}>
          <div class="head">
            <h2 id={`tier-${t ?? 'none'}`}>{label}</h2>
            {#if t}
              <div class="field target">
                <label for={`tg-${t}`}>Out the door in (minutes)</label>
                <input id={`tg-${t}`} type="number" min="0" step="any" bind:value={targets[targetKey(t)]} />
              </div>
            {/if}
          </div>
          <p class="hint">{hint}{rows.length ? ` ${rows.length} to take, ${weightText(tierWeight(t))}.` : ''}</p>
          {#if rows.length}
            <table class="data">
              <caption class="sr-only">{label}</caption>
              <thead><tr><th scope="col">What</th><th scope="col">Where</th><th scope="col" class="num">Weight</th><th scope="col">Tier</th><th scope="col">Who grabs or carries it</th></tr></thead>
              <tbody>
                {#each rows as r (keyOf(r))}
                  <tr>
                    <th scope="row">{r.name}{#if r.kind === 'kit'} <span class="hint">(kit, {r.contents} item{r.contents === 1 ? '' : 's'})</span>{/if}</th>
                    <td>{r.place ?? '—'}</td>
                    <td class="num">{r.weightG == null ? 'no weight' : weightText(r.weightG)}</td>
                    <td>
                      <select aria-label={`Tier for ${r.name}`} bind:value={draft[keyOf(r)].tier}>
                        <option value={null}>Not sorted</option>
                        {#each g.tiers as [k, l] (k)}<option value={k}>{l}</option>{/each}
                      </select>
                    </td>
                    <td>
                      <select aria-label={`Who grabs ${r.name}`} bind:value={draft[keyOf(r)].whoId}>
                        <option value={null}>Nobody yet</option>
                        {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
                      </select>
                      {#if !r.whoId}<Cue status="low" label="NO ONE" />{/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </section>
      {/if}
      {#if si === 0 && afterFirst}{@render afterFirst()}{/if}
    {/each}
    <p class="hint">
      {#if g.lastDrill}Last evacuation drill: {g.lastDrill.name}, {stamp(g.lastDrill.doneAt)}{g.lastDrill.minutes != null ? `, ${g.lastDrill.minutes} minutes` : ''}.{:else}No evacuation drill logged yet: a drill shows how long leaving really takes.{/if}
      The time targets are your own; no agency gives minutes for each tier.
    </p>
    {#if msg && !dirty}<p class="success" role="status">{msg}</p>{/if}
    <button type="submit" class:primary={dirty}>Save the grab list</button>
  </form>
{/if}

<style>
  .tier .head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: flex-end;
    gap: 0.5rem 1.5rem;
  }
  .tier h2 {
    margin: 0;
  }
  .target input {
    width: 6rem;
  }
  .unsorted {
    border-color: var(--accent);
  }
</style>
