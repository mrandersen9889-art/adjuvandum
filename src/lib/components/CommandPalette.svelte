<!--
  Ctrl+K search. In Phase 0 it finds screens and actions; from Phase 1 on the
  same box will also find records (products, people, guides...).

  Accessibility pattern ("combobox with listbox"): focus stays in the text box;
  Up/Down move the highlighted choice, which Narrator reads through
  aria-activedescendant; Enter runs it; Escape closes and returns focus to
  wherever it was before.
-->
<script lang="ts">
  import { autofocus } from '../actions';
  import type { Command } from '../commands';

  let { commands, onclose }: { commands: Command[]; onclose: () => void } = $props();

  let query = $state('');
  let active = $state(0);

  const results = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter((c) => `${c.group} ${c.label} ${c.keywords ?? ''}`.toLowerCase().includes(q));
  });

  $effect(() => {
    // Keep the highlight inside the list as it shrinks.
    if (active >= results.length) active = Math.max(0, results.length - 1);
  });

  const returnFocusTo = document.activeElement as HTMLElement | null;

  function close() {
    onclose();
    queueMicrotask(() => returnFocusTo?.focus?.());
  }

  function run(c: Command) {
    onclose();
    c.run();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (results.length) active = (active + 1) % results.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (results.length) active = (active - 1 + results.length) % results.length;
    } else if (e.key === 'Home') {
      e.preventDefault();
      active = 0;
    } else if (e.key === 'End') {
      e.preventDefault();
      active = Math.max(0, results.length - 1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const c = results[active];
      if (c) run(c);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'Tab') {
      // Keep focus inside the dialog: it has a single control.
      e.preventDefault();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={close}></div>
<div class="palette" role="dialog" aria-modal="true" aria-labelledby="cmdk-title">
  <h2 id="cmdk-title" class="sr-only">Search</h2>
  <label for="cmdk-input" class="sr-only">Search screens and actions</label>
  <input
    id="cmdk-input"
    type="text"
    role="combobox"
    aria-expanded="true"
    aria-controls="cmdk-list"
    aria-autocomplete="list"
    aria-activedescendant={results[active] ? `cmdk-opt-${results[active].id}` : undefined}
    placeholder="Search screens and actions…"
    autocomplete="off"
    spellcheck="false"
    bind:value={query}
    {onkeydown}
    use:autofocus
  />
  <ul id="cmdk-list" role="listbox" aria-label="Results">
    {#each results as c, i (c.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="cmdk-opt-{c.id}"
        role="option"
        aria-selected={i === active}
        class:active={i === active}
        onclick={() => run(c)}
        onmousemove={() => (active = i)}
      >
        <span class="group">{c.group}</span>
        <span class="label">{c.label}</span>
        {#if c.shortcut}<kbd aria-hidden="true">{c.shortcut}</kbd>{/if}
      </li>
    {:else}
      <li class="empty" role="option" aria-selected="false" aria-disabled="true">No matches</li>
    {/each}
  </ul>
  <p class="hint keys" aria-hidden="true"><kbd>↑</kbd> <kbd>↓</kbd> choose · <kbd>Enter</kbd> open · <kbd>Esc</kbd> close</p>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    z-index: 10;
  }
  .palette {
    position: fixed;
    z-index: 11;
    top: 12vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(40rem, 92vw);
    background: var(--surface);
    border: 2px solid var(--accent);
    border-radius: 0.5rem;
    padding: 0.75rem;
    box-shadow: 0 1rem 3rem rgb(0 0 0 / 0.5);
  }
  input {
    width: 100%;
    font-size: 1.15rem;
  }
  ul {
    list-style: none;
    margin: 0.5rem 0 0;
    padding: 0;
    max-height: 50vh;
    overflow-y: auto;
  }
  li {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    padding: 0.5rem 0.6rem;
    border-radius: 0.3rem;
    cursor: pointer;
    border: 2px solid transparent;
  }
  li.active {
    background: var(--surface-2);
    border-color: var(--accent);
  }
  .group {
    color: var(--text-muted);
    font-size: 0.85rem;
    min-width: 4rem;
  }
  .label {
    flex: 1;
  }
  .empty {
    color: var(--text-muted);
    cursor: default;
  }
  .keys {
    margin: 0.5rem 0 0;
  }
  @media (forced-colors: active) {
    li.active {
      border-color: Highlight;
    }
  }
</style>
