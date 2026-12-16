<!--
  Skill families for a goal or task: what it draws on, and so what to read.
  The same 47 families tag every guide and manual in the Library.

  While the household hasn't touched the list, it follows the name as it is
  typed (the app's best guess, up to 3). Adding or removing one by hand
  stops that, so a choice is never overwritten. Other suggestions stay one
  click away, and any family can be added from the menu.
-->
<script lang="ts">
  import { api } from '../api';

  let { id, families = $bindable(), text }: { id: string; families: string[]; text: string } = $props();

  let all = $state<string[]>([]);
  api.skillFamilies().then((f) => (all = f)).catch(() => {});

  let suggested = $state<string[]>([]);
  /** Set once the household adds or removes a family by hand. */
  let touched = $state(families.length > 0);
  // Re-suggest a moment after typing stops (no polling: one call per pause).
  $effect(() => {
    const t = text;
    const timer = setTimeout(() => {
      api.suggestFamilies(t).then((s) => {
        suggested = s;
        if (!touched) families = s;
      }).catch(() => {});
    }, 300);
    return () => clearTimeout(timer);
  });

  const others = $derived(suggested.filter((s) => !families.includes(s)));
  function add(f: string) {
    touched = true;
    if (f && !families.includes(f)) families = [...families, f];
  }
  function remove(f: string) {
    touched = true;
    families = families.filter((x) => x !== f);
  }
</script>

<div class="field" role="group" aria-labelledby={`${id}-l`} aria-describedby={`${id}-h`}>
  <span class="label" id={`${id}-l`}>Skill families it draws on</span>
  {#if families.length}
    <ul class="tags" aria-label="Chosen families">
      {#each families as f (f)}
        <li class="tag">{f}<button type="button" class="x" onclick={() => remove(f)} aria-label={`Remove family ${f}`}>×</button></li>
      {/each}
    </ul>
  {:else}
    <p class="hint">None yet.</p>
  {/if}
  {#if others.length}
    <div class="suggest">
      <span class="hint">Also suggested:</span>
      {#each others as f (f)}<button type="button" class="chip" onclick={() => add(f)} aria-label={`Add family ${f}`}>+ {f}</button>{/each}
    </div>
  {/if}
  <label class="sr-only" for={id}>Add a skill family</label>
  <select {id} value="" onchange={(e) => { add(e.currentTarget.value); e.currentTarget.value = ''; }}>
    <option value="">Add a family…</option>
    {#each all.filter((f) => !families.includes(f)) as f (f)}<option value={f}>{f}</option>{/each}
  </select>
  <span class="hint" id={`${id}-h`}>
    {touched ? 'Chosen by hand.' : 'Filled in from the name as you type; change it if it guessed wrong.'}
    The Library's guides and manuals for these families become its reading list.
  </span>
</div>

<style>
  .label {
    font-weight: 700;
    display: block;
  }
  .tags {
    list-style: none;
    padding: 0;
    margin: 0.2rem 0 0.4rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.2rem 0.1rem 0.55rem;
    border: 1px solid var(--border);
    border-radius: 1rem;
    background: var(--surface-2);
  }
  .x {
    min-height: 1.6rem;
    min-width: 1.6rem;
    padding: 0;
    border: none;
    background: none;
    color: var(--text);
    font-size: 1.1rem;
    line-height: 1;
  }
  .suggest {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    align-items: center;
    margin: 0.35rem 0;
  }
  .chip {
    min-height: 1.9rem;
    padding: 0.1rem 0.6rem;
    border-radius: 1rem;
  }
  select {
    max-width: 22rem;
  }
</style>
