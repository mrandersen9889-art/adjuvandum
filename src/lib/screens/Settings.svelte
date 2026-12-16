<!--
  Settings: appearance and text size, security (lock, change PIN, new recovery
  key), data and backups (CSV export), thresholds (batch A), and the keyboard
  shortcut list.
-->
<script lang="ts">
  import { api, errorText, MIN_PIN_CHARS, type AppInfo, type ChangeRow } from '../api';
  import PinField from '../components/PinField.svelte';
  import RecoveryKey from '../components/RecoveryKey.svelte';
  import ThresholdsCard from '../components/ThresholdsCard.svelte';
  import WhereCard from '../components/WhereCard.svelte';
  import CurrencyCard from '../components/CurrencyCard.svelte';
  import TableFirearms from '../components/TableFirearms.svelte';
  import BackupCard from '../components/BackupCard.svelte';
  import HouseholdNameCard from '../components/HouseholdNameCard.svelte';
  import MoveSendCard from '../components/MoveSendCard.svelte';
  import MotionSoundCard from '../components/MotionSoundCard.svelte';
  import DataUpdatesCard from '../components/DataUpdatesCard.svelte';
  import { ackCheck } from '../stores/ack.svelte';
  import { prefs, setTheme, setContrast, setTextScale, TEXT_MIN, TEXT_MAX, TEXT_STEP, type ThemePref, type ContrastPref } from '../stores/prefs.svelte';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';
  import { exportChangeLogInteractive } from '../tasks';

  let { onlock }: { onlock: () => void } = $props();

  let info = $state<AppInfo | null>(null);
  let changes = $state<ChangeRow[]>([]);
  const refresh = () => api.recentChanges(10).then((r) => (changes = r)).catch(() => {});
  api.appInfo().then((i) => (info = i)).catch(() => {});
  refresh();

  const THEMES: [ThemePref, string][] = [
    ['system', 'Follow Windows'],
    ['dark', 'Dark'],
    ['light', 'Light'],
  ];
  const CONTRASTS: [ContrastPref, string][] = [
    ['system', 'Follow Windows'],
    ['normal', 'Standard'],
    ['high', 'High contrast'],
  ];

  // ----- Before you begin, again -----
  async function reviewUnderstandings() {
    await api.reviewAcknowledgments();
    ackCheck.n++;
  }

  // ----- Change PIN -----
  let curPin = $state('');
  let newPin = $state('');
  let newPin2 = $state('');
  let pinMsg = $state('');
  let pinErr = $state('');
  let pinBusy = $state(false);

  async function changePin(e: SubmitEvent) {
    e.preventDefault();
    pinMsg = pinErr = '';
    if (newPin.length < MIN_PIN_CHARS) return (pinErr = `The new PIN must be at least ${MIN_PIN_CHARS} characters.`);
    if (newPin !== newPin2) return (pinErr = 'The two new PINs do not match.');
    pinBusy = true;
    try {
      await api.changePin(curPin, newPin);
      curPin = newPin = newPin2 = '';
      pinMsg = 'PIN changed. Use the new PIN next time you unlock.';
      refresh();
    } catch (err) {
      pinErr = errorText(err);
    } finally {
      pinBusy = false;
    }
  }

  // ----- New recovery key -----
  let rkStage = $state<'idle' | 'pin' | 'show' | 'done'>('idle');
  let rkPin = $state('');
  let rkKey = $state('');
  let rkErr = $state('');
  let rkBusy = $state(false);

  async function startRecovery(e: SubmitEvent) {
    e.preventDefault();
    rkErr = '';
    rkBusy = true;
    try {
      rkKey = await api.beginNewRecoveryKey(rkPin);
      rkPin = '';
      rkStage = 'show';
    } catch (err) {
      rkErr = errorText(err);
    } finally {
      rkBusy = false;
    }
  }
  async function confirmRecovery() {
    rkBusy = true;
    try {
      await api.confirmNewRecoveryKey();
      rkKey = '';
      rkStage = 'done';
      announce('New recovery key saved. The old one no longer works.');
      refresh();
    } catch (err) {
      rkErr = errorText(err);
    } finally {
      rkBusy = false;
    }
  }
  async function cancelRecovery() {
    await api.cancelNewRecoveryKey().catch(() => {});
    rkKey = rkPin = '';
    rkStage = 'idle';
  }

  // ----- Export -----
  let exportMsg = $state('');
  let exportErr = $state('');
  async function exportLog() {
    exportMsg = exportErr = '';
    try {
      const msg = await exportChangeLogInteractive();
      if (msg) {
        exportMsg = msg;
        refresh();
      }
    } catch (err) {
      exportErr = errorText(err);
    }
  }
