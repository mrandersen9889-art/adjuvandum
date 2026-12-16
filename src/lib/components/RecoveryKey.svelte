<!--
  Shows a newly made recovery key, prints it, then asks the person to type two
  of its groups back so we know it was really written down or printed.
  Used by first-time setup and by Settings > New recovery key.
-->
<script lang="ts">
  import { normalizeGroup, autofocus } from '../actions';
  import { today as localToday } from '../api';

  let {
    recoveryKey,
    onconfirmed,
    oncancel,
    busy = false,
    showTitle = true,
    level = 2,
  }: {
    recoveryKey: string;
    onconfirmed: () => void;
    oncancel?: () => void;
    busy?: boolean;
    /** Off when the surrounding screen's heading already says "recovery key". */
    showTitle?: boolean;
    /** Heading level, so headings nest correctly wherever this is placed. */
    level?: 2 | 3 | 4;
  } = $props();
  const tag = $derived(`h${level}`);

  const groups = $derived(recoveryKey.split('-'));
  let stage = $state<'show' | 'confirm'>('show');
  let saved = $state(false);

  // Two different groups to type back, chosen at random.
  const picks = (() => {
    const a = Math.floor(Math.random() * 8);
    let b = Math.floor(Math.random() * 7);
    if (b >= a) b += 1;
    return [Math.min(a, b), Math.max(a, b)];
  })();
  let typed = $state(['', '']);
  let error = $state('');

  const today = localToday();

  function check(e: SubmitEvent) {
    e.preventDefault();
    const ok = picks.every((g, i) => normalizeGroup(typed[i]) === groups[g]);
    if (ok) {
      error = '';
      onconfirmed();
    } else {
      error = 'Those groups do not match the key. Check your printout and try again.';
    }
  }
</script>

{#if stage === 'show'}
  <section aria-label={showTitle ? undefined : 'Your recovery key'} aria-labelledby={showTitle ? 'rk-heading' : undefined}>
    {#if showTitle}<svelte:element this={tag} id="rk-heading">Your recovery key</svelte:element>{/if}
    <p>
      This key is the <strong>only</strong> way back in if the PIN is forgotten. Print it, or write it down
      clearly, and keep it somewhere safe and away from this laptop. You can print more than one copy.
    </p>
    <p class="hint">
      Lost a copy? While the app is unlocked you can make a new key at any time in Settings, Security. The old one
      then stops working.
    </p>

    <div class="print-sheet">
      <p class="print-only print-title">Adjuvandum recovery key</p>
      <ol class="groups" aria-label="Recovery key, 8 groups of 4 characters">
        {#each groups as g, i (i)}
          <li><span class="num" aria-hidden="true">{i + 1}</span><span class="g">{g.split('').join(' ')}</span></li>
        {/each}
      </ol>
      <div class="print-only">
        <p>Made {today}. It uses only the letters A to Z and the digits 2 to 7, so an O is always the letter O.</p>
        <p>
          Keep this somewhere safe, away from the laptop. Anyone who has this key and the laptop can open the
          household's records. To use it: open Adjuvandum, choose "Forgot PIN?", type this key, then choose a new
          PIN.
        </p>
      </div>
    </div>

    <div class="row">
      <button type="button" class="primary" onclick={() => window.print()}>Print recovery key</button>
    </div>
    <p>
      <label class="check">
        <input type="checkbox" bind:checked={saved} />
        I have printed or written down this key
      </label>
    </p>
    <div class="row">
      {#if oncancel}<button type="button" onclick={oncancel}>Cancel</button>{/if}
      <button type="button" class="primary" disabled={!saved} onclick={() => (stage = 'confirm')}>Continue</button>
    </div>
  </section>
{:else}
  <form onsubmit={check} aria-labelledby="rk-confirm-heading">
    <svelte:element this={tag} id="rk-confirm-heading">Check your copy</svelte:element>
    <p>Type two groups from your printed or written key, to make sure it was saved correctly.</p>
    {#each picks as g, i (g)}
      <div class="field">
        <label for="rk-group-{i}">Group {g + 1}</label>
        {#if i === 0}
          <input id="rk-group-{i}" type="text" bind:value={typed[i]} autocomplete="off" spellcheck="false" maxlength="9" use:autofocus />
        {:else}
          <input id="rk-group-{i}" type="text" bind:value={typed[i]} autocomplete="off" spellcheck="false" maxlength="9" />
        {/if}
      </div>
    {/each}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row">
      <button type="button" onclick={() => (stage = 'show')}>Show the key again</button>
      <button type="submit" class="primary" disabled={busy}>{busy ? 'Saving…' : 'Confirm'}</button>
    </div>
  </form>
{/if}

<style>
  .groups {
    list-style: none;
    padding: 1rem;
    margin: 1rem 0;
    display: grid;
    grid-template-columns: repeat(4, max-content);
    gap: 0.75rem 1.75rem;
    background: var(--surface-2);
    border: 2px dashed var(--accent);
    border-radius: 0.4rem;
    width: max-content;
    max-width: 100%;
  }
  .groups li {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
  }
  .num {
    color: var(--text-muted);
    font-size: 0.8rem;
  }
  .g {
    font-size: 1.6rem;
    font-weight: 700;
    letter-spacing: 0.08em;
  }
  .check {
    display: inline-flex;
    gap: 0.5rem;
    align-items: center;
  }
  .check input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--accent);
  }
  .print-only {
    display: none;
  }

  @media print {
    :global(body *) {
      visibility: hidden;
    }
    .print-sheet,
    .print-sheet :global(*) {
      visibility: visible;
    }
    .print-sheet {
      position: absolute;
      inset: 0 auto auto 0;
      padding: 2rem;
      color: #000;
    }
    .print-only {
      display: block;
    }
    .print-title {
      font-size: 1.6rem;
      font-weight: 700;
    }
    .groups {
      background: #fff;
      border: 2px solid #000;
    }
    .num {
      color: #000;
    }
  }
</style>
