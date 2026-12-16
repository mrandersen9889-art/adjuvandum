<!--
  The opening digest (spec: Reminder cadence). Made fresh each time the app
  opens: critical items, then warnings, then this week's category, then the
  rest. The top 7 show; the rest are one tap away. After a week or more away,
  critical items come first and everything new is gathered into one
  "while you were away" list.

  Reviews (the weekly category, seasonal reviews, birthdays) can be marked
  done. Conditions such as an expired lot clear when fixed. Anything can be
  snoozed with a short reason: up to 2 weeks, critical items no more than 3
  days. Snoozes stay listed here and in Reports, so scores stay honest.
-->
<script lang="ts">
  import { api, errorText, type Digest, type Reminder } from '../api';
  import { go, openProduct, type ScreenId } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';
  import Cue from './Cue.svelte';

  let d = $state<Digest | null>(null);
  let loadError = $state('');
  let showMore = $state(false);

  async function load(first: boolean) {
    try {
      d = first ? await api.openDigest() : await api.digest();
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load(true);

  const CUE = { critical: 'out', warning: 'low', info: 'info' } as const;
  const WORD = { critical: 'CRITICAL', warning: 'WARNING', info: 'TO DO' } as const;

  const shown = $derived(d ? (showMore ? [...d.top, ...d.more] : d.top) : []);
  /** After time away: which group each item falls in, for headings. */
  const group = (r: Reminder) => (r.tier === 'critical' ? 'Critical' : r.newSinceLast ? 'While you were away' : 'Also due');

  // ----- snooze
  let snoozing = $state<string | null>(null);
  let days = $state(1);
  let reason = $state('');
  let snoozeErr = $state('');
  function startSnooze(r: Reminder) {
    snoozing = r.key;
    days = Math.min(7, r.maxSnoozeDays);
    reason = '';
    snoozeErr = '';
    queueMicrotask(() => document.getElementById('snooze-reason')?.focus());
  }
  async function saveSnooze(e: SubmitEvent, r: Reminder) {
    e.preventDefault();
    snoozeErr = '';
    try {
      const until = await api.snoozeReminder(r.key, Number(days), reason);
      announce(`Snoozed until ${until}: ${r.title}.`);
      snoozing = null;
      await load(false);
      queueMicrotask(() => document.getElementById('digest-h')?.focus());
    } catch (err) {
      snoozeErr = errorText(err);
    }
  }

  async function done(r: Reminder) {
    try {
      await api.reminderDone(r.key);
      announce(`Done: ${r.title}.`);
      await load(false);
      queueMicrotask(() => document.getElementById('digest-h')?.focus());
    } catch (err) {
      loadError = errorText(err);
    }
  }

  function open(r: Reminder) {
    if (r.productId) openProduct(r.productId);
    else go(r.screen as ScreenId);
  }
</script>

<section class="card digest" aria-labelledby="digest-h">
  <h2 id="digest-h" tabindex="-1">{d?.catchUp ? `While you were away (${d.awayDays} days)` : 'Today'}</h2>
  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if !d}
    <p role="status">Loading…</p>
  {:else}
    <p class="hint">
      {#if d.rotation.owed > 0}This week's category: <strong>{d.rotation.code}. {d.rotation.name}</strong>.{:else}This week's category review is done; the next opens {d.rotation.nextOn}.{/if}
    </p>
    {#if shown.length === 0}
      <p>Nothing needs attention today.</p>
    {:else}
      <ol class="reminders">
        {#each shown as r, i (r.key)}
          {#if d.catchUp && (i === 0 || group(shown[i - 1]) !== group(r))}
            <li class="group">{group(r)}</li>
          {/if}
          <li class="reminder">
            <Cue status={CUE[r.tier]} label={WORD[r.tier]} />
            <div>
              <strong>{r.title}</strong>
              <p class="hint">{r.detail}</p>
              {#if r.checklist.length}
                <ul class="checklist">{#each r.checklist as c (c)}<li>{c}</li>{/each}</ul>
              {/if}
              <div class="row">
                <button type="button" onclick={() => open(r)} aria-label={`Open: ${r.title}`}>Open</button>
                {#if r.canDone}<button type="button" onclick={() => done(r)} aria-label={`Mark done: ${r.title}`}>Mark done</button>{/if}
                <button type="button" onclick={() => (snoozing === r.key ? (snoozing = null) : startSnooze(r))} aria-expanded={snoozing === r.key}
                  aria-label={`Snooze: ${r.title}`}>Snooze</button>
              </div>
              {#if snoozing === r.key}
                <form class="snooze" onsubmit={(e) => saveSnooze(e, r)} aria-label={`Snooze ${r.title}`}>
                  <div class="field">
                    <label for="snooze-days">For how long</label>
                    <select id="snooze-days" bind:value={days}>
                      {#each Array.from({ length: r.maxSnoozeDays }, (_, k) => k + 1) as n (n)}<option value={n}>{n} day{n === 1 ? '' : 's'}</option>{/each}
                    </select>
                  </div>
                  <div class="field">
                    <label for="snooze-reason">Why (a few words)</label>
                    <input id="snooze-reason" type="text" bind:value={reason} aria-describedby="snooze-h" />
                  </div>
                  <p class="hint" id="snooze-h">
                    {r.tier === 'critical' ? 'Critical items can wait no more than 3 days.' : 'Up to 2 weeks.'} Every snooze is kept and shown in Reports.
                  </p>
                  {#if snoozeErr}<p class="error" role="alert">{snoozeErr}</p>{/if}
                  <div class="row">
                    <button type="submit" class="primary">Snooze</button>
                    <button type="button" onclick={() => (snoozing = null)}>Cancel</button>
                  </div>
                </form>
              {/if}
            </div>
          </li>
        {/each}
      </ol>
      {#if d.more.length}
        <button type="button" onclick={() => (showMore = !showMore)} aria-expanded={showMore}>
          {showMore ? 'Show the top 7 only' : `Show ${d.more.length} more`}
        </button>
      {/if}
    {/if}
    {#if d.snoozed.length}
      <details class="snoozed">
        <summary>Snoozed ({d.snoozed.length})</summary>
        <ul>
          {#each d.snoozed as s (s.key)}
            <li>{s.title}: until {s.until} ({s.reason}){s.times > 1 ? ` · snoozed ${s.times} times` : ''}</li>
          {/each}
        </ul>
      </details>
    {/if}
  {/if}
</section>

<style>
  .reminders {
    list-style: none;
    padding: 0;
    margin: 0 0 0.75rem;
  }
  .reminder {
    display: grid;
    grid-template-columns: minmax(0, min(9rem, 35%)) minmax(0, 1fr);
    gap: 0.75rem;
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .reminder .hint {
    margin: 0.15rem 0 0.3rem;
  }
  .group {
    font-weight: 700;
    color: var(--text-muted);
    margin-top: 0.75rem;
    text-transform: uppercase;
    font-size: 0.85rem;
    letter-spacing: 0.04em;
  }
  .checklist {
    margin: 0.2rem 0 0.5rem;
    padding-left: 1.25rem;
  }
  .snooze {
    margin-top: 0.5rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .snooze .field {
    margin-bottom: 0.5rem;
  }
  .snoozed {
    margin-top: 0.75rem;
  }
</style>
