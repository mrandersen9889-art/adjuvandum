<!--
  Firearms and ammunition at the Table (docs/features/exchange-table.md §6): off by default, and
  hidden from "You have" until the heads of the household turn them on together. Turning them on
  shows the notice that transfer laws vary by state; Adjuvandum never arranges a transfer.
-->
<script lang="ts">
  import { api, errorText, type CommunityView } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from './ApprovalBox.svelte';

  let on = $state(false);
  let comm = $state<CommunityView | null>(null);
  let agreed = $state<string[]>([]);
  let err = $state('');
  let loaded = $state(false);

  Promise.all([api.tableFirearms(), api.community()])
    .then(([f, c]) => {
      on = f;
      comm = c;
      loaded = true;
    })
    .catch(() => (loaded = true));

  async function set(next: boolean) {
    err = '';
    try {
      await api.tableSetFirearms(next, agreed);
      on = next;
      agreed = [];
      announce(next ? 'Firearms and ammunition can now go on the Table.' : 'Firearms and ammunition are off at the Table.');
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

{#if loaded && comm?.me}
  <section class="card" aria-labelledby="tf-h">
    <h2 id="tf-h">Firearms at the Table</h2>
    <p>
      {on ? 'On: firearms and ammunition show in "You have" at the Table.' : 'Off: firearms and ammunition stay hidden at the Table.'}
    </p>
    <p class="hint">Transfer laws for firearms and ammunition vary by state and must be checked before anything is handed over. Adjuvandum records an exchange only; it never arranges a transfer.</p>
    <ApprovalBox id="tf-approve" deciders={comm.deciders} problem={comm.decidersProblem} bind:agreed />
    <button type="button" onclick={() => set(!on)}>{on ? 'Turn off at the Table' : 'Allow at the Table'}</button>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
  </section>
{/if}
