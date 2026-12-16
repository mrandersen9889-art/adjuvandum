<!--
  Not a form of its own: it can sit inside another form (the tie audit).
  A lighter entry for someone the household hasn't met (batch A): a name, a
  trade and skills. They are saved as an outer-tier contact (Parish, town and
  civic) until the household meets them and updates the relation. Used for
  "… also knows" on a contact, and in the tie audit when an emergency ends.
-->
<script lang="ts">
  import { api, errorText } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { id, label, metThrough = null, onadded }: { id: string; label: string; metThrough?: string | null; onadded: (pid: string, name: string) => void } = $props();

  let open = $state(false);
  let name = $state('');
  let trade = $state('');
  let skills = $state('');
  let kind = $state<'person' | 'organization'>('person');
  let err = $state('');

  async function add() {
    if (!name.trim()) {
      err = 'Each person needs a name.';
      return;
    }
    err = '';
    try {
      const pid = await api.quickContact({
        name: name.trim(),
        trade: trade.trim() || null,
        skills: skills.split(',').map((s) => s.trim()).filter(Boolean),
        metThrough,
        contactKind: kind,
      });
      announce(`${name.trim()} added under Parish, town and civic.`);
      onadded(pid, name.trim());
      name = trade = skills = '';
      open = false;
    } catch (x) {
      err = errorText(x);
    }
  }
</script>

{#if !open}
  <button type="button" onclick={() => { open = true; queueMicrotask(() => document.getElementById(`${id}-name`)?.focus()); }}>{label}</button>
{:else}
  <div class="quick" role="group" aria-label={label}>
    <p class="hint">Someone you haven't met: a name and what they do is enough. They go under Parish, town and civic until you meet them and change the tier. Skills are recorded as Practiced until you know more.</p>
    <div class="row">
      <div class="field"><label for={`${id}-name`}>Name</label><input id={`${id}-name`} type="text" bind:value={name} /></div>
      <div class="field"><label for={`${id}-kind`}>A person or an organization</label>
        <select id={`${id}-kind`} bind:value={kind}><option value="person">Person</option><option value="organization">Organization</option></select></div>
      <div class="field"><label for={`${id}-trade`}>Trade or profession</label><input id={`${id}-trade`} type="text" bind:value={trade} placeholder="Welder, nurse, farmer" /></div>
      <div class="field"><label for={`${id}-skills`}>Skills (separate with commas)</label><input id={`${id}-skills`} type="text" bind:value={skills} placeholder="Welding, small engine repair" /></div>
    </div>
    <div class="row">
      <button type="button" class="primary" onclick={add}>Add them</button>
      <button type="button" onclick={() => (open = false)}>Cancel</button>
    </div>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
  </div>
{/if}

<style>
  .quick {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem;
    margin: 0.4rem 0;
  }
</style>
