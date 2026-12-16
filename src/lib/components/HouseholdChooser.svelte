<!--
  Which household is signing in (author, 2026-12-10: "it should show the last household to use the app ... but also
  a list of other households that you could try to log into from the computer, in the event you have multiple
  parties using one laptop").

  The last household signed in to is chosen first. Each household shows the name it chose (Settings › This
  household on this computer), or stays off the list and is found by typing its name. The list is read before
  anyone unlocks, so it holds those names only (src-tauri/src/households.rs).
-->
<script lang="ts">
  import { api, errorText, type SignIn, type Status } from '../api';

  let { onstatus }: { onstatus: (s: Status) => void } = $props();

  let si = $state<SignIn | null>(null);
  let mode = $state<'list' | 'name' | 'add'>('list');
  let typed = $state('');
  let label = $state('');
  let listed = $state(true);
  let error = $state('');
  async function load() {
    si = await api.signInHouseholds().catch(() => null);
  }
  load();

  async function run(f: () => Promise<Status>) {
    error = '';
    try {
      const s = await f();
      await load();
      mode = 'list';
      onstatus(s);
    } catch (e) {
      error = errorText(e);
    }
  }
  const choose = (id: string) => run(() => api.householdChoose(id));
</script>

{#if si}
  <div class="households" role="group" aria-labelledby="hh-h">
    <h2 id="hh-h">Household: {si.current.label}</h2>
    {#if mode === 'list'}
      {#if si.listed.length > 1 || (si.listed.length === 1 && si.listed[0].id !== si.current.id)}
        <div class="field">
          <label for="hh-pick">Sign in to</label>
          <select id="hh-pick" value={si.current.id} onchange={(e) => choose(e.currentTarget.value)}>
            {#if !si.listed.some((h) => h.id === si!.current.id)}<option value={si.current.id}>{si.current.label}</option>{/if}
            {#each si.listed as h (h.id)}<option value={h.id}>{h.label}</option>{/each}
          </select>
        </div>
      {/if}
      <div class="row">
        <button type="button" class="linkish" onclick={() => ((mode = 'name'), (error = ''))}>Another household, not on the list…</button>
        <button type="button" class="linkish" onclick={() => ((mode = 'add'), (error = ''))}>Add a household on this computer…</button>
      </div>
    {:else if mode === 'name'}
      <form onsubmit={(e) => { e.preventDefault(); run(() => api.householdChooseByName(typed)); }}>
        <div class="field">
          <label for="hh-name">Its name, as it chose to be shown</label>
          <input id="hh-name" type="text" bind:value={typed} autocomplete="off" spellcheck="false" />
        </div>
        <div class="row">
          <button type="submit" class="primary">Find it</button>
          <button type="button" onclick={() => (mode = 'list')}>Back</button>
        </div>
      </form>
    {:else}
      <form onsubmit={(e) => { e.preventDefault(); run(() => api.householdAdd(label, listed)); }}>
        <p class="hint">
          Another household using this computer gets its own encrypted data, PIN and recovery key; neither can open the other's. Set it up next.
        </p>
        <div class="field">
          <label for="hh-label">Name to show at sign-in</label>
          <input id="hh-label" type="text" bind:value={label} maxlength="40" aria-describedby="hh-label-h" />
          <span class="hint" id="hh-label-h">Anyone who opens this computer can read it, so a nickname is fine.</span>
        </div>
        <label class="check"><input type="checkbox" bind:checked={listed} /> Show it on this list (otherwise, sign in by typing its name)</label>
        <div class="row">
          <button type="submit" class="primary">Add and set it up</button>
          <button type="button" onclick={() => (mode = 'list')}>Back</button>
        </div>
      </form>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .households {
    border-bottom: 1px solid var(--divider);
    margin-bottom: 1rem;
    padding-bottom: 0.5rem;
  }
  h2 {
    font-size: 1.1rem;
    margin: 0.25rem 0 0.5rem;
  }
  .field input,
  .field select {
    width: 100%;
  }
</style>
