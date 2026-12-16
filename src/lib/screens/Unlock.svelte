<!--
  Unlock screen: PIN, or "Forgot PIN?" to use the printed recovery key and
  choose a new PIN. Five wrong tries start a 5-minute wait (enforced by the
  backend, and remembered even if the app is closed and reopened). No timer
  runs while waiting; the message gives the time to try again.
-->
<script lang="ts">
  import { api, errorText, MIN_PIN_CHARS, type Status } from '../api';
  import PinField from '../components/PinField.svelte';
  import RestoreBackup from '../components/RestoreBackup.svelte';
  import KeptCopies from '../components/KeptCopies.svelte';
  import { autofocus } from '../actions';
  import HouseholdChooser from '../components/HouseholdChooser.svelte';
  import MoveReceive from '../components/MoveReceive.svelte';

  let { lockoutSeconds = 0, onunlocked }: { lockoutSeconds?: number; onunlocked: (s: Status) => void } = $props();

  let mode = $state<'pin' | 'recover' | 'restore' | 'bringback' | 'move'>('pin');
  // Data a restore set aside on this computer: offer to bring it back (2026-12-03).
  let keptCount = $state(0);
  api.keptCopies().then((c) => (keptCount = c.length)).catch(() => {});
  let pin = $state('');
  let recKey = $state('');
  let newPin = $state('');
  let newPin2 = $state('');
  let error = $state('');
  let busy = $state(false);

  function untilText(seconds: number): string {
    const at = new Date(Date.now() + seconds * 1000);
    return at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  }
  // svelte-ignore state_referenced_locally
  if (lockoutSeconds > 0) error = `Too many wrong tries. You can try again at ${untilText(lockoutSeconds)}.`;

  async function submitPin(e: SubmitEvent) {
    e.preventDefault();
    if (!pin) return (error = 'Type your PIN.');
    busy = true;
    error = '';
    try {
      onunlocked(await api.unlock(pin));
    } catch (err) {
      error = errorText(err);
      pin = '';
    } finally {
      busy = false;
    }
  }

  async function submitRecovery(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (newPin.length < MIN_PIN_CHARS) return (error = `The new PIN must be at least ${MIN_PIN_CHARS} characters.`);
    if (newPin !== newPin2) return (error = 'The two new PINs do not match.');
    busy = true;
    try {
      onunlocked(await api.recover(recKey, newPin));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }
</script>

<main class="center">
  <div class="panel">
    <p class="brand" aria-hidden="true">Adjuvandum</p>
    {#if mode === 'pin'}
      <h1 id="screen-title" tabindex="-1">Unlock</h1>
      <HouseholdChooser onstatus={(s) => { pin = ''; error = ''; onunlocked(s); }} />
      <form onsubmit={submitPin}>
        <PinField id="unlock-pin" label="PIN" bind:value={pin} autofocus />
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="row">
          <button type="submit" class="primary" disabled={busy}>{busy ? 'Unlocking…' : 'Unlock'}</button>
          <button type="button" onclick={() => ((mode = 'recover'), (error = ''))}>Forgot PIN?</button>
          <button type="button" onclick={() => ((mode = 'restore'), (error = ''))}>Restore from a backup</button>
          <button type="button" onclick={() => ((mode = 'move'), (error = ''))}>Upload Data from Old Device</button>
          {#if keptCount > 0}
            <button type="button" onclick={() => ((mode = 'bringback'), (error = ''))}>Bring back replaced data</button>
          {/if}
        </div>
      </form>
    {:else if mode === 'move'}
      <h1 id="screen-title" tabindex="-1">Upload Data from Old Device</h1>
      <MoveReceive onopened={onunlocked} oncancel={() => ((mode = 'pin'), (error = ''))} />
    {:else if mode === 'bringback'}
      <h1 id="screen-title" tabindex="-1">Bring back replaced data</h1>
      <KeptCopies onbrought={onunlocked} />
      <div class="row"><button type="button" onclick={() => ((mode = 'pin'), (error = ''))}>Back to PIN</button></div>
    {:else if mode === 'restore'}
      <h1 id="screen-title" tabindex="-1">Restore from a backup</h1>
      <RestoreBackup replaces onrestored={onunlocked} oncancel={() => ((mode = 'pin'), (error = ''))} />
    {:else}
      <h1 id="screen-title" tabindex="-1">Use recovery key</h1>
      <form onsubmit={submitRecovery}>
        <div class="field">
          <label for="rec-key">Recovery key</label>
          <input id="rec-key" type="text" bind:value={recKey} autocomplete="off" spellcheck="false" aria-describedby="rec-key-hint" use:autofocus />
          <span class="hint" id="rec-key-hint">From your printout: 8 groups of 4. Dashes, spaces and capitals don't matter.</span>
        </div>
        <PinField id="rec-new-pin" label="New PIN" bind:value={newPin} autocomplete="new-password" hint="At least {MIN_PIN_CHARS} characters. Letters, numbers and symbols are all allowed." />
        <PinField id="rec-new-pin-2" label="New PIN again" bind:value={newPin2} autocomplete="new-password" />
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="row">
          <button type="button" onclick={() => ((mode = 'pin'), (error = ''))}>Back to PIN</button>
          <button type="submit" class="primary" disabled={busy}>{busy ? 'Checking…' : 'Unlock and set new PIN'}</button>
        </div>
      </form>
    {/if}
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
    width: min(32rem, 100%);
    background: var(--surface);
    border: 1px solid var(--divider);
    border-top: 0.35rem solid var(--accent);
    border-radius: 0.4rem;
    padding: 2rem;
  }
  .brand {
    font-family: 'Big Shoulders Stencil', sans-serif;
    font-weight: 800;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-muted);
    margin: 0;
  }
  .field input {
    width: 100%;
  }
</style>
