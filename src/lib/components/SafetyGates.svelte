<!--
  The safety gates for one plant or fungus (CLAUDE.md: never weakened):
  the look-alike warning with a "read it" check, the mushroom identification
  checklist with the spore print color, the carrot-family rule, and the
  red-row notice for dangerous plants and deadly fungi.

  `mode` "stock" (Create New Entry, Add stock) asks "bought or garden-grown";
  "find" (logging a find) leaves harvesting rules to the find form.
-->
<script lang="ts">
  import type { Gates, SafetyAck } from '../api';
  import { MUSHROOM_STEPS, NEVER_PROOF, NEVER_SAFE } from '../safety';

  let { gates, ack = $bindable(), idPrefix, mode = 'stock' }: { gates: Gates; ack: SafetyAck; idPrefix: string; mode?: 'stock' | 'find' } = $props();
</script>

{#if gates.dangerous}
  <div class="gate danger" role="alert">
    <h3><span aria-hidden="true">⚠ </span>{gates.name}: dangerous</h3>
    <p>This is a red row in the catalog: kept so the household can know it on sight. {mode === 'stock' ? 'It can’t be stocked.' : 'A find of it is recorded as a sighting only, never harvested.'}</p>
  </div>
{/if}

{#if gates.lookAlike}
  <fieldset class="gate">
    <legend>Look-alike warning</legend>
    <p>{gates.lookAlike}</p>
    <p class="hint">{NEVER_PROOF}</p>
    <label class="check"><input id="{idPrefix}-la" type="checkbox" bind:checked={ack.lookAlikeSeen} /> I have read the look-alike warning</label>
  </fieldset>
{/if}

{#if gates.fungus}
  <fieldset class="gate">
    <legend>Mushroom identification checklist (required)</legend>
    <p>{NEVER_SAFE} Every step must be done before it can be logged.</p>
    {#each MUSHROOM_STEPS as step (step.key)}
      <label class="check"><input type="checkbox" bind:checked={ack.mushroom[step.key]} /> {step.label}</label>
    {/each}
    <div class="field">
      <label for="{idPrefix}-spore">Spore print color you saw</label>
      <input id="{idPrefix}-spore" type="text" bind:value={ack.mushroom.sporePrintColor} aria-describedby="{idPrefix}-spore-h" />
      {#if gates.sporePrint}<span class="hint" id="{idPrefix}-spore-h">The catalog expects: {gates.sporePrint}.</span>{:else}<span class="hint" id="{idPrefix}-spore-h">Write the color, for example white, cream, brown or black.</span>{/if}
    </div>
  </fieldset>
{/if}

{#if gates.carrotFamily}
  <fieldset class="gate">
    <legend>Carrot family (Apiaceae): never forage</legend>
    <p>
      This plant belongs to the carrot botanical family, which also includes parsley, dill, fennel, cilantro and wild carrot
      (Queen Anne's lace). The same family includes poison hemlock and water hemlock, among the most deadly plants in North America,
      and they look nearly identical to the safe ones.
      {mode === 'stock' ? 'So these plants are logged only when bought or grown in the garden, never when gathered wild.' : 'A wild one is recorded as a sighting only. One you planted in your own garden can be harvested.'}
    </p>
    {#if mode === 'stock'}
      <label class="check"><input type="checkbox" bind:checked={ack.notForaged} /> This was bought or garden-grown, not foraged</label>
    {:else}
      <label class="check"><input type="checkbox" bind:checked={ack.notForaged} /> This is from our own garden: we planted it, it is not wild</label>
    {/if}
  </fieldset>
{/if}

<style>
  .gate {
    border: 2px solid var(--danger);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 1rem;
  }
  .gate h3,
  .gate legend {
    margin: 0.2rem 0;
    font-weight: 700;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.25rem;
  }
</style>
