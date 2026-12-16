<!--
  Settings › Newer public data (Phase 10). The household presses Check for newer data,
  only while connected; nothing checks on its own. USDA foods are checked here; radio
  stations are refreshed from Inventory › Radio, whose note reports what changed.
  If a source changed its layout, the old data stays and the report says so.
-->
<script lang="ts">
  import { api, errorText, today, type DataUpdates } from '../api';
  import { announce } from '../stores/announce.svelte';

  let st = $state<DataUpdates | null>(null);
  let busy = $state(false);
  let err = $state('');
  api.dataUpdatesState().then((s) => (st = s)).catch(() => {});

  const r = $derived(st?.lastReport ?? null);
  const kcal = (n: number | null) => (n == null ? 'not measured' : `${Math.round(n)} kcal`);
  const STATUS: Record<string, string> = {
    updated: 'Updated',
    up_to_date: 'Already up to date',
    partly: 'Partly updated, old data kept for the rest',
    format_changed: 'Not used: incomplete or changed layout; old data kept',
    failed: 'Could not connect; old data kept',
  };
  // "vitamin_b12_ug" -> "vitamin b12"
  const nutrient = (k: string) => k.replace(/_(g|mg|ug)$/, '').replace(/_/g, ' ');

  async function check() {
    err = '';
    busy = true;
    try {
      st = await api.checkNewerData(today());
      if (st.lastReport) announce(st.lastReport.message);
    } catch (e) {
      err = errorText(e);
      // A failed try is in the history too.
      api.dataUpdatesState().then((s) => (st = s)).catch(() => {});
    } finally {
      busy = false;
    }
  }
</script>

<section class="card" aria-labelledby="du-h">
  <h2 id="du-h">Newer public data</h2>
  <p class="hint">
    Adjuvandum works offline. Every few months, while this computer is connected, press <strong>Check for newer data</strong>
    to see whether USDA has released newer food values (about 4 MB). Nothing is downloaded unless you press it. Values
    you typed from labels are never changed; only estimates from USDA reference foods can move.
  </p>
  {#if st}
    <dl class="facts">
      <dt>USDA foods in use</dt>
      <dd>Foundation Foods {st.usdaInUse}{st.usdaInUse === st.usdaBuiltIn ? ' (built in)' : ' (downloaded)'}</dd>
      {#if st.usdaWaiting}
        <dt>Ready for next start</dt>
        <dd>Foundation Foods {st.usdaWaiting}: close and reopen Adjuvandum to use it.</dd>
      {/if}
      <dt>Last checked</dt>
      <dd>{st.lastChecked ?? 'Never'}</dd>
      <dt>Radio stations</dt>
      <dd>
        {st.radioDownloadedOn ? `Downloaded ${st.radioDownloadedOn}` : 'Not downloaded yet'}.
        Refresh them in Inventory › Radio; its note says what changed.
      </dd>
    </dl>
  {/if}
  <div class="row">
    <button type="button" onclick={check} disabled={busy} aria-busy={busy}>{busy ? 'Checking…' : 'Check for newer data'}</button>
  </div>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if r}
    <div class="report" class:success={r.status === 'updated'} role="status">
      <p>{#if r.status === 'format_changed'}<strong>Kept the data you have.</strong> {/if}{r.message}</p>
      {#if r.status === 'updated'}
        {#if r.items.length}
          <table>
            <caption>How your own items' estimates move (per serving)</caption>
            <thead><tr><th scope="col">Item</th><th scope="col">Reference food</th><th scope="col">Calories before</th><th scope="col">After</th><th scope="col">Other values that moved</th></tr></thead>
            <tbody>
              {#each r.items as it (it.product)}
                <tr><td>{it.product}</td><td>{it.food}</td><td>{kcal(it.before)}</td><td>{kcal(it.after)}</td><td>{it.others.map(nutrient).join(', ') || 'none'}</td></tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p>None of your items' estimates move.</p>
        {/if}
      {/if}
    </div>
  {/if}
  {#if st?.history.length}
    <table class="history">
      <caption>Every check, newest first</caption>
      <thead><tr><th scope="col">Date</th><th scope="col">Source</th><th scope="col">Result</th><th scope="col">What happened</th></tr></thead>
      <tbody>
        {#each st.history as h, i (i)}
          <tr><td>{h.on}</td><td>{h.source}</td><td><span class="st {h.status}">{STATUS[h.status] ?? h.status}</span></td><td>{h.message}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .history {
    margin-top: 1rem;
  }
  .history td:last-child {
    font-size: 0.95em;
  }
  .st {
    font-weight: 700;
    white-space: nowrap;
  }
  .st.updated,
  .st.up_to_date {
    color: var(--ok);
  }
  .st.partly,
  .st.format_changed,
  .st.failed {
    color: var(--danger);
  }
</style>
