<!--
  The Evacuation (bug out) test, on the Bug out screen (bug-out part B): only
  what is in the kits goes, plus the vehicle when driving. For 1, 3, 7 and 30
  days it names what runs out first; it also checks carrying (on foot), the
  kits' combined gaps, and the vehicle's range.
  No dead ends (audit, 2026-12-14): what fails links to Kits, and a failed length can become a goal, as on the
  Hunker-Down Test and Risk.
  Runs kept (audit D2, 2026-12-14): every run is saved, as Hunker-Down runs are; Earlier runs lists them, newest
  first, and opens one as it was. The Bug-Out Test runs report compares them.
-->
<script lang="ts">
  import { api, errorText, today, type Evacuation, type SavedEvac } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, openGoals, openReport } from '../stores/nav.svelte';
  import { fmt } from '../entry';
  import Cue from './Cue.svelte';

  let mode = $state<'foot' | 'vehicle'>('foot');
  let e = $state<Evacuation | null>(null);
  let err = $state('');
  let busy = $state(false);

  let goalMsg = $state('');
  async function makeGoal(x: Evacuation['lengths'][number]) {
    goalMsg = '';
    try {
      const due = new Date();
      due.setDate(due.getDate() + 90);
      const title = `Bug-out kits last ${x.label.toLowerCase()}`;
      await api.saveGoal(null, {
        title, targetDate: today(due), resources: [], maslowTier: 1, personIds: [],
        notes: `From the Bug-Out Test (${mode === 'foot' ? 'on foot' : 'by vehicle'}): ${x.fails.join('; ')}.`,
      });
      goalMsg = `Goal created: ${title}, due in 90 days.`;
      announce(goalMsg);
    } catch (er) {
      err = errorText(er);
    }
  }

  // ----- earlier runs, kept (audit D2)
  let runs = $state<SavedEvac[]>([]);
  /** The kept run on show, when it is not the one just made. */
  let showing = $state<SavedEvac | null>(null);
  const loadRuns = () => api.bugoutRuns().then((r) => (runs = r)).catch(() => {});
  loadRuns();
  const d1 = (n: number | null) => (n == null ? '—' : n >= 30 ? '30+' : fmt(n, 1));
  async function openRun(x: SavedEvac) {
    err = '';
    try {
      e = await api.bugoutRun(x.id);
      mode = x.mode;
      showing = x;
      announce(`The run of ${x.runOn}: ${x.headline}`);
      queueMicrotask(() => document.getElementById('ev-h')?.scrollIntoView({ block: 'start' }));
    } catch (er) {
      err = errorText(er);
    }
  }
  async function removeRun(x: SavedEvac) {
    try {
      await api.bugoutRunDelete(x.id);
      if (showing?.id === x.id) {
        showing = null;
        e = null;
      }
      announce(`Run of ${x.runOn} removed.`);
      await loadRuns();
    } catch (er) {
      err = errorText(er);
    }
  }

  async function run() {
    goalMsg = '';
    busy = true;
    err = '';
    try {
      e = await api.evacuationTest(mode);
      showing = null;
      announce(e.headline);
      await loadRuns();
    } catch (x) {
      err = errorText(x);
    } finally {
      busy = false;
    }
  }
</script>

