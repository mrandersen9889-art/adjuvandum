<!--
  Exchanges agreed at the Table (docs/features/exchange-table.md §7, decisions in §12).

  Each record is the same on both computers: the lines, who agreed, and the closing number.
  Since 2026-11-30 (author) everything for today is handed over at Seal and part, so this is the
  receipt, plus what is STILL OWED: work, lessons and goods with a later date (marked done here,
  when stock leaves and the ledger entry is written). What came to us waits in Inventory › Just
  received until it is put away. Cancel with a reason before it is completed; an after-action
  note once it is. No balances anywhere.
-->
<script lang="ts">
  import { api, errorText, TABLE_KINDS, type ExchangeLine, type ExchangeView, type TableKind } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let { peerId = null }: { peerId?: string | null } = $props();

  let list = $state<ExchangeView[]>([]);
  let err = $state('');
  let loaded = $state(false);
  let cancelFor = $state<string | null>(null);
  let cancelWhy = $state('');
  let review = $state<Record<string, string>>({});

  const KIND = Object.fromEntries(TABLE_KINDS) as Record<TableKind, string>;
  const STATUS = { agreed: 'Agreed', completed: 'Completed', cancelled: 'Cancelled' } as const;

  async function load() {
    try {
      list = await api.exchanges(peerId);
      loaded = true;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  /** Do it, say so, reload. False if it was refused (the form stays open with the reason). */
  async function run(f: () => Promise<unknown>, done: string): Promise<boolean> {
    err = '';
    try {
      await f();
      announce(done);
      await load();
      return true;
    } catch (e) {
      err = errorText(e);
      return false;
    }
  }
  function amount(l: ExchangeLine) {
    return l.quantity != null ? `${l.quantity}${l.unit ? ` ${l.unit}` : ''} ` : '';
  }
  // Still owed, across every open exchange: ours to do, and theirs to come.
  const owed = $derived(
    list.filter((x) => x.status === 'agreed').flatMap((x) => x.lines.filter((l) => !l.handedOn && l.kind !== 'info').map((l) => ({ x, l }))),
  );
  const doneWord = (l: ExchangeLine) => (l.kind === 'good' || l.kind === 'loan' ? 'Handed over' : 'Done');
  const when = (l: ExchangeLine) => (l.due ? (l.kind === 'loan' ? `, back by ${l.due}` : `, on ${l.due}`) : '');
</script>

<section class="card" aria-labelledby="xr-h">
  <h2 id="xr-h">Exchanges at the Table</h2>
  <p class="hint">Each one is the same on both computers, with the number both screens showed. There are no balances: it is a record of neighborliness, not a debt.</p>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  <section class="owed" aria-labelledby="xr-owed">
    <h3 id="xr-owed">Still owed</h3>
    {#if owed.length === 0}
      <p>{loaded ? 'Nothing: everything agreed has been handed over.' : ''}</p>
    {:else}
      <ul class="lines">
        {#each owed as { x, l } (l.id)}
          <li>
            <span class="kind">{KIND[l.kind]}</span>
            {l.giver === 'ours' ? `You owe ${x.peer}` : `${x.peer} owes you`}: {amount(l)}{l.what}{when(l)}
            {#if l.giver === 'ours'}
              <button type="button" onclick={() => run(() => api.exchangeHandOver(l.id), `${l.what}: ${doneWord(l).toLowerCase()}.`)}>{doneWord(l)}</button>
            {:else if l.kind === 'skill'}
              <button type="button" onclick={() => run(() => api.exchangeLessonReceived(l.id), `${l.what}: lesson received. It counts toward its goal.`)}>Lesson received</button>
            {:else}
              <span class="hint">they mark it when they hand it over</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
  <h3 class="receipts">Receipts</h3>
  {#if loaded && list.length === 0}
    <p>None yet. Go to the Table when you are together.</p>
  {/if}
  {#each list as x (x.id)}
    <article class="ex" aria-labelledby={`xr-${x.id}`}>
      <h4 id={`xr-${x.id}`}>{x.peer}, {x.onDate} <span class="num">{x.number}</span> <span class="tag">{STATUS[x.status]}</span></h4>
      <p class="hint">Agreed by {x.ourBy} and {x.theirBy}.{x.cancelReason ? ` Cancelled: ${x.cancelReason}` : ''}</p>
      <ul class="lines">
        {#each x.lines as l (l.id)}
          <li>
            <span class="kind">{KIND[l.kind]}</span>
            {l.giver === 'ours' ? 'We give' : 'They give'}: {amount(l)}{l.what}{when(l)}
            {#if l.handedOn}<span class="tag">handed over {l.handedOn}</span>{/if}
            {#if l.arrivedOn}<span class="tag">arrived {l.arrivedOn}</span>{/if}
            {#if l.floorReason}<span class="hint"> (given under the floor: {l.floorReason})</span>{/if}
            {#if l.details}<p class="hint details">{l.details}</p>{/if}
            {#if x.status !== 'cancelled' && l.giver === 'theirs' && l.handedOn && (l.kind === 'good' || l.kind === 'loan') && !l.addedProductId}
              <span class="hint">waiting in Inventory › Just received</span>
              <button type="button" onclick={() => go('inventory')}>Put it away</button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if x.status === 'agreed'}
        {#if cancelFor === x.id}
          <label class="field"><span>Why cancel? (kept in the record)</span><input bind:value={cancelWhy} /></label>
          <button type="button" onclick={() => run(() => api.exchangeCancel(x.id, cancelWhy), 'Cancelled.').then((ok) => { if (ok) { cancelFor = null; cancelWhy = ''; } })}>Cancel the exchange</button>
          <button type="button" onclick={() => (cancelFor = null)}>Never mind</button>
        {:else}
          <button type="button" class="linkish" onclick={() => (cancelFor = x.id)}>Cancel this exchange…</button>
        {/if}
      {/if}
      {#if x.status === 'completed'}
        <label class="field">
          <span>After-action note (optional): how did it go?</span>
          <textarea rows="2" value={review[x.id] ?? x.reviewNote ?? ''} oninput={(e) => (review[x.id] = e.currentTarget.value)}></textarea>
        </label>
        <button type="button" onclick={() => run(() => api.exchangeNotes(x.id, null, review[x.id] ?? ''), 'Note saved.')}>Save the note</button>
      {/if}
      <details>
        <summary>History</summary>
        <ol class="hist">{#each x.history as h, i (i)}<li>{h}</li>{/each}</ol>
      </details>
    </article>
  {/each}
</section>

<style>
  .owed {
    margin-bottom: 1rem;
  }
  .ex {
    border-top: 1px solid var(--divider);
    padding: 0.75rem 0;
  }
  .num {
    font-family: 'Big Shoulders Stencil', sans-serif;
    color: var(--accent);
    margin-left: 0.5rem;
  }
  .tag {
    font-size: 0.75rem;
    font-weight: 700;
    color: var(--accent);
    margin-left: 0.4rem;
    text-transform: uppercase;
  }
  .kind {
    font-size: 0.75rem;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-right: 0.4rem;
  }
  .lines {
    list-style: none;
    padding: 0;
  }
  .lines li {
    margin: 0.35rem 0;
  }
  .details {
    margin: 0.1rem 0 0 1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    margin: 0.3rem 0;
    max-width: 24rem;
  }
  .hist {
    font-size: 0.85rem;
  }
</style>
