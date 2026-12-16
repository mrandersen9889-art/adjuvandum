<!--
  Settings › Backups (Phase 10). Make a backup file for a USB stick, and the restore
  drill: open a backup with the recovery key, check it, and see what it holds, without
  touching the household's data. Restoring itself is on the setup and unlock screens;
  data a restore set aside can be brought back here or there.
-->
<script lang="ts">
  import { api, errorText, today, type BackupState, type BackupSummary } from '../api';
  import { announce } from '../stores/announce.svelte';
  import KeptCopies from './KeptCopies.svelte';

  let { backupsDir = '' }: { backupsDir?: string } = $props();

  let st = $state<BackupState | null>(null);
  const load = () => api.backupState().then((s) => (st = s)).catch(() => {});
  load();

  const day = (iso: string | null) => (iso ? iso.slice(0, 10) : '');
  const daysSince = (iso: string | null) => (iso ? Math.floor((Date.now() - Date.parse(iso)) / 86_400_000) : null);
  const mb = (n: number) => `${(n / 1_048_576).toFixed(1)} MB`;

  // ----- Make a backup -----
  let madeMsg = $state('');
  let madeWarn = $state('');
  let makeErr = $state('');
  let making = $state(false);
  async function make() {
    madeMsg = madeWarn = makeErr = '';
    const on = today();
    const path = await api.chooseBackupSave(`Adjuvandum backup ${on}.adjbackup`);
    if (!path) return;
    making = true;
    try {
      const r = await api.makeBackup(path);
      madeMsg = `Backup saved: ${r.path} (${mb(r.sizeBytes)}).`;
      if (r.sameDrive)
        madeWarn = 'This file is on the same drive as the app, so it would be lost with this computer. Copy it to a USB stick, or make the backup again and choose the stick.';
      announce(madeMsg);
      load();
    } catch (err) {
      makeErr = errorText(err);
    } finally {
      making = false;
    }
  }

  // ----- The restore drill -----
  let drillPath = $state('');
  let drillKey = $state('');
  let drillErr = $state('');
  let checking = $state(false);
  let result = $state<BackupSummary | null>(null);
  async function chooseDrill() {
    drillErr = '';
    const p = await api.chooseBackupOpen();
    if (p) drillPath = p;
  }
  async function check(e: SubmitEvent) {
    e.preventDefault();
    drillErr = '';
    result = null;
    if (!drillPath) return (drillErr = 'Choose the backup file first.');
    if (!drillKey.trim()) return (drillErr = 'Type the recovery key.');
    checking = true;
    try {
      result = await api.checkBackup(drillPath, drillKey);
      drillKey = '';
      announce('The backup opened with the recovery key and passed every check.');
      load();
    } catch (err) {
      drillErr = errorText(err);
    } finally {
      checking = false;
    }
  }
  const SCHEMA: Record<BackupSummary['schema'], string> = {
    same: 'Made by this version of Adjuvandum.',
    older: 'Made by an older version; it is brought up to date when restored.',
    newer: 'Made by a newer version of Adjuvandum: install that version before restoring it.',
  };
</script>

<section class="card" aria-labelledby="bk-h">
  <h2 id="bk-h">Backups</h2>
  <p>
    A <strong>backup file</strong> holds everything the household entered, photos and the household key included,
    encrypted. It opens only with the recovery key. Keep it on a USB stick <strong>away from this computer</strong>:
    a fire, theft or a dead laptop takes the copies inside it too.
  </p>

  <h3>Make a backup</h3>
  {#if st}
    <p class="hint">
      {#if st.lastMade}
        Last backup {day(st.lastMade)}{st.lastPlace ? `, to ${st.lastPlace}` : ''}.
        {#if (daysSince(st.lastMade) ?? 0) > 90}<strong>That is more than three months ago.</strong>{/if}
      {:else}
        No backup file made yet.
      {/if}
    </p>
  {/if}
  <button type="button" class="primary" onclick={make} disabled={making}>{making ? 'Saving…' : 'Make a backup…'}</button>
  {#if madeMsg}<p class="success" role="status">{madeMsg}</p>{/if}
  {#if madeWarn}<p class="error" role="alert">{madeWarn}</p>{/if}
  {#if makeErr}<p class="error" role="alert">{makeErr}</p>{/if}

  <h3>Check a backup (the restore drill)</h3>
  <p class="hint">
    Proves the backup and the printed recovery key work together, before the day they are needed. It opens a scratch
    copy, checks every page, and counts what it holds. Your data here is not changed. The spring and fall reviews
    remind you.
  </p>
  {#if st?.lastDrill}<p class="hint">Last checked {day(st.lastDrill)}: {st.drillSummary}.</p>{/if}
  <form onsubmit={check}>
    <div class="field">
      <span class="label" id="bk-file-l">Backup file</span>
      <button type="button" onclick={chooseDrill} aria-describedby="bk-file-l bk-file">Choose the backup file…</button>
      <span class="hint" id="bk-file">{drillPath || 'None chosen yet.'}</span>
    </div>
    <div class="field">
      <label for="bk-rec">Recovery key</label>
      <input id="bk-rec" type="text" bind:value={drillKey} autocomplete="off" spellcheck="false" aria-describedby="bk-rec-h" />
      <span class="hint" id="bk-rec-h">Type it from the printout, not from memory: that is part of the drill.</span>
    </div>
    {#if drillErr}<p class="error" role="alert">{drillErr}</p>{/if}
    <button type="submit" disabled={checking}>{checking ? 'Checking…' : 'Check the backup'}</button>
  </form>
  {#if result}
    <div class="result" role="status">
      <p class="success">The backup opened with the recovery key and passed every check.</p>
      <ul>
        <li>Made {result.made.replace('T', ' ').replace('Z', ' UTC')}. {SCHEMA[result.schema]}</li>
        <li>{result.people} people, {result.products} items with {result.lots} lots, {result.photos} photos, {result.guides} of your own guides.</li>
        <li>Newest change in it: {result.lastChange ? result.lastChange.replace('T', ' ').replace('Z', ' UTC') : 'none'}.</li>
        <li>Size {mb(result.sizeBytes)}.</li>
      </ul>
    </div>
  {/if}

  <h3>Bring back replaced data</h3>
  <KeptCopies onbrought={() => location.reload()} />

  <h3>Copies made when the app closes</h3>
  <p class="hint">
    Each time the app closes, an encrypted copy goes to <code>{backupsDir || '…'}</code>; the newest 7 are kept. They
    guard against a mistake or a damaged file, not a lost computer. Any of them can be checked or restored the same
    way (choose the <code>.db</code> file).
  </p>
</section>

<style>
  .label {
    font-weight: 700;
    display: block;
  }
  .field input {
    width: 100%;
    max-width: 32rem;
  }
  .field .hint {
    display: block;
  }
  code {
    word-break: break-all;
  }
  .result ul {
    margin: 0.25rem 0 0;
  }
</style>
