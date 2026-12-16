<!--
  The second window (audit A1, author 2026-12-11). The main window keeps the screen's own lists, figures and
  edits; this window holds an action that makes something elsewhere, so the screen behind it stays where it
  was. One at a time and movable, like the Table's window: a new request from the main window replaces it.

    Make it a goal        → the goal, its date and notes → Make the goal → Open Goals in the main window
    Add to shopping trip  → what to get, and how much   → Add to the trip → Open the shopping trip
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, errorText, today, type AsideRequest } from '../api';
  import { fmt } from '../entry';

  let req = $state<AsideRequest | null>(null);
  let loaded = $state(false);
  let err = $state('');
  let done = $state('');
  let heading = $state<HTMLHeadingElement | null>(null);

  // Make it a goal
  let gTitle = $state('');
  let gDate = $state('');
  let gNotes = $state('');
  // Add to shopping trip
  let picks = $state<{ on: boolean; amount: string | number | null }[]>([]);

  async function read() {
    err = done = '';
    try {
      req = await api.asideRequest();
    } catch (e) {
      err = errorText(e);
    }
    loaded = true;
    if (req?.kind === 'goal') {
      const due = new Date();
      due.setDate(due.getDate() + 90);
      gTitle = req.goal.title;
      gDate = today(due);
      gNotes = req.goal.notes;
    } else if (req?.kind === 'shop') {
      picks = req.items.map((i) => ({ on: true, amount: i.amount !== null ? String(Math.ceil(i.amount * 100) / 100) : '' }));
    }
    document.title = req?.title ?? 'Adjuvandum';
    await tick();
    heading?.focus();
  }

  onMount(() => {
    read();
    const off = api.onAsideRequest(read);
    return () => void off.then((f) => f());
  });

  async function makeGoal(e: SubmitEvent) {
    e.preventDefault();
    if (req?.kind !== 'goal') return;
    err = '';
    if (!gTitle.trim()) return void (err = 'Name the goal.');
    try {
      await api.saveGoal(null, {
        title: gTitle.trim(),
        targetDate: gDate || today(),
        resources: [],
        maslowTier: req.goal.maslowTier ?? 1,
        lifeline: req.goal.lifeline ?? null,
        personIds: [],
        notes: gNotes.trim() || null,
      });
      done = `Goal made: ${gTitle.trim()}, by ${gDate}. It is on Goals.`;
    } catch (e2) {
      err = errorText(e2);
    }
  }

  async function addToTrip(e: SubmitEvent) {
    e.preventDefault();
    if (req?.kind !== 'shop') return;
    err = '';
    const chosen = req.items.map((it, i) => ({ it, p: picks[i] })).filter((x) => x.p.on);
    if (!chosen.length) return void (err = 'Tick at least one thing to get.');
    try {
      for (const { it, p } of chosen) {
        const raw = String(p.amount ?? '').trim();
        const n = raw === '' ? null : Number(raw);
        if (n !== null && !(n > 0)) return void (err = `How much ${it.name}? A number more than zero, or leave it blank.`);
        await api.shopAdd(it.productId, it.name, n, it.unit, req.why);
      }
      done = `Added to the shopping trip: ${chosen.map((x) => x.it.name).join(', ')}.`;
    } catch (e2) {
      err = errorText(e2);
    }
  }
</script>

<main class="aw">
  {#if !loaded}
    <p role="status">Opening…</p>
  {:else if !req}
    <h1 bind:this={heading} tabindex="-1">Nothing to show</h1>
    <p>Choose an action in the main window, such as Make it a goal on Readiness.</p>
  {:else}
    <h1 bind:this={heading} tabindex="-1">{req.title}</h1>
    <p class="hint">A second window: move it beside the main one. The screen there stays where it was.</p>

    {#if req.kind === 'goal'}
      <form onsubmit={makeGoal} aria-labelledby="aw-goal-h">
        <h2 id="aw-goal-h">Make it a goal</h2>
        <div class="field"><label for="aw-g-title">Goal</label><input id="aw-g-title" type="text" bind:value={gTitle} /></div>
        <div class="field"><label for="aw-g-date">Reach it by</label><input id="aw-g-date" type="date" bind:value={gDate} /></div>
        <div class="field"><label for="aw-g-notes">Notes</label><textarea id="aw-g-notes" rows="3" bind:value={gNotes}></textarea></div>
        <div class="row">
          <button type="submit" class="primary" disabled={!!done}>Make the goal</button>
        </div>
      </form>
      {#if done}
        <p class="success" role="status">{done}</p>
        <div class="row"><button type="button" onclick={() => api.asideGo('goals')}>Open Goals in the main window</button></div>
      {/if}
    {:else if req.kind === 'shop'}
      <form onsubmit={addToTrip} aria-labelledby="aw-shop-h">
        <h2 id="aw-shop-h">Add to shopping trip</h2>
        <p class="hint">{req.why}. Bought on a trip, each comes off by itself; it can also be taken off on the Shopping trip.</p>
        {#if req.items.length === 0}
          <p>Nothing in the inventory serves this yet. Add the item in Inventory first, then add it here.</p>
        {:else}
          <ul class="plain">
            {#each req.items as it, i (it.productId ?? it.name)}
              <li class="pick">
                <label class="check"><input type="checkbox" bind:checked={picks[i].on} /> {it.name}</label>
                <label class="amt">
                  <span>How much ({it.unit || 'each'})</span>
                  <input type="number" min="0" step="any" bind:value={picks[i].amount} aria-label={`How much ${it.name}, in ${it.unit || 'each'}`} placeholder={it.amount !== null ? fmt(it.amount, 2) : ''} />
                </label>
              </li>
            {/each}
          </ul>
          <div class="row"><button type="submit" class="primary" disabled={!!done}>Add to the trip</button></div>
        {/if}
      </form>
      {#if done}
        <p class="success" role="status">{done}</p>
        <div class="row"><button type="button" onclick={() => api.asideGo('shopping')}>Open the shopping trip in the main window</button></div>
      {/if}
    {/if}
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    <p class="row close"><button type="button" onclick={() => api.closeThisWindow()}>Close this window</button></p>
  {/if}
</main>

<style>
  .aw {
    padding: 1rem;
    min-height: 100vh;
    box-sizing: border-box;
    max-width: 44rem;
  }
  .pick {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: end;
    margin-bottom: 0.5rem;
  }
  .amt {
    display: grid;
    gap: 0.15rem;
  }
  .amt input {
    width: 8rem;
  }
  .close {
    margin-top: 1.5rem;
  }
</style>
