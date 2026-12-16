<!--
  Settings › Move to a new device (author, 2026-12-10: "the transfer options sit in the old device's Settings").
  Wi-Fi or Bluetooth: type the code the new computer shows, and the household's encrypted file goes to it. USB
  stick: save the same file. Then this computer asks whether to keep its copy; "Keep a copy" is the default.
  (src-tauri/src/moving.rs)
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, errorText, type MoveProgress, type MoveWay } from '../api';
  import PinField from './PinField.svelte';
  import { announce } from '../stores/announce.svelte';

  let way = $state<MoveWay | 'usb'>('wifi');
  let code = $state('');
  let prog = $state<MoveProgress | null>(null);
  let sending = $state(false);
  let sent = $state(false);
  let removing = $state(false);
  let pin = $state('');
  let error = $state('');

  let unlisten: (() => void) | null = null;
  api.onMoveProgress((p) => {
    prog = p;
    if (p.phase === 'done') {
      sent = true;
      sending = false;
    } else if (p.phase === 'failed' || p.phase === 'stopped') sending = false;
  }).then((u) => (unlisten = u));
  onDestroy(() => {
    unlisten?.();
    if (sending || sent) api.moveStop().catch(() => {});
  });

  async function send(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (way === 'usb') {
      const path = await api.chooseBackupSave('Adjuvandum move.adjbackup');
      if (!path) return;
      try {
        await api.makeBackup(path);
        prog = { phase: 'done', text: 'Saved to the stick. On the new computer: Upload Data from Old Device › USB stick.', bytes: 0, total: 0, file: path };
        sent = true;
      } catch (x) {
        error = errorText(x);
      }
      return;
    }
    try {
      prog = null;
      sending = true;
      await api.moveSendStart(way, code);
    } catch (x) {
      sending = false;
      error = errorText(x);
    }
  }
  async function stop() {
    await api.moveStop().catch(() => {});
    sending = false;
  }
  function keep() {
    api.moveStop().catch(() => {});
    sent = false;
    removing = false;
    code = '';
    announce('Kept: the household stays on this computer too.');
  }
  async function remove(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    try {
      await api.moveRemoveHere(pin);
      pin = '';
    } catch (x) {
      error = errorText(x);
    }
  }
  const pct = $derived(prog && prog.total ? Math.round((prog.bytes / prog.total) * 100) : 0);
</script>

<section class="card" aria-labelledby="mvs-h">
  <h2 id="mvs-h">Move to a new device</h2>
  <p class="hint">
    Bring this household to another computer. On the new one, press <strong>Upload Data from Old Device</strong> at sign-in. What goes is the household's encrypted file:
    nobody who catches it can open it without the PIN or the recovery key, and the code makes sure it goes only to the computer in front of you.
  </p>
  {#if sent}
    <div class="confirm" role="alertdialog" aria-labelledby="mvs-k-h" aria-describedby="mvs-k-d">
      <h3 id="mvs-k-h">Keep a copy on this computer?</h3>
      <p id="mvs-k-d">{prog?.text} Keeping a copy is safest until you have opened it on the new computer.</p>
      {#if !removing}
        <div class="row">
          <!-- svelte-ignore a11y_autofocus -->
          <button type="button" class="primary" onclick={keep} autofocus>Keep a copy</button>
          <button type="button" onclick={() => (removing = true)}>Remove it from this computer…</button>
        </div>
      {:else}
        <form onsubmit={remove}>
          <p class="warn">This household's data, its PIN and its backups on this computer are removed. Other households on this computer stay.</p>
          <PinField id="mvs-pin" label="This household's PIN, to remove it" bind:value={pin} autofocus />
          {#if error}<p class="error" role="alert">{error}</p>{/if}
          <div class="row">
            <button type="button" class="primary" onclick={keep}>Keep a copy</button>
            <button type="submit">Remove it from this computer</button>
          </div>
        </form>
      {/if}
    </div>
  {:else}
    <form onsubmit={send}>
      <fieldset>
        <legend>How</legend>
        <label class="check"><input type="radio" name="mvs-way" value="wifi" bind:group={way} /> Wi-Fi (both computers on the same network)</label>
        <label class="check"><input type="radio" name="mvs-way" value="bluetooth" bind:group={way} /> Bluetooth (the two computers paired once in Windows)</label>
        <label class="check"><input type="radio" name="mvs-way" value="usb" bind:group={way} /> USB stick</label>
      </fieldset>
      {#if way !== 'usb'}
        <div class="field">
          <label for="mvs-code">Code shown on the new computer</label>
          <input id="mvs-code" type="text" inputmode="numeric" bind:value={code} autocomplete="off" maxlength="7" />
        </div>
      {/if}
      {#if prog && !sent}<p role="status" aria-live="polite">{prog.text}{#if prog.phase === 'moving'} ({pct}%){/if}</p>{/if}
      {#if prog?.phase === 'moving'}<progress max="100" value={pct} aria-label="Sent">{pct}%</progress>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row">
        {#if sending}
          <button type="button" onclick={stop}>Stop</button>
        {:else}
          <button type="submit" class="primary">{way === 'usb' ? 'Save it to the stick…' : 'Send'}</button>
        {/if}
      </div>
    </form>
  {/if}
</section>

<style>
  progress {
    width: 100%;
  }
</style>
