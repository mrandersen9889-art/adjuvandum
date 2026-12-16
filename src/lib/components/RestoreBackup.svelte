<!--
  Restore from a backup (Phase 10): on first launch (a new or rebuilt computer) and on
  the unlock screen. The backup file, the recovery key that was current when it was
  made, and a new PIN. The backend checks every page before anything is replaced, and
  keeps whatever it replaces in backups\before-restore.
-->
<script lang="ts">
  import { api, errorText, MIN_PIN_CHARS, type BackupSummary, type Status } from '../api';
  import PinField from './PinField.svelte';

  let { replaces = false, onrestored, oncancel }: { replaces?: boolean; onrestored: (s: Status) => void; oncancel: () => void } = $props();

  let path = $state('');
  let recovery = $state('');
  let pin = $state('');
  let pin2 = $state('');
  let error = $state('');
  let busy = $state(false);

  async function choose() {
    error = '';
    const p = await api.chooseBackupOpen();
    if (p) path = p;
  }

  async function restore(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (!path) return (error = 'Choose the backup file first.');
    if (!recovery.trim()) return (error = 'Type the recovery key.');
    if (pin.length < MIN_PIN_CHARS) return (error = `The new PIN must be at least ${MIN_PIN_CHARS} characters.`);
    if (pin !== pin2) return (error = 'The two new PINs do not match.');
    busy = true;
    try {
      // First say whose backup it is and ask, before anything is replaced (2026-12-03).
      preview = await api.previewBackup(path, recovery);
      if (!replaces) await go();
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  let preview = $state<BackupSummary | null>(null);
  const when = (iso: string) => {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
  };

  async function go() {
    error = '';
    busy = true;
    try {
      const s = await api.restoreBackup(path, recovery, pin);
      recovery = pin = pin2 = '';
      onrestored(s);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }
</script>

{#if preview && replaces}
  <div class="confirm" role="alertdialog" aria-labelledby="rb-c-h" aria-describedby="rb-c-what rb-c-warn">
    <h2 id="rb-c-h">Replace the household on this computer?</h2>
    <p id="rb-c-what">
      The backup is <strong>{preview.household ?? 'a household with no name set'}</strong>, made {when(preview.made)}:
      {preview.people} people, {preview.products} items, {preview.photos} photos.
    </p>
    <p class="warn" id="rb-c-warn">
      The household on this computer now will be <strong>set aside, not deleted</strong>. To get it back later: the
      unlock screen's <strong>Bring back replaced data</strong>, or Settings › Backups, with the PIN it uses now.
    </p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row">
      <button type="button" onclick={() => ((preview = null), (error = ''))}>No, go back</button>
      <button type="button" class="primary" onclick={go} disabled={busy}>
        {busy ? 'Restoring…' : `Yes, replace it with ${preview.household ?? 'the backup'}`}
      </button>
    </div>
  </div>
{:else}
<form onsubmit={restore} aria-labelledby="screen-title">
  <p>
    Bring back the household's data from a backup file: one made with <strong>Settings › Make a backup</strong>, usually
    kept on a USB stick.
  </p>
  {#if replaces}
    <p class="warn">
      This replaces the household on this computer with the backup's. You will be asked first, and the household here
      now is set aside, not deleted.
    </p>
  {/if}
  <div class="field">
    <span class="label" id="rb-file-l">Backup file</span>
    <div class="row">
      <button type="button" onclick={choose} aria-describedby="rb-file-l rb-file">Choose the backup file…</button>
    </div>
    <span class="hint" id="rb-file">{path || 'None chosen yet.'}</span>
  </div>
  <div class="field">
    <label for="rb-rec">Recovery key</label>
    <input id="rb-rec" type="text" bind:value={recovery} autocomplete="off" spellcheck="false" aria-describedby="rb-rec-h" />
    <span class="hint" id="rb-rec-h">The printed key that was current when the backup was made: 8 groups of 4.</span>
  </div>
  <PinField id="rb-pin" label="New PIN" bind:value={pin} autocomplete="new-password" hint="At least {MIN_PIN_CHARS} characters. You will use it to unlock from now on." />
  <PinField id="rb-pin2" label="New PIN again" bind:value={pin2} autocomplete="new-password" />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="row">
    <button type="button" onclick={oncancel}>Back</button>
    <button type="submit" class="primary" disabled={busy}>{busy ? 'Checking…' : replaces ? 'Check the backup' : 'Restore'}</button>
  </div>
</form>
{/if}

<style>
  .field input {
    width: 100%;
  }
  .label {
    font-weight: 700;
    display: block;
  }
  .warn {
    border-left: 0.3rem solid var(--accent);
    padding-left: 0.6rem;
  }
</style>
