<!--
  "We both agree" (Phase 9, intake A2): before the household shares anything or
  changes a pairing, the leading people of the household tick their names to show
  they have talked it over. Both spouses together; if one has died or is missing,
  the other; if neither can, the next in the household's succession. The backend
  checks the same rule and records who agreed.
-->
<script lang="ts">
  import type { Deciders } from '../api';

  let { deciders, problem = null, agreed = $bindable([]), id }: { deciders: Deciders | null; problem?: string | null; agreed: string[]; id: string } = $props();

  function toggle(pid: string, on: boolean) {
    agreed = on ? [...new Set([...agreed, pid])] : agreed.filter((x) => x !== pid);
  }
</script>

<fieldset class="approve" aria-describedby={`${id}-why`}>
  <legend>{deciders && deciders.people.length > 1 ? 'We both agree' : 'Agreed'}</legend>
  {#if deciders}
    <p class="hint" id={`${id}-why`}>{deciders.why} Tick {deciders.people.length > 1 ? 'both names' : 'the name'} once you have talked it over.</p>
    {#each deciders.people as p (p.id)}
      <label class="check">
        <input type="checkbox" checked={agreed.includes(p.id)} onchange={(e) => toggle(p.id, e.currentTarget.checked)} />
        {p.name} agrees
      </label>
    {/each}
  {:else}
    <p class="error" id={`${id}-why`}>{problem ?? 'No one can decide for the household yet.'}</p>
  {/if}
</fieldset>

<style>
  .approve {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem 0.6rem;
    margin: 0.5rem 0;
  }
  .check {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    margin: 0.2rem 0;
  }
</style>
