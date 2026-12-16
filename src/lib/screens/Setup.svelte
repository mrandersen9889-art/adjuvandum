<!--
  First-time setup, in four steps:
    1. Welcome
    2. Choose a PIN (8+ characters of any kind)
    3. Show and print the recovery key
    4. Type two groups back to confirm it was saved
  Nothing is written to disk until step 4 succeeds, so quitting part-way just
  means setup starts again next time.
-->
<script lang="ts">
  import { api, errorText, MIN_PIN_CHARS, type Status } from '../api';
  import PinField from '../components/PinField.svelte';
  import RecoveryKey from '../components/RecoveryKey.svelte';
  import RestoreBackup from '../components/RestoreBackup.svelte';
  import MoveReceive from '../components/MoveReceive.svelte';
  import { tick } from 'svelte';
  import type { SignIn } from '../api';

  /** A restore lands on the Dashboard, not the first-launch About page: the household already exists. */
  let { ondone, onrestored }: { ondone: (s: Status) => void; onrestored?: (s: Status) => void } = $props();

  let step = $state<'welcome' | 'pin' | 'key' | 'restore' | 'move'>('welcome');
  // An added household (several on one computer, 2026-12-10): its name, and a way back to sign-in.
  let si = $state<SignIn | null>(null);
  api.signInHouseholds().then((x) => (si = x)).catch(() => (si = null));
  const added = $derived(!!si && si.current.id !== 'home');
  async function back() {
    try {
      const s = await api.householdBack();
      (onrestored ?? ondone)(s);
    } catch (e) {
      error = errorText(e);
    }
  }
  let pin = $state('');
  let pin2 = $state('');
  let recoveryKey = $state('');
  let error = $state('');
  let busy = $state(false);

  async function goto(s: typeof step) {
    step = s;
    error = '';
    await tick();
    // The PIN step puts focus straight into the PIN box (its label is read
    // aloud); the other steps start at their heading.
    if (s !== 'pin') document.getElementById('screen-title')?.focus();
  }

  async function choosePin(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (pin.length < MIN_PIN_CHARS) return (error = `The PIN must be at least ${MIN_PIN_CHARS} characters.`);
    if (pin !== pin2) return (error = 'The two PINs do not match.');
    busy = true;
    try {
      recoveryKey = await api.beginSetup(pin);
      pin = pin2 = '';
      await goto('key');
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function finish() {
    busy = true;
    try {
      const s = await api.finishSetup();
      recoveryKey = '';
      ondone(s);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function restart() {
    await api.cancelSetup().catch(() => {});
    recoveryKey = '';
    await goto('pin');
  }
</script>

<main class="center">
  <div class="panel">
    <p class="steps" aria-label="Setup progress" hidden={step === 'restore'}>
      Step {step === 'welcome' ? 1 : step === 'pin' ? 2 : 3} of 3
    </p>
    {#if step === 'welcome'}
      <h1 id="screen-title" tabindex="-1">{added ? `Set up ${si!.current.label}` : 'Welcome to Adjuvandum'}</h1>
      <p>
        Adjuvandum keeps your household's inventory and preparedness plans on this computer, encrypted. It goes on the
        internet only when you press one of three marked buttons (radio data, newer food data, and the donation link).
      </p>
      <p>
        Track your <strong>stockpile</strong> in it, not everyday supplies: in an emergency, the everyday pantry is used
        first and the stockpile after.
      </p>
      <p>
        Everything is encrypted. You will choose a <strong>PIN</strong> to open it each day, and get a printed
        <strong>recovery key</strong> in case the PIN is ever forgotten.
      </p>
      <div class="row">
        <button type="button" class="primary" onclick={() => goto('pin')}>Start setup</button>
        {#if added}<button type="button" onclick={back}>Back to sign-in</button>{/if}
        <button type="button" onclick={() => goto('restore')}>Restore from a backup</button>
        <button type="button" onclick={() => goto('move')}>Upload Data from Old Device</button>
      </div>
      <p class="hint">A new or rebuilt computer? <strong>Restore from a backup</strong> brings the household back from a backup file and its recovery key. Moving from another computer that still works? <strong>Upload Data from Old Device</strong>, by Wi-Fi, Bluetooth or USB stick.</p>
    {:else if step === 'move'}
      <h1 id="screen-title" tabindex="-1">Upload Data from Old Device</h1>
      <MoveReceive onopened={onrestored ?? ondone} oncancel={() => goto('welcome')} />
    {:else if step === 'restore'}
      <h1 id="screen-title" tabindex="-1">Restore from a backup</h1>
      <RestoreBackup onrestored={onrestored ?? ondone} oncancel={() => goto('welcome')} />
    {:else if step === 'pin'}
      <h1 id="screen-title" tabindex="-1">Choose a PIN</h1>
      <form onsubmit={choosePin}>
        <PinField id="setup-pin" label="PIN" bind:value={pin} autocomplete="new-password" hint="At least {MIN_PIN_CHARS} characters. Letters, numbers and symbols are all allowed. Longer is stronger." autofocus />
        <PinField id="setup-pin-2" label="PIN again" bind:value={pin2} autocomplete="new-password" />
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="row">
          <button type="button" onclick={() => goto('welcome')}>Back</button>
          <button type="submit" class="primary" disabled={busy}>{busy ? 'Securing…' : 'Continue'}</button>
        </div>
      </form>
    {:else}
      <h1 id="screen-title" tabindex="-1">Save your recovery key</h1>
      <RecoveryKey {recoveryKey} onconfirmed={finish} oncancel={restart} {busy} showTitle={false} />
      {#if error}<p class="error" role="alert">{error}</p>{/if}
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
    width: min(44rem, 100%);
    background: var(--surface);
    border: 1px solid var(--divider);
    border-top: 0.35rem solid var(--accent);
    border-radius: 0.4rem;
    padding: 2rem;
  }
  .steps {
    color: var(--text-muted);
    margin: 0 0 0.5rem;
  }
</style>
