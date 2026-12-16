<!--
  On the Dashboard (Phase 8; spec, Systems-thinking review): the trap alerts,
  when any apply, and the monthly check-in on what matters but can't be
  counted: morale, health, relationships, and faith or meaning. Each area has
  a note and an optional 1-5 rating; the readiness report shows them beside
  the numbers.
-->
<script lang="ts">
  import { api, errorText, today, type Checkin, type Checkins, type Trap } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';
  import Cue from './Cue.svelte';

  const AREAS: { key: 'morale' | 'health' | 'relationships' | 'faith'; label: string; hint: string }[] = [
    { key: 'morale', label: 'Morale', hint: 'How the household is holding up in spirit.' },
    { key: 'health', label: 'Health', hint: 'Sleep, illness, injuries, strength.' },
    { key: 'relationships', label: 'Relationships', hint: 'Within the family, and with neighbors and parish.' },
    { key: 'faith', label: 'Faith or meaning', hint: 'Prayer, the sacraments, purpose.' },
  ];

  let traps = $state<Trap[]>([]);
  let ck = $state<Checkins | null>(null);
  let form = $state<Checkin | null>(null);
  let err = $state('');
  async function load() {
    try {
      [traps, ck] = await Promise.all([api.trapAlerts(), api.checkins()]);
    } catch (e) {
      err = errorText(e);
    }
  }
  load();
  function start() {
    const m = today().slice(0, 7);
    form = ck?.thisMonth ? { ...ck.thisMonth } : { month: m, morale: null, moraleNote: null, health: null, healthNote: null, relationships: null, relationshipsNote: null, faith: null, faithNote: null };
    err = '';
    queueMicrotask(() => document.getElementById('ck-morale')?.focus());
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    err = '';
    try {
      await api.saveCheckin($state.snapshot(form) as Checkin);
      announce(`Check-in for ${form.month} saved.`);
      form = null;
      await load();
    } catch (x) {
      err = errorText(x);
    }
  }
  const noteKey = (k: string) => `${k}Note` as 'moraleNote';
  const summary = (c: Checkin) =>
    AREAS.map((a) => {
      const v = c[a.key];
      const n = c[noteKey(a.key)];
      return v == null && !n ? null : `${a.label}: ${v != null ? `${v}/5` : ''}${v != null && n ? ', ' : ''}${n ?? ''}`;
    }).filter(Boolean);
</script>

{#if traps.length}
  <section class="card" aria-labelledby="traps-h">
    <h2 id="traps-h">Trap alerts</h2>
    <p class="hint">Patterns in your own records that tend to undo preparedness.</p>
    <ul class="traps">
      {#each traps as t (t.key)}
        <li><Cue status="low" label="TRAP" /> <strong>{t.name}.</strong> {t.text} <span class="hint">{t.remedy}</span></li>
      {/each}
    </ul>
    <button type="button" onclick={() => go('reports')}>See the reports</button>
  </section>
{/if}

<section class="card" aria-labelledby="ck-h">
  <h2 id="ck-h">Monthly check-in</h2>
  <p class="hint">What matters but can't be counted, kept beside the numbers. A note, a rating, or both; leave out what doesn't apply.</p>
  {#if !ck}
    {#if err}<p class="error" role="alert">{err}</p>{:else}<p role="status">Loading…</p>{/if}
  {:else if form}
    <form onsubmit={save} aria-label={`Check-in for ${form.month}`}>
      {#each AREAS as a (a.key)}
        <fieldset class="area">
          <legend>{a.label}</legend>
          <span class="hint">{a.hint}</span>
          <div class="row">
            <div class="field">
              <label for={`ck-${a.key}`}>How it is going (1 poorly, 5 well)</label>
              <select id={`ck-${a.key}`} value={form[a.key] ?? ''} onchange={(e) => form && (form[a.key] = e.currentTarget.value ? Number(e.currentTarget.value) : null)}>
                <option value="">Not rated</option>
                {#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>{n}</option>{/each}
              </select>
            </div>
            <div class="field wide">
              <label for={`ck-${a.key}-n`}>Note</label>
              <input id={`ck-${a.key}-n`} type="text" value={form[noteKey(a.key)] ?? ''} oninput={(e) => form && (form[noteKey(a.key)] = e.currentTarget.value || null)} />
            </div>
          </div>
        </fieldset>
      {/each}
      {#if err}<p class="error" role="alert">{err}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">Save the check-in</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {:else if ck.due}
    <p><Cue status="low" label="DUE" /> This month's check-in isn't done yet.</p>
    <button type="button" class="primary" onclick={start}>Check in for this month</button>
  {:else if ck.thisMonth}
    <p><Cue status="ok" label="DONE" /> Checked in for {ck.thisMonth.month}.</p>
    <ul>{#each summary(ck.thisMonth) as line, i (i)}<li>{line}</li>{/each}</ul>
    <button type="button" onclick={start}>Change this month's check-in</button>
  {/if}
</section>

<style>
  .traps {
    list-style: none;
    padding: 0;
  }
  .traps li {
    margin: 0.4rem 0;
  }
  .area {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0 0 0.6rem;
  }
  .area legend {
    font-weight: 700;
  }
  .wide {
    flex: 1 1 20rem;
  }
  .wide input {
    width: 100%;
  }
</style>
