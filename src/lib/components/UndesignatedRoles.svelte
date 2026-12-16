<!--
  Household › Undesignated roles (author, 2026-12-10: "if a plan requires a role that hasn't been designated yet I
  suppose that alert should have a home ('Undesignated Roles' tab or section) within Household for us to chose a
  drop down as to who might take the role, however lets not force designations because household members might not
  be able to competently fill it at the moment").

  Each duty a plan needs that nobody holds (src-tauri/src/emergency/mod.rs undesignated) ─► a drop-down of the
  household; choosing someone gives them the duty for every plan (Plans › Who does what lists it). Leaving it open is
  always allowed: it is a note, not an error.
-->
<script lang="ts">
  import { api, errorText, today, type Duty, type Person, type Undesignated } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, pending } from '../stores/nav.svelte';

  let { people }: { people: Person[] } = $props();

  let open = $state<Undesignated[] | null>(null);
  // Arriving from Plans › Choose someone (audit L1): that duty's chooser is brought forward and focused.
  $effect(() => {
    const want = pending.duty;
    if (!want || !open) return;
    pending.duty = null;
    queueMicrotask(() => {
      const el = document.getElementById(`und-${want}`) ?? document.getElementById('und-h');
      el?.scrollIntoView({ block: 'center' });
      el?.focus();
    });
  });
  let chosen = $state<Record<string, string>>({});
  let err = $state('');
  async function load() {
    try {
      open = await api.undesignatedRoles(today());
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  async function give(u: Undesignated) {
    const id = chosen[u.duty];
    if (!id) return;
    err = '';
    try {
      await api.savePlanRole(null, { planId: null, personId: id, duty: u.duty as Duty, detail: null, lead: true });
      announce(`${people.find((p) => p.id === id)?.name ?? 'They'}: ${u.dutyLabel}, for every plan.`);
      delete chosen[u.duty];
      await load();
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

{#if open && open.length}
  <section class="card" aria-labelledby="und-h">
    <h2 id="und-h">Undesignated roles</h2>
    <p class="hint">
      Duties your plans need that nobody holds yet. Choose someone when someone can do it well; leaving one open is fine until then. A person chosen here takes the duty
      for every plan, as the lead; backups and duties for one plan only are set in Plans › Who does what.
    </p>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    <ul class="plain">
      {#each open as u (u.duty)}
        <li>
          <strong>{u.dutyLabel}</strong> <span class="hint">({u.why}; {u.plans.join(', ')})</span>
          <div class="row">
            <label class="field">
              <span>Who might take it</span>
              <select id={`und-${u.duty}`} bind:value={chosen[u.duty]} aria-label={`Who might take it: ${u.dutyLabel}`}>
                <option value="">Leave it open for now</option>
                {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
              </select>
            </label>
            <button type="button" disabled={!chosen[u.duty]} onclick={() => give(u)}>Give the duty</button>
          </div>
        </li>
      {/each}
    </ul>
    <button type="button" class="linkish" onclick={() => go('plans')}>Open Plans › Who does what</button>
  </section>
{/if}

<style>
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain li {
    margin: 0.6rem 0;
  }
  .row {
    align-items: flex-end;
    gap: 0.75rem;
  }
</style>
