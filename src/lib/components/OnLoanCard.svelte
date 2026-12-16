<!--
  "On loan" on an item's page (Phase 9, simple mode): this household lent it to a
  paired household through the aid ledger. It stays in stock; this card says
  where it is, when it is due back, and whether they said it arrived.
-->
<script lang="ts">
  import { api, type LoanOut } from '../api';

  let { productId }: { productId: string } = $props();
  let loans = $state<LoanOut[]>([]);
  $effect(() => {
    api.communityLoansFor(productId).then((l) => (loans = l)).catch(() => (loans = []));
  });
</script>

{#if loans.length}
  <section class="card onloan" aria-labelledby={`ol-${productId}`}>
    <h3 id={`ol-${productId}`}>On loan</h3>
    <ul>
      {#each loans as l (l.entryId)}
        <li>
          To <strong>{l.peer}</strong> since {l.onDate}{l.returnDue ? `, due back ${l.returnDue}` : ''}.
          {l.arrivedOn ? `They said it arrived on ${l.arrivedOn}.` : 'Not yet marked arrived by them.'}
          {#if l.overdue}<strong class="late">Overdue.</strong>{/if}
        </li>
      {/each}
    </ul>
    <p class="hint">Mark it returned in Village › Records › Aid ledger when it comes home.</p>
  </section>
{/if}

<style>
  .onloan {
    border-left: 4px solid var(--accent);
  }
  .late {
    color: var(--danger);
  }
</style>
