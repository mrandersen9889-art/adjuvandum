<!--
  Batch B: the opening window (user decisions 2026-11-23).
  Shown each time the app is unlocked, except in Emergency mode, and again
  from either "!" button. Two lists, critical (red) first, then caution
  (yellow); each line has an Open button that goes where it is dealt with.
  Nothing here can be dismissed: a line leaves only when the thing is dealt
  with. Both lists empty: "All is well. Maintain current discipline."
  A modal: focus moves in on open, Tab stays inside, Escape closes, and focus
  returns to what opened it.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, errorText, type Alert } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { attention } from '../stores/attention.svelte';
  import { go, openGoals, openPerson, openProduct, type ScreenId } from '../stores/nav.svelte';

  let { opening = false, onclose }: { opening?: boolean; onclose: () => void } = $props();

  let box: HTMLDivElement | undefined = $state();
  const opener = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;
  const critical = $derived(attention.data?.critical ?? []);
  const caution = $derived(attention.data?.caution ?? []);

  onMount(async () => {
    await tick();
    box?.querySelector<HTMLElement>('h2')?.focus();
  });

  function close(returnFocus = true) {
    onclose();
    if (returnFocus) queueMicrotask(() => opener?.focus());
  }

  function finish() {
    if (opening) go('dashboard');
    close();
  }

  function open(a: Alert) {
    close(false);
    if (a.kind === 'medicine') go('medicines');
    else if (a.productId) openProduct(a.productId);
    else if (a.goalId) openGoals(a.goalId);
    else if (a.personId) openPerson(a.personId, false);
    else go(a.screen as ScreenId);
  }

  // "We talked with them; the rating still holds." The save refreshes the lists.
  async function reconfirm(a: Alert) {
    try {
      await api.reconfirmTrust(a.personId!);
      announce(`Reconfirmed. ${a.title.replace('Counts as unsure until reconfirmed: ', '')} counts as rated again.`);
      queueMicrotask(() => box?.querySelector<HTMLElement>('h2')?.focus());
    } catch (e) {
      announce(`Could not reconfirm: ${errorText(e)}`);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      finish();
    } else if (e.key === 'Tab' && box) {
      const f = [...box.querySelectorAll<HTMLElement>('button')];
      if (!f.length) return;
      const first = f[0];
      const last = f[f.length - 1];
      if (e.shiftKey && (document.activeElement === first || !box.contains(document.activeElement))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="scrim">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="att-h" bind:this={box}>
    <h2 id="att-h" tabindex="-1">{opening ? 'Before you begin' : 'Needs attention'}</h2>
    {#if !attention.data}
      <p role="status">Loading…</p>
    {:else if !critical.length && !caution.length}
      <p class="well">All is well. Maintain current discipline.</p>
    {:else}
      {#each [{ id: 'critical', label: 'Critical', list: critical }, { id: 'caution', label: 'Caution', list: caution }] as g (g.id)}
        <section class="group {g.id}" aria-labelledby="att-{g.id}">
          <h3 id="att-{g.id}"><span class="mark {g.id}" aria-hidden="true">!</span> {g.label} ({g.list.length})</h3>
          {#if g.list.length}
            <ul>
              {#each g.list as a (a.key)}
                <li>
                  <div>
                    <strong>{a.title}</strong>
                    <span class="detail">{a.detail}</span>
                  </div>
                  <span class="acts">
                    {#if a.reconfirm && a.personId}
                      <button type="button" onclick={() => reconfirm(a)} aria-label="Reconfirmed with them: {a.title.replace('Counts as unsure until reconfirmed: ', '')}">Reconfirmed with them</button>
                    {/if}
                    <button type="button" onclick={() => open(a)} aria-label="Open: {a.title}">Open</button>
                  </span>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="none">None.</p>
          {/if}
        </section>
      {/each}
      <p class="hint">A line leaves the list only when the thing itself is dealt with.</p>
    {/if}
    <div class="row">
      <button type="button" class="primary" onclick={finish}>{opening ? 'Continue to the Dashboard' : 'Close'}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 6vh 1rem 1rem;
    z-index: 30;
    overflow-y: auto;
  }
  .dialog {
    background: var(--surface);
    color: var(--text);
    border: 2px solid var(--border);
    border-radius: 0.4rem;
    padding: 1rem 1.25rem 1.25rem;
    width: min(46rem, 100%);
  }
  .dialog h2 {
    margin-top: 0;
  }
  .dialog h2:focus {
    outline: none;
  }
  h3 {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    margin: 1rem 0 0.4rem;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: space-between;
    border-top: 1px solid var(--divider);
    padding: 0.45rem 0;
  }
  .acts {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  li > div {
    display: flex;
    flex-direction: column;
  }
  .detail,
  .hint,
  .none {
    color: var(--text-muted);
  }
  .well {
    font-size: 1.15rem;
    font-weight: 700;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    margin-top: 1rem;
  }
  /* The marks keep fixed colors in every theme: red with white, yellow with black. */
  .mark {
    display: inline-grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    font-weight: 900;
  }
  .mark.critical {
    background: #b0241b;
    color: #ffffff;
  }
  .mark.caution {
    background: #ffd60a;
    color: #000000;
    border: 1px solid #000000;
  }
  @media (forced-colors: active) {
    .dialog {
      border-color: CanvasText;
    }
    .mark {
      forced-color-adjust: none;
    }
  }
</style>
