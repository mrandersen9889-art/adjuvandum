<!--
  After a death is recorded: what the person left, and who among the living
  could take it up. Duties, kits to carry and things to grab are handed over
  here; the rest (pickups, succession, the out-of-town contact, skills only
  they held) say where to change them.
-->
<script lang="ts">
  import { api, errorText, type LeftItem } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { name, items, onclose, ondone }: { name: string; items: LeftItem[]; onclose: () => void; ondone?: () => void } = $props();

  const HANDS = ['duty', 'kit', 'grab'];
  let choice = $state<Record<number, string>>({});
  let done = $state<Record<number, string>>({});
  let err = $state('');

  async function give(i: number, it: LeftItem) {
    const pid = choice[i] ?? it.candidates[0]?.id;
    if (!pid || !it.refId) return;
    err = '';
    try {
      await api.takeOver(it.kind, it.refId, pid);
      const who = it.candidates.find((c) => c.id === pid)?.name ?? '';
      done[i] = who;
      announce(`${it.what}: taken up by ${who}.`);
      ondone?.();
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

<section class="card takeover" aria-labelledby="handover-h">
  <h2 id="handover-h" tabindex="-1">What {name} left</h2>
  {#if !items.length}
    <p>Nothing is waiting: {name} held no duties, kits or items to hand over.</p>
  {:else}
    <p class="hint">Who among the living can take up what {name} left. The first name offered is a head of household, or the adult with the fewest duties now.</p>
    <ul>
      {#each items as it, i (i)}
        <li>
          <span>{it.what}</span>
          {#if done[i]}
            <span class="ok">Taken up by {done[i]}.</span>
          {:else if HANDS.includes(it.kind) && it.refId && it.candidates.length}
            <span class="row">
              <label class="sr-only" for={`to-${i}`}>Who takes up: {it.what}</label>
              <select id={`to-${i}`} value={choice[i] ?? it.candidates[0].id} onchange={(e) => (choice[i] = e.currentTarget.value)}>
                {#each it.candidates as c (c.id)}<option value={c.id}>{c.name} ({c.why})</option>{/each}
              </select>
              <button type="button" onclick={() => give(i, it)} aria-label={`Hand over: ${it.what}`}>Hand over</button>
            </span>
          {:else if it.candidates.length}
            <span class="hint">Could be: {it.candidates.slice(0, 3).map((c) => c.name).join(', ')}.</span>
          {:else if HANDS.includes(it.kind)}
            <span class="hint">No living adult in the household to take it up.</span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  <button type="button" onclick={onclose}>Close</button>
</section>

<style>
  .takeover ul {
    padding-left: 1.2rem;
  }
  .takeover li {
    margin: 0.5rem 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 0.8rem;
    align-items: center;
  }
  .ok {
    font-weight: 700;
  }
</style>
