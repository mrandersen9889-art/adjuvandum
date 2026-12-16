<!--
  The household's tick on a non-perishable (the author, 2026-11-25): is it used up
  (fuel, batteries, soap, paper) or kept and reused (tools, equipment)? It sorts the
  item within Inventory › Non-perishable. Perishables are worked out, not ticked.
-->
<script lang="ts">
  import { api, errorText } from '../api';

  let { productId, kind = $bindable(), onchanged }: { productId: string; kind: 'used_up' | 'kept' | null | undefined; onchanged: () => void } = $props();
  let err = $state('');

  async function set(k: 'used_up' | 'kept' | null) {
    err = '';
    try {
      await api.setKeepKind(productId, k);
      kind = k;
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

<fieldset class="card keep">
  <legend>This item is</legend>
  <label class="opt"><input type="radio" name={`keep-${productId}`} checked={kind === 'used_up'} onchange={() => set('used_up')} /> Used up (like fuel, batteries, soap, paper)</label>
  <label class="opt"><input type="radio" name={`keep-${productId}`} checked={kind === 'kept'} onchange={() => set('kept')} /> Kept and reused (like tools and equipment)</label>
  <label class="opt"><input type="radio" name={`keep-${productId}`} checked={kind == null} onchange={() => set(null)} /> Not set yet</label>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</fieldset>

<style>
  .opt {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    margin: 0.2rem 0;
  }
</style>
