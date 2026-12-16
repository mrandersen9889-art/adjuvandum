<!--
  A tag field. Type tags separated by commas (or press Enter); each becomes a
  removable tag. Suggestions show tags the household already uses first, then
  a starting list. A new tag that looks like an existing one ("peanut" when
  "Peanuts" is used) asks which you meant, so reports aren't split by
  needless duplicates. Stored as a comma-separated list.
-->
<script lang="ts">
  import { api, type TagField } from '../api';
  import { joinTags, nearMatch, splitTags } from '../tags';

  let {
    id,
    label,
    field,
    value = $bindable(),
    help = '',
  }: { id: string; label: string; field: TagField; value: string | null | undefined; help?: string } = $props();

  const tags = $derived(splitTags(value));
  let box: HTMLDivElement;
  /** Leaving the whole field (not moving to a suggestion) saves what was typed. */
  function onblur(e: FocusEvent) {
    if (!box?.contains(e.relatedTarget as Node | null)) commit();
  }
  let draft = $state('');
  let used = $state<string[]>([]);
  let starter = $state<string[]>([]);
  function loadSuggestions() {
    api.tagSuggestions(field).then((s) => {
      used = s.used.map((u) => u[0]);
      starter = s.starter;
    }).catch(() => {});
  }
  loadSuggestions();
  const known = $derived([...used, ...starter]);

  /** A new tag that looks like a known one, waiting for a choice. */
  let ask = $state<{ typed: string; match: string } | null>(null);

  function setTags(next: string[]) {
    value = joinTags(next);
  }
  function addOne(raw: string) {
    const t = raw.trim().replace(/\s+/g, ' ');
    if (!t || tags.some((x) => x.toLowerCase() === t.toLowerCase())) return;
    const m = nearMatch(t, [...known, ...tags]);
    if (m && !m.exact) {
      ask = { typed: t, match: m.tag };
      return;
    }
    setTags([...tags, m ? m.tag : t]);
  }
  function commit() {
    const parts = splitTags(draft);
    draft = '';
    for (const p of parts) {
      addOne(p);
      if (ask) break;
    }
  }
  function choose(useExisting: boolean) {
    if (!ask) return;
    const t = useExisting ? ask.match : ask.typed;
    if (!tags.some((x) => x.toLowerCase() === t.toLowerCase())) setTags([...tags, t]);
    ask = null;
    queueMicrotask(() => document.getElementById(id)?.focus());
  }
  function remove(t: string) {
    setTags(tags.filter((x) => x !== t));
    queueMicrotask(() => document.getElementById(id)?.focus());
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      commit();
    } else if (e.key === 'Backspace' && draft === '' && tags.length) {
      setTags(tags.slice(0, -1));
    }
  }
  function oninput() {
    if (draft.includes(',') || draft.includes(';')) commit();
  }

  const shown = $derived.by(() => {
    const q = draft.trim().toLowerCase();
    const have = new Set(tags.map((t) => t.toLowerCase()));
    const pool = [...used.map((t) => ({ t, used: true })), ...starter.map((t) => ({ t, used: false }))].filter((x) => !have.has(x.t.toLowerCase()));
    const hits = q ? pool.filter((x) => x.t.toLowerCase().includes(q)) : pool.filter((x) => x.used);
    return hits.slice(0, 8);
  });
</script>

<div class="field tagfield" bind:this={box}>
  <label for={id}>{label}</label>
  {#if tags.length}
    <ul class="tags" aria-label={`${label}: current tags`}>
      {#each tags as t (t)}
        <li class="tag">{t}<button type="button" class="x" onclick={() => remove(t)} aria-label={`Remove tag ${t}`}>×</button></li>
      {/each}
    </ul>
  {/if}
  <input {id} type="text" bind:value={draft} {onkeydown} {oninput} {onblur} autocomplete="off" aria-describedby={`${id}-h`} />
  <span class="hint" id={`${id}-h`}>
    Separate tags with commas. Use tags as needed, and choose an existing tag when one fits, so reports group them together.{help ? ` ${help}` : ''}
  </span>
  {#if ask}
    <div class="ask" role="alert">
      “{ask.typed}” looks like “{ask.match}”, which is already used.
      <div class="row">
        <button type="button" class="primary" onclick={() => choose(true)}>Use “{ask.match}”</button>
        <button type="button" onclick={() => choose(false)}>Keep “{ask.typed}” as a new tag</button>
      </div>
    </div>
  {/if}
  {#if shown.length}
    <div class="suggest">
      <span class="hint">{draft.trim() ? 'Matching tags:' : 'Already used:'}</span>
      {#each shown as s (s.t)}
        <button type="button" class="chip" onclick={() => { setTags([...tags, s.t]); draft = ''; }} aria-label={`Add tag ${s.t}`}>{s.t}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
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
    margin-top: 0.35rem;
  }
  .chip {
    min-height: 1.9rem;
    padding: 0.1rem 0.6rem;
    border-radius: 1rem;
  }
  .ask {
    margin-top: 0.4rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: 0.3rem;
  }
  input {
    width: 100%;
    max-width: 32rem;
  }
</style>
