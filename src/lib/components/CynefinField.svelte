<!--
  "What kind of situation was it?" (batch H, P3): Cynefin's four domains, each
  with a one-line guide, optional. On the end-of-emergency review, the drill log
  and Hunker-Down reviews. The Kinds of situation report counts them.
-->
<script lang="ts">
  import { CYNEFIN, type Cynefin } from '../api';

  let { value = $bindable(null), id }: { value?: Cynefin | null; id: string } = $props();
</script>

<fieldset class="cynefin">
  <legend>What kind of situation was it? <span class="hint">(optional)</span></legend>
  {#each CYNEFIN as [k, name, guide] (k)}
    <label class="opt">
      <input type="radio" name={id} value={k} checked={value === k} onchange={() => (value = k)} />
      <span><strong>{name}.</strong> {guide}</span>
    </label>
  {/each}
  <label class="opt">
    <input type="radio" name={id} value="" checked={value === null} onchange={() => (value = null)} />
    <span>Not sure, or skip</span>
  </label>
</fieldset>

<style>
  .opt {
    display: flex;
    gap: 0.5rem;
    align-items: flex-start;
    margin: 0.25rem 0;
  }
  .opt input {
    margin-top: 0.3rem;
  }
</style>
