<!--
  Upload Data from Old Device (author, 2026-12-10), on the new computer's sign-in and first-launch screens.
  Wi-Fi or Bluetooth: show a code and wait for the old computer (Settings › Move to a new device). USB stick: the
  file the old computer saved. Either way the household arrives still encrypted and opens with its PIN from the old
  device (or its recovery key and a new PIN). On a computer already in use it becomes another household beside the
  one here; nothing is replaced. (src-tauri/src/moving.rs)
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, errorText, MIN_PIN_CHARS, type MoveProgress, type MoveWay, type Status } from '../api';
  import PinField from './PinField.svelte';

  let { onopened, oncancel }: { onopened: (s: Status) => void; oncancel: () => void } = $props();

  let way = $state<MoveWay | 'usb'>('wifi');
  let code = $state('');
  let prog = $state<MoveProgress | null>(null);
  let path = $state<string | null>(null);
  let arrived = $state(false);
  let byRecovery = $state(false);
  let secret = $state('');
  let pin = $state('');
  let pin2 = $state('');
  let error = $state('');
  let busy = $state(false);

  let unlisten: (() => void) | null = null;
  api.onMoveProgress((p) => {
    prog = p;
    if (p.phase === 'done') arrived = true;
  }).then((u) => (unlisten = u));
  onDestroy(() => {
    unlisten?.();
    if (code && !arrived) api.moveStop().catch(() => {});
  });

  async function start() {
    error = '';
    if (way === 'usb') {
      const p = await api.chooseBackupOpen();
      if (p) {
        path = p;
        arrived = true;
      }
      return;
    }
    try {
      prog = null;
      code = await api.moveReceiveStart(way);
    } catch (e) {
      error = errorText(e);
    }
  }
  async function stop() {
    await api.moveStop().catch(() => {});
    code = '';
    prog = null;
  }
  async function open(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (!secret.trim()) return (error = byRecovery ? 'Type the recovery key.' : 'Type the PIN from the old device.');
    if (byRecovery) {
      if (pin.length < MIN_PIN_CHARS) return (error = `The new PIN must be at least ${MIN_PIN_CHARS} characters.`);
      if (pin !== pin2) return (error = 'The two new PINs do not match.');
    }
    busy = true;
    try {
      const s = await api.moveOpen(path, secret, byRecovery ? pin : null);
      secret = pin = pin2 = '';
      onopened(s);
    } catch (x) {
      error = errorText(x);
    } finally {
      busy = false;
    }
  }
  const spaced = (c: string) => `${c.slice(0, 3)} ${c.slice(3)}`;
  const pct = $derived(prog && prog.total ? Math.round((prog.bytes / prog.total) * 100) : 0);
</script>

{#if !arrived}
  {#if !code}
    <p>
      Bring the household from the computer it is on now. It arrives still encrypted, and opens here with the same PIN.
      On a computer already in use it is added beside the household here; nothing is replaced.
    </p>
    <fieldset>
      <legend>How</legend>
      <label class="check"><input type="radio" name="mv-way" value="wifi" bind:group={way} /> Wi-Fi (both computers on the same network)</label>
      <label class="check"><input type="radio" name="mv-way" value="bluetooth" bind:group={way} /> Bluetooth (the two computers paired once in Windows)</label>
      <label class="check"><input type="radio" name="mv-way" value="usb" bind:group={way} /> USB stick (the file the old computer saved)</label>
    </fieldset>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row">
      <button type="button" class="primary" onclick={start}>{way === 'usb' ? 'Choose the file on the stick…' : 'Start'}</button>
      <button type="button" onclick={oncancel}>Back</button>
    </div>
  {:else}
    <p>On the old computer: <strong>Settings › Move to a new device</strong>, choose {way === 'wifi' ? 'Wi-Fi' : 'Bluetooth'}, and type this code:</p>
    <p class="code" aria-label="Code {code.split('').join(' ')}">{spaced(code)}</p>
    <p role="status" aria-live="polite">{prog?.text ?? 'Waiting for the old computer…'}{#if prog?.phase === 'moving'} ({pct}%){/if}</p>
    {#if prog?.phase === 'moving'}<progress max="100" value={pct} aria-label="Received">{pct}%</progress>{/if}
    <div class="row">
      {#if prog?.phase === 'failed' || prog?.phase === 'stopped'}
        <button type="button" class="primary" onclick={start}>Try again</button>
      {/if}
      <button type="button" onclick={stop}>Stop</button>
    </div>
  {/if}
{:else}
  <form onsubmit={open}>
    <p role="status">{path ? 'The file is chosen.' : 'The household is here, still encrypted.'} Open it:</p>
    {#if !byRecovery}
      <PinField id="mv-pin" label="The household's PIN from the old device" bind:value={secret} autofocus />
    {:else}
      <div class="field">
        <label for="mv-rec">Recovery key</label>
        <input id="mv-rec" type="text" bind:value={secret} autocomplete="off" spellcheck="false" />
      </div>
      <PinField id="mv-new" label="New PIN" bind:value={pin} autocomplete="new-password" hint="At least {MIN_PIN_CHARS} characters." />
      <PinField id="mv-new2" label="New PIN again" bind:value={pin2} autocomplete="new-password" />
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row">
      <button type="submit" class="primary" disabled={busy}>{busy ? 'Opening…' : 'Open it'}</button>
      <button type="button" class="linkish" onclick={() => ((byRecovery = !byRecovery), (secret = ''), (error = ''))}>
        {byRecovery ? 'Use the PIN instead' : 'Forgot the PIN? Use the recovery key'}
      </button>
      <button type="button" onclick={oncancel}>Back</button>
    </div>
  </form>
{/if}

<style>
  .code {
    font-size: 2.2rem;
    font-weight: 700;
    letter-spacing: 0.15em;
    margin: 0.5rem 0;
  }
  progress {
    width: 100%;
  }
  .field input {
    width: 100%;
  }
</style>
