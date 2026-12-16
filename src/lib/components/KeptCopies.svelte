<!--
  Bring back the data a restore replaced (2026-12-03, after the author's restore test on
  laptop 2 set "Testy Family" aside without a way back). Lists backups\before-restore,
  newest first. Step 1: the copy's old PIN or recovery key shows whose it is and what it
  holds. Step 2: bring it back; the data here now is set aside in its turn, so this can be
  undone the same way. Used on the unlock screen and in Settings › Backups.
-->
<script lang="ts">
  import { api, errorText, type BackupSummary, type KeptCopy, type Status } from '../api';
  import PinField from './PinField.svelte';

  let { onbrought, compact = false }: { onbrought: (s: Status) => void; compact?: boolean } = $props();

  let copies = $state<KeptCopy[] | null>(null);
  api.keptCopies().then((c) => (copies = c)).catch(() => (copies = []));

  let chosen = $state<string | null>(null);
  let secret = $state('');
  let summary = $state<BackupSummary | null>(null);
  let error = $state('');
  let busy = $state(false);

  const when = (iso: string) => {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
  };
  const mb = (n: number) => `${(n / 1_048_576).toFixed(1)} MB`;

  function choose(stamp: string) {
    chosen = stamp;
    secret = '';
    summary = null;
    error = '';
  }

  async function check(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (!chosen) return;
    if (!secret.trim()) return (error = 'Type the PIN this household used before the restore, or its recovery key.');
    busy = true;
    try {
      summary = await api.checkKept(chosen, secret);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function bringBack() {
    if (!chosen) return;
    error = '';
    busy = true;
    try {
      const s = await api.bringBackKept(chosen, secret);
      secret = '';
      onbrought(s);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }
</script>

{#if copies === null}
  <p class="hint">Looking…</p>
{:else if copies.length === 0}
  <p class="hint">No restore has replaced any data on this computer.</p>
{:else}
  {#if !compact}
    <p>
      Each time a restore replaced the household on this computer, its data was set aside here. Bring one back with
      the <strong>PIN it used before</strong> (or its recovery key). What is here now is set aside in its turn, so
      nothing is lost either way.
    </p>
  {/if}
  <ul class="copies">
    {#each copies as c (c.stamp)}
      <li>
        <span>Set aside {when(c.replaced)} · {mb(c.sizeBytes)}</span>
        <button type="button" onclick={() => choose(c.stamp)} aria-pressed={chosen === c.stamp}>
          {chosen === c.stamp ? 'Chosen' : 'Choose'}
        </button>
      </li>
    {/each}
  </ul>

  {#if chosen && !summary}
    <form onsubmit={check}>
      <PinField
        id="kept-secret"
        label="Its old PIN or recovery key"
        bind:value={secret}
        autocomplete="off"
        hint="The PIN this household unlocked with before the restore. The printed recovery key works too."
      />
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <button type="submit" disabled={busy}>{busy ? 'Opening…' : 'Show whose it is'}</button>
    </form>
  {/if}

  {#if summary}
    <div class="result" role="status">
      <p>
        This is <strong>{summary.household ?? 'a household with no name set'}</strong>: {summary.people} people,
        {summary.products} items, {summary.photos} photos. Newest change {summary.lastChange ? when(summary.lastChange) : 'none'}.
      </p>
      <p class="warn">
        Bringing it back puts it in place of the household on this computer now. That one is set aside here, and can be
        brought back the same way with its own PIN. Afterwards, unlock with <strong>{summary.household ?? 'this household'}'s old PIN</strong>.
      </p>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row">
        <button type="button" onclick={() => choose(chosen!)}>Back</button>
        <button type="button" class="primary" onclick={bringBack} disabled={busy}>
          {busy ? 'Bringing back…' : `Bring back ${summary.household ?? 'this household'}`}
        </button>
      </div>
    </div>
  {/if}
{/if}

<style>
  .copies {
    list-style: none;
    padding: 0;
    margin: 0.5rem 0;
  }
  .copies li {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    justify-content: space-between;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .warn {
    border-left: 0.3rem solid var(--accent);
    padding-left: 0.6rem;
  }
</style>
