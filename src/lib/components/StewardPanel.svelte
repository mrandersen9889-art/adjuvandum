<!--
  Reports › Stewardship, the actions (author, 2026-11-30; docs/proposals/stewards-ledger.md §9).
  Under Reconciliation: start a count (a place, or the quick check of the vital things), enter what is on
  the shelf, give each difference a reason (the likely ones are offered), post it with both heads; settle
  differences left open. Under the Steward's report: monthly or quarterly, and close the period together.
-->
<script lang="ts">
  import { api, errorText, type CommunityView, type LocationRow, type StewardState } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from './ApprovalBox.svelte';

  let { which, onchanged }: { which: 's_reconcile' | 's_report'; onchanged: () => void } = $props();

  let s = $state<StewardState | null>(null);
  let comm = $state<CommunityView | null>(null);
  let places = $state<LocationRow[]>([]);
  let err = $state('');
  let agreed = $state<string[]>([]);
  async function load() {
    try {
      s = await api.stewardState();
    } catch (e) {
      err = errorText(e);
    }
  }
  load();
  api.community().then((c) => (comm = c)).catch(() => {});
  api.locations().then((l) => (places = l.filter((x) => !x.path.startsWith('Just received')))).catch(() => {});

  async function run(f: () => Promise<unknown>, done: string) {
    err = '';
    try {
      await f();
      announce(done);
      await load();
      onchanged();
      return true;
    } catch (e) {
      err = errorText(e);
      return false;
    }
  }

  // ----- counting -----
  let where = $state('');
  let vital = $state(false);
  const differs = (counted: number | null, expected: number) => counted != null && Math.abs(counted - expected) > 1e-9;
  const reasonWords = (k: string) => s?.reasons.find((r) => r[0] === k)?.[1] ?? k;
  let settleReason = $state<Record<string, string>>({});
  let note = $state('');
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if s && which === 's_reconcile'}
  <section class="card" aria-labelledby="sp-count">
    <h2 id="sp-count">Count</h2>
    {#if !s.openCount}
      <p class="hint">
        Count one place at a time: the sheet shows what is there, not how many the records say, so the count is honest. {s.emergency
          ? 'An emergency is declared: the quick check of the vital things (water, food, medicine, fuel, batteries) takes two minutes, and one head may post it.'
          : ''}
      </p>
      <div class="row">
        <label class="field">
          <span>Place</span>
          <select bind:value={where} disabled={vital}>
            <option value="">Every place</option>
            {#each places as p (p.id)}<option value={p.id}>{p.path}</option>{/each}
          </select>
        </label>
        <label class="check"><input type="checkbox" bind:checked={vital} /> Quick check: the vital things only</label>
        <button type="button" class="primary" onclick={() => run(() => api.stewardStartCount(vital ? null : where || null, vital), 'Count started.')}>Start a count</button>
      </div>
    {:else}
      {@const c = s.openCount}
      <p>Counting <strong>{c.place}</strong>, started {c.startedOn}. Enter what is there now; where it differs, choose why.</p>
      <table>
        <caption class="sr-only">Count sheet</caption>
        <thead><tr><th scope="col">Item</th><th scope="col">Place</th><th scope="col">On the shelf</th><th scope="col">Records say</th><th scope="col">Why it differs</th></tr></thead>
        <tbody>
          {#each c.lines as l (l.id)}
            <tr class:diff={differs(l.counted, l.expected)}>
              <td>{l.name}</td>
              <td>{l.place ?? '—'}</td>
              <td>
                <input type="number" min="0" step="any" aria-label={`${l.name}: on the shelf (${l.unit})`} value={l.counted ?? ''}
                  onchange={(e) => run(() => api.stewardSetCounted(l.id, e.currentTarget.value === '' ? null : Number(e.currentTarget.value), l.reason), `${l.name} counted.`)} />
                {l.unit}
              </td>
              <td class="num">{l.counted == null ? '…' : l.expected}</td>
              <td>
                {#if differs(l.counted, l.expected)}
                  <select aria-label={`${l.name}: why it differs`} value={l.reason ?? ''} onchange={(e) => run(() => api.stewardSetCounted(l.id, l.counted, e.currentTarget.value || null), 'Reason chosen.')}>
                    <option value="">Choose…</option>
                    {#each s.reasons as [k, w] (k)}<option value={k}>{w}</option>{/each}
                  </select>
                  {#if l.likely.length}<ul class="likely" aria-label={`${l.name}: likely reasons`}>{#each l.likely as w (w)}<li>{w}</li>{/each}</ul>{/if}
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if c.lines.length === 0}<p>Nothing is recorded at this place.</p>{/if}
      <p class="hint">"Records say" appears once a line is counted. Posting makes the records match the shelf, with each reason; "Leave open" and "Moved" change nothing and wait here.</p>
      <ApprovalBox id="sp-count-ok" deciders={comm?.deciders ?? null} problem={comm?.decidersProblem ?? null} bind:agreed />
      <button type="button" class="primary" onclick={() => run(() => api.stewardPostCount(c.id, agreed), 'Count posted: the records match the shelf.')}>Post the count</button>
      <button type="button" onclick={() => run(() => api.stewardCancelCount(c.id), 'Count cancelled.')}>Cancel the count</button>
    {/if}
  </section>
  {#if s.openDifferences.length}
    <section class="card" aria-labelledby="sp-open">
      <h2 id="sp-open">Settle what is still open</h2>
      <ul class="open">
        {#each s.openDifferences as d (d.lineId)}
          <li>
            <strong>{d.name}</strong> {d.place ? `(${d.place})` : ''}: {d.difference > 0 ? '+' : ''}{d.difference}, counted {d.countedOn}{d.reason === 'moved' ? ', moved' : ''}.
            <select aria-label={`${d.name}: what happened`} bind:value={settleReason[d.lineId]}>
              <option value="">What happened…</option>
              {#each s.reasons.filter(([k]) => k !== 'open' && k !== 'moved') as [k, w] (k)}<option value={k}>{w}</option>{/each}
            </select>
            <button type="button" disabled={!settleReason[d.lineId]} onclick={() => run(() => api.stewardSettle(d.lineId, settleReason[d.lineId], agreed), `${d.name} settled: ${reasonWords(settleReason[d.lineId])}.`)}>Settle</button>
          </li>
        {/each}
      </ul>
      {#if !s.openCount}<ApprovalBox id="sp-settle-ok" deciders={comm?.deciders ?? null} problem={comm?.decidersProblem ?? null} bind:agreed />{/if}
    </section>
  {/if}
{/if}

{#if s && which === 's_report'}
  <section class="card" aria-labelledby="sp-close">
    <h2 id="sp-close">Close the period</h2>
    <label class="field">
      <span>Keep the books</span>
      <select value={s.periodKind} onchange={(e) => run(() => api.stewardSetPeriod(e.currentTarget.value as 'monthly' | 'quarterly'), 'Period changed.')}>
        <option value="monthly">Monthly</option>
        <option value="quarterly">Quarterly</option>
      </select>
    </label>
    {#if s.emergency}
      <p class="warn" role="status">An emergency is declared: the close waits until it is over. The statements keep themselves meanwhile.</p>
    {:else}
      <p>Next to close: <strong>{s.nextFrom} to {s.nextTo}</strong>. Both heads close it together, having read the statements above.</p>
      {#if s.openDifferences.length}<p class="hint">{s.openDifferences.length} count difference{s.openDifferences.length === 1 ? ' is' : 's are'} still open: they will be listed in the closed period and carried forward.</p>{/if}
      <label class="field"><span>In your own words: what went well, what to change (optional)</span><textarea rows="3" bind:value={note}></textarea></label>
      <ApprovalBox id="sp-close-ok" deciders={comm?.deciders ?? null} problem={comm?.decidersProblem ?? null} bind:agreed />
      <button type="button" class="primary" onclick={() => run(() => api.stewardClose(agreed, note || null), 'Period closed.').then((ok) => ok && (note = ''))}>Close {s.nextFrom} to {s.nextTo}</button>
    {/if}
  </section>
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
  }
  .field {
    display: flex;
    flex-direction: column;
    max-width: 28rem;
    margin: 0.3rem 0;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 0.3rem 0.4rem;
    border-bottom: 1px solid var(--divider);
    vertical-align: top;
  }
  td input {
    width: 6rem;
  }
  tr.diff td {
    font-weight: 600;
  }
  .likely {
    font-weight: 400;
    font-size: 0.9rem;
    margin: 0.2rem 0 0;
    padding-left: 1.1rem;
  }
  .num {
    text-align: right;
  }
  .open {
    list-style: none;
    padding: 0;
  }
  .open li {
    margin: 0.4rem 0;
  }
</style>
