<!--
  A labelled PIN box with a Show/Hide button. Letters, numbers and symbols are
  all allowed. The label is tied to the input, so Narrator reads it.
-->
<script lang="ts">
  import { autofocus as focusAction } from '../actions';

  let {
    id,
    label,
    value = $bindable(''),
    hint = '',
    autocomplete = 'current-password',
    autofocus = false,
  }: {
    id: string;
    label: string;
    value?: string;
    hint?: string;
    autocomplete?: 'current-password' | 'new-password' | 'off';
    autofocus?: boolean;
  } = $props();

  let show = $state(false);
  const maybeFocus = (node: HTMLElement) => {
    if (autofocus) focusAction(node);
  };
</script>

<div class="field">
  <label for={id}>{label}</label>
  <div class="pin-row">
    <input
      {id}
      type={show ? 'text' : 'password'}
      bind:value
      {autocomplete}
      spellcheck="false"
      autocapitalize="off"
      aria-describedby={hint ? `${id}-hint` : undefined}
      use:maybeFocus
    />
    <button type="button" aria-pressed={show} onclick={() => (show = !show)}>
      Show<span class="sr-only"> {label}</span>
    </button>
  </div>
  {#if hint}<span class="hint" id="{id}-hint">{hint}</span>{/if}
</div>

<style>
  .pin-row {
    display: flex;
    gap: 0.5rem;
  }
  .pin-row input {
    flex: 1;
    min-width: 0;
  }
  button[aria-pressed='true'] {
    border-color: var(--accent);
  }
</style>
