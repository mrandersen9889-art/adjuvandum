<!--
  "Before you begin" (user, 2026-11-24): the understandings a person ticks
  before using the app, right after first-time setup and again after each major
  update (src-tauri/src/welcome). The first time it also asks the home ZIP,
  which Bug Out, Towns in reach and later the local data work from; it can be
  changed in Settings.

  Never a trap in a crisis: "Open Emergency mode now" goes straight in and asks
  again next time the app opens.
-->
<script lang="ts">
  import { api, errorText, type AckState } from '../api';
  import ZipField from '../components/ZipField.svelte';
  import { announce } from '../stores/announce.svelte';

  let { ack, ondone, onemergency }: { ack: AckState; ondone: () => void; onemergency: () => void } = $props();

  let ticked = $state<string[]>([]);
  let zip = $state('');
  let error = $state('');
  let busy = $state(false);
  api.homeZip().then((z) => (zip = z ?? '')).catch(() => {});

  const allTicked = $derived(ack.understandings.every((u) => ticked.includes(u.key)));
  const first = $derived(ack.reason === 'first');
  const groups = $derived([...new Set(ack.understandings.map((u) => u.group))]);

  function toggle(key: string, on: boolean) {
    ticked = on ? [...ticked, key] : ticked.filter((k) => k !== key);
  }
  async function go(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    busy = true;
    try {
      if (zip.trim()) await api.setHomeZip(zip.trim());
      await api.acknowledge(ticked);
      announce('Thank you. Opening Adjuvandum.');
      ondone();
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }
</script>

<main class="center">
  <div class="panel">
    <h1 id="screen-title" tabindex="-1">Before you begin</h1>
    {#if first}
      <p>These are Adjuvandum's Terms of Use. Please read and tick each statement: they say what this app is, and what it is not.</p>
    {:else if ack.reason === 'changed'}
      <p>
        The Terms of Use have changed since you last accepted them{ack.acknowledgedOn ? ` on ${ack.acknowledgedOn}` : ''}.
        Please read them again and tick each statement.
      </p>
    {:else}
      <p>
        Adjuvandum was updated to version {ack.version}{ack.acknowledgedVersion ? ` (from ${ack.acknowledgedVersion})` : ''}. After each major update,
        please read the Terms of Use again and tick each statement.
      </p>
    {/if}
    <p class="hint">{ack.termsIntro} They are always available in About › Terms of Use.</p>
    <form onsubmit={go} aria-labelledby="screen-title">
      {#each groups as g (g)}
        <fieldset class="plain">
          <legend>{g}</legend>
          {#each ack.understandings.filter((u) => u.group === g) as u (u.key)}
            <label class="check">
              <input type="checkbox" checked={ticked.includes(u.key)} onchange={(e) => toggle(u.key, e.currentTarget.checked)} />
              <span>{u.text}</span>
            </label>
          {/each}
        </fieldset>
      {/each}
      <p class="hint">{ack.termsClosing}</p>

      <h2>Where you live</h2>
      <ZipField
        bind:zip
        label="Home ZIP or postal code"
        idPrefix="byb"
        hint={first ? 'Optional now. It informs Bug Out and Towns in reach; change it any time in Settings.' : 'Change it any time in Settings.'}
      />

      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row">
        <button type="submit" class="primary" disabled={!allTicked || busy}>{busy ? 'Saving…' : 'I understand: continue'}</button>
      </div>
      {#if !allTicked}<p class="hint">{ack.understandings.length - ticked.filter((k) => ack.understandings.some((u) => u.key === k)).length} left to tick.</p>{/if}
    </form>
    <p class="hint emergency">
      In an emergency right now?
      <button type="button" onclick={onemergency}>Open Emergency mode now</button>
      This will be asked again next time the app opens.
    </p>
  </div>
</main>

<style>
  .center {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 2rem;
  }
  .panel {
    width: min(46rem, 100%);
    background: var(--surface);
    border: 1px solid var(--divider);
    border-top: 0.35rem solid var(--accent);
    border-radius: 0.4rem;
    padding: 2rem;
  }
  .plain {
    border: none;
    padding: 0;
    margin: 0 0 1rem;
  }
  .plain legend {
    font-weight: 700;
    padding: 0;
    margin-top: 0.5rem;
  }
  .check {
    display: flex;
    gap: 0.75rem;
    align-items: flex-start;
    padding: 0.5rem 0;
  }
  .check input {
    margin-top: 0.3rem;
    flex: none;
  }
  .emergency {
    margin-top: 1.5rem;
    border-top: 1px solid var(--divider);
    padding-top: 1rem;
  }
</style>