<section class="card" id="evac-test" aria-labelledby="ev-h">
  <h2 id="ev-h">Test this bug-out</h2>
  <p class="hint">Two answers: leaving right now takes only the kits; with time to get ready, the places ticked for bugging out on Locations go too. The shelter-in-place kit stays home. Water counts 1 gallon a person a day; food counts each person's daily calories.</p>
  <div class="row line">
    <fieldset class="mode">
      <legend>Leaving</legend>
      <label><input type="radio" name="ev-mode" value="foot" bind:group={mode} /> On foot</label>
      <label><input type="radio" name="ev-mode" value="vehicle" bind:group={mode} /> By vehicle (best mpg)</label>
    </fieldset>
    <button type="button" class="primary" onclick={run} disabled={busy}>{busy ? 'Testing…' : 'Run the test'}</button>
  </div>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if e}
    <div class="result" role="region" aria-label="Evacuation test result">
      {#if showing}<p class="hint" role="status">A kept run, as it was on {showing.runOn} ({showing.mode === 'foot' ? 'on foot' : 'by vehicle'}). Run the test for today's answer.</p>{:else}<p class="hint">Kept under Earlier runs, below.</p>{/if}
      <!-- Two answers (audit D1; author, 2026-12-14): leaving right now takes the kits; with time to get ready, the
           other places ticked "bugging out" on Locations go too. -->
      <div class="answers">
        <div class="answer">
          <h3>Leave right now</h3>
          <p class="hint">The kits only.</p>
          <p class="big"><strong>{e.headline}</strong></p>
        </div>
        <div class="answer">
          <h3>Time to get ready</h3>
          <p class="hint">The kits, and {e.ready.places.length ? e.ready.places.join(', ') : 'no other place yet'} (ticked for bugging out). <button type="button" class="linkish" onclick={() => go('locations')}>Locations ›</button></p>
          <p class="big"><strong>{e.ready.headline}</strong></p>
        </div>
      </div>
      <table class="data">
        <caption class="sr-only">How long each thing lasts, leaving right now and with time to get ready</caption>
        <thead><tr><th scope="col">What</th><th scope="col" class="num">Leave right now, days</th><th scope="col" class="num">Time to get ready, days</th></tr></thead>
        <tbody>
          {#each e.ready.lines as l (l.key)}
            {@const now = e.lines.find((x) => x.key === l.key)}
            <tr><th scope="row">{l.name}</th><td class="num">{now?.days == null ? (now ? 'not measured' : '0') : fmt(now.days, 1)}</td><td class="num">{l.days == null ? 'not measured' : fmt(l.days, 1)}</td></tr>
          {/each}
        </tbody>
      </table>
      <table class="data lengths">
        <caption class="sr-only">Each length, leaving right now and with time to get ready</caption>
        <thead><tr><th scope="col">Gone for</th><th scope="col">Leave right now</th><th scope="col">Time to get ready</th></tr></thead>
        <tbody>
          {#each e.lengths as x, i (x.days)}
            {@const y = e.ready.lengths[i]}
            <tr>
              <th scope="row">{x.label}</th>
              <td><Cue status={x.ok ? 'ok' : 'out'} label={x.ok ? 'LASTS' : 'RUNS OUT'} />{x.fails.length ? ` ${x.fails.join('; ')}.` : ''}{#if !x.ok} <button type="button" class="linkish" onclick={() => makeGoal(x)}>Make it a goal</button>{/if}</td>
              <td><Cue status={y.ok ? 'ok' : 'out'} label={y.ok ? 'LASTS' : 'RUNS OUT'} />{y.fails.length ? ` ${y.fails.join('; ')}.` : ''}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if e.mode === 'foot'}
        <p>{#if e.overloaded.length}<Cue status="out" label="OVER" /> Carrying too much: {e.overloaded.join(', ')}. <button type="button" class="linkish" onclick={() => go('kits')}>Lighten the kits on Kits ›</button>{:else}<Cue status="ok" /> Everyone is within their carrying limit.{/if}</p>
      {:else}
        <p>{#if e.vehicle}Vehicle: {e.vehicle}, range {fmt(e.rangeMiles, 0)} miles.{/if}</p>
      {/if}
      {#if e.gaps.length}<p><Cue status="low" label="GAPS" /> No kit has: {e.gaps.join(', ').toLowerCase()}. <button type="button" class="linkish" onclick={() => go('kits')}>Pack it on Kits ›</button></p>{/if}
      {#if goalMsg}<p class="success" role="status">{goalMsg} <button type="button" class="linkish" onclick={() => openGoals('active')}>See Goals › Active goals ›</button></p>{/if}
      <p class="hint">Kits taken: {e.kits.length ? e.kits.join('; ') : 'none'}. {e.people} {e.people === 1 ? 'person' : 'people'}.</p>
      {#each e.notes as n, i (i)}<p class="hint">{n}</p>{/each}
    </div>
  {/if}
</section>

<section class="card" aria-labelledby="ev-runs-h">
  <h2 id="ev-runs-h">Earlier runs</h2>
  {#if runs.length === 0}
    <p>No runs yet. Each run of the test is kept here, so you can see leaving get safer.</p>
  {:else}
    <table class="data">
      <caption class="sr-only">Every kept Bug-Out Test run, newest first</caption>
      <thead><tr><th scope="col">Date</th><th scope="col">Leaving</th><th scope="col" class="num">Right now, days</th><th scope="col">Runs out first</th><th scope="col" class="num">Time to get ready, days</th><th scope="col">Runs out first</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
      <tbody>
        {#each runs as x (x.id)}
          <tr class:current={showing?.id === x.id}>
            <th scope="row">{x.runOn}</th>
            <td>{x.mode === 'foot' ? 'On foot' : 'By vehicle'}</td>
            <td class="num">{d1(x.nowDays)}</td>
            <td>{x.nowFirst ?? '—'}</td>
            <td class="num">{d1(x.readyDays)}</td>
            <td>{x.readyFirst ?? '—'}</td>
            <td>
              <button type="button" onclick={() => openRun(x)} aria-label={`Open the run of ${x.runOn}`}>Open</button>
              <button type="button" class="linkish" onclick={() => removeRun(x)} aria-label={`Remove the run of ${x.runOn}`}>Remove</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="hint">Days are the first thing to run out (30+ means everything lasts the month). <button type="button" class="linkish" onclick={() => openReport('bugout_runs')}>Bug-Out Test runs report ›</button></p>
  {/if}
</section>

<style>
  .mode {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.3rem 0.9rem 0.5rem;
  }
  .mode label {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
    margin-right: 1rem;
    min-height: 2.5rem;
  }
  .line {
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .big {
    font-size: 1.1rem;
  }
  .answers {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr));
    gap: 1rem;
    margin-bottom: 0.75rem;
  }
  .answer {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 0.9rem;
  }
  .answer h3 {
    margin: 0;
  }
  .lengths {
    margin-top: 0.75rem;
  }
  tr.current th,
  tr.current td {
    font-weight: 700;
  }
</style>