</script>

<h1 id="screen-title" tabindex="-1">Settings</h1>

<!-- Three groups (author, 2026-12-03): what the household is, keeping it safe, how it looks. -->
<h2 class="group">The household</h2>
<p class="hint group-hint">Where you live, your currency, the warning levels, and the understandings.</p>

<WhereCard />

<CurrencyCard />

<ThresholdsCard />

<TableFirearms />

<section class="card" aria-labelledby="byb-h">
  <h2 id="byb-h">Before you begin</h2>
  <p class="hint">The understandings asked after setup and after each major update. Read and tick them again at any time; nothing else changes.</p>
  <button type="button" onclick={reviewUnderstandings}>Read the understandings again</button>
</section>

<h2 class="group">Safekeeping</h2>
<p class="hint group-hint">The PIN and recovery key, backups, exports, and newer public data.</p>

<section class="card" aria-labelledby="security-h">
  <h2 id="security-h">Security</h2>
  <p>The whole database is encrypted. It opens only with your PIN or your printed recovery key.</p>
  <button type="button" onclick={onlock}>Lock now</button>

  <form onsubmit={changePin} aria-labelledby="change-pin-h" class="sub">
    <h3 id="change-pin-h">Change PIN</h3>
    <PinField id="cur-pin" label="Current PIN" bind:value={curPin} />
    <PinField id="new-pin" label="New PIN" bind:value={newPin} autocomplete="new-password" hint="At least {MIN_PIN_CHARS} characters. Letters, numbers and symbols are all allowed." />
    <PinField id="new-pin-2" label="New PIN again" bind:value={newPin2} autocomplete="new-password" />
    {#if pinErr}<p class="error" role="alert">{pinErr}</p>{/if}
    {#if pinMsg}<p class="success" role="status">{pinMsg}</p>{/if}
    <button type="submit" class="primary" disabled={pinBusy}>{pinBusy ? 'Changing…' : 'Change PIN'}</button>
  </form>

  <div class="sub" aria-labelledby="rk-h" role="group">
    <h3 id="rk-h">Recovery key</h3>
    {#if rkStage === 'idle' || rkStage === 'done'}
      <p>
        If your printed recovery key is lost or damaged, make a new one. The old key stops working as soon as the new
        one is confirmed.
      </p>
      {#if rkStage === 'done'}<p class="success" role="status">New recovery key saved. The old one no longer works.</p>{/if}
      <button type="button" onclick={() => (rkStage = 'pin')}>Make a new recovery key</button>
    {:else if rkStage === 'pin'}
      <form onsubmit={startRecovery}>
        <PinField id="rk-pin" label="Enter your PIN to continue" bind:value={rkPin} autofocus />
        {#if rkErr}<p class="error" role="alert">{rkErr}</p>{/if}
        <div class="row">
          <button type="button" onclick={cancelRecovery}>Cancel</button>
          <button type="submit" class="primary" disabled={rkBusy}>{rkBusy ? 'Checking…' : 'Continue'}</button>
        </div>
      </form>
    {:else if rkStage === 'show'}
      <RecoveryKey recoveryKey={rkKey} onconfirmed={confirmRecovery} oncancel={cancelRecovery} busy={rkBusy} showTitle={false} level={4} />
      {#if rkErr}<p class="error" role="alert">{rkErr}</p>{/if}
    {/if}
  </div>
</section>

<HouseholdNameCard />
<MoveSendCard />
<BackupCard backupsDir={info?.backupsDir ?? ''} />

<section class="card" aria-labelledby="data-h">
  <h2 id="data-h">Data and exports</h2>
  <dl>
    <dt>Data folder</dt>
    <dd><code>{info?.dataDir ?? '…'}</code></dd>

  </dl>

  <h3>Export</h3>
  <p>
    Exports are plain CSV files (UTF-8, ISO dates) that open in Excel, Numbers or Python.
    <strong>They are not encrypted</strong>, so keep them somewhere safe.
  </p>
  <button type="button" onclick={exportLog}>Export change history (CSV)</button>
  {#if exportMsg}<p class="success" role="status">{exportMsg}</p>{/if}
  {#if exportErr}<p class="error" role="alert">{exportErr}</p>{/if}

  <h3>Recent changes</h3>
  {#if changes.length}
    <table>
      <caption class="sr-only">The 10 most recent changes</caption>
      <thead><tr><th scope="col">When (UTC)</th><th scope="col">What</th></tr></thead>
      <tbody>
        {#each changes as c, i (i)}
          <tr><td><time datetime={c.occurred_at}>{c.occurred_at.replace('T', ' ').replace('Z', '')}</time></td><td>{c.summary}</td></tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p class="hint">No changes recorded yet.</p>
  {/if}
</section>

<DataUpdatesCard />

<h2 class="group">Look and feel</h2>
<p class="hint group-hint">How the app looks, moves and sounds, and the keys that work everywhere.</p>

<section class="card" aria-labelledby="appearance-h">
  <h2 id="appearance-h">Appearance</h2>
  <fieldset>
    <legend>Theme</legend>
    {#each THEMES as [value, label] (value)}
      <label class="radio">
        <input type="radio" name="theme" {value} checked={prefs.theme === value} onchange={() => setTheme(value)} />
        {label}
      </label>
    {/each}
  </fieldset>
  <fieldset>
    <legend>Contrast</legend>
    {#each CONTRASTS as [value, label] (value)}
      <label class="radio">
        <input type="radio" name="contrast" {value} checked={prefs.contrast === value} onchange={() => setContrast(value)} />
        {label}
      </label>
    {/each}
  </fieldset>
  <div class="field">
    <label for="text-size">Text size: <output for="text-size">{prefs.textScale}%</output></label>
    <input
      id="text-size"
      type="range"
      min={TEXT_MIN}
      max={TEXT_MAX}
      step={TEXT_STEP}
      value={prefs.textScale}
      aria-valuetext="{prefs.textScale} percent"
      oninput={(e) => setTextScale(Number(e.currentTarget.value))}
    />
    <span class="hint">Also <kbd>Ctrl</kbd>+<kbd>=</kbd> larger, <kbd>Ctrl</kbd>+<kbd>-</kbd> smaller, <kbd>Ctrl</kbd>+<kbd>0</kbd> reset.</span>
  </div>
</section>

<MotionSoundCard />

<section class="card" aria-labelledby="keys-h">
  <h2 id="keys-h">Keyboard shortcuts</h2>
  <table>
    <caption class="sr-only">Keyboard shortcuts</caption>
    <thead><tr><th scope="col">Keys</th><th scope="col">Does</th></tr></thead>
    <tbody>
      <tr><td><kbd>Ctrl</kbd>+<kbd>K</kbd></td><td>Search screens and actions</td></tr>
      <tr><td><kbd>Ctrl</kbd>+<kbd>L</kbd></td><td>Lock the app</td></tr>
      <tr><td><kbd>Ctrl</kbd>+<kbd>=</kbd> / <kbd>-</kbd> / <kbd>0</kbd></td><td>Larger, smaller, reset text size</td></tr>
      <tr><td><kbd>Alt</kbd>+<kbd>←</kbd></td><td>Back to the previous screen</td></tr>
      <tr><td><kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd></td><td>Next / previous control</td></tr>
      <tr><td><kbd>Esc</kbd></td><td>Close search</td></tr>
    </tbody>
  </table>
</section>

<button type="button" onclick={() => go('about')}>About Adjuvandum</button>

<style>
  .group {
    margin: 2rem 0 0.25rem;
  }
  .group-hint {
    margin-top: 0;
  }
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0 0 1rem;
    padding: 0.5rem 1rem 0.75rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .radio {
    font-weight: 400;
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
  }
  .radio input {
    width: 1.15rem;
    height: 1.15rem;
    accent-color: var(--accent);
  }
  input[type='range'] {
    width: 100%;
    max-width: 24rem;
  }
  .sub {
    margin-top: 1.5rem;
    padding-top: 1rem;
    border-top: 1px solid var(--divider);
  }
  dl {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.4rem 1.5rem;
  }
  dt {
    font-weight: 700;
  }
  dd {
    margin: 0;
  }
  code {
    word-break: break-all;
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th,
  td {
    text-align: left;
    padding: 0.35rem 0.6rem;
    border-bottom: 1px solid var(--divider);
    vertical-align: top;
  }
  thead th {
    color: var(--text-muted);
  }
</style>
