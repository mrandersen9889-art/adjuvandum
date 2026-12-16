<!--
  The network audit in an after-action review (Phase 8): for each outside
  contact, did the tie hold, break, or is it new? One choice per person;
  people left at "Not involved" are not recorded.
-->
<script lang="ts">
  import type { TieAudit } from '../api';
  import QuickPerson from './QuickPerson.svelte';

  let { id, people, value = $bindable() }: { id: string; people: { id: string; name: string }[]; value: TieAudit } = $props();

  // People added here, not entered before the emergency: they start as a new tie.
  let extra = $state<{ id: string; name: string }[]>([]);
  const all = $derived([...people, ...extra.filter((x) => !people.some((p) => p.id === x.id))]);
  function added(pid: string, name: string) {
    extra = [...extra, { id: pid, name }];
    set(pid, 'new');
  }

  type Mark = '' | 'held' | 'broke' | 'new';
  const markOf = (pid: string): Mark =>
    value.tiesHeld.includes(pid) ? 'held' : value.tiesBroke.includes(pid) ? 'broke' : value.tiesNew.includes(pid) ? 'new' : '';
  function set(pid: string, m: Mark) {
    const drop = (l: string[]) => l.filter((x) => x !== pid);
    value = {
      tiesHeld: m === 'held' ? [...drop(value.tiesHeld), pid] : drop(value.tiesHeld),
      tiesBroke: m === 'broke' ? [...drop(value.tiesBroke), pid] : drop(value.tiesBroke),
      tiesNew: m === 'new' ? [...drop(value.tiesNew), pid] : drop(value.tiesNew),
    };
  }
</script>

<fieldset class="ties" aria-describedby={`${id}-h`}>
  <legend>Which ties held?</legend>
  <p class="hint" id={`${id}-h`}>For each person or group outside the household: did they come through, fail to, or is this a new tie made during the event? This shows how your network really behaves under stress.</p>
  {#if all.length === 0}
    <p class="hint">No outside contacts yet.</p>
  {:else}
    <ul>
      {#each all as p (p.id)}
        <li>
          <label for={`${id}-${p.id}`}>{p.name}</label>
          <select id={`${id}-${p.id}`} value={markOf(p.id)} onchange={(e) => set(p.id, e.currentTarget.value as Mark)}>
            <option value="">Not involved</option>
            <option value="held">Held: came through</option>
            <option value="broke">Broke: didn't come through</option>
            <option value="new">New tie</option>
          </select>
        </li>
      {/each}
    </ul>
  {/if}
  <QuickPerson id={`${id}-quick`} label="Add someone not listed" onadded={added} />
</fieldset>

<style>
  .ties {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0.5rem 0;
  }
  ul {
    list-style: none;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
    gap: 0.4rem 1rem;
  }
  li {
    display: flex;
    flex-direction: column;
  }
</style>
