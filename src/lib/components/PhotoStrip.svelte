<!--
  A row of photos with their credit (photographer, license, source). Images
  arrive from the backend as data: URLs, loaded only when shown. Every strip
  says that photos are never proof of identity. A photo opens larger in a
  dialog when clicked (Enter or Space from the keyboard). The large X, Esc, or a
  click on the darkened page around it closes it and returns to the page.
-->
<script lang="ts">
  import { api, type PhotoRef } from '../api';
  import { NEVER_PROOF } from '../safety';

  let { photos, max = 4, ondelete }: { photos: PhotoRef[]; max?: number; ondelete?: (p: PhotoRef) => void } = $props();
  let urls = $state<Record<string, string>>({});
  let failed = $state<Record<string, string>>({});

  $effect(() => {
    for (const p of photos.slice(0, max)) {
      if (urls[p.id] || failed[p.id]) continue;
      api.photoData(p.id).then((u) => (urls[p.id] = u)).catch((e) => (failed[p.id] = String(e)));
    }
  });

  // ----- the larger view -----
  let big = $state<PhotoRef | null>(null);
  let dialog: HTMLDialogElement | undefined = $state();
  let opener: HTMLElement | null = null;
  function enlarge(p: PhotoRef, e: MouseEvent) {
    opener = e.currentTarget as HTMLElement;
    big = p;
    queueMicrotask(() => {
      if (dialog?.showModal) dialog.showModal();
      else dialog?.setAttribute('open', '');
    });
  }
  function shrink() {
    if (dialog?.open) dialog.close?.();
    dialog?.removeAttribute('open');
    big = null;
    opener?.focus();
  }
</script>

{#if photos.length}
  <ul class="photos">
    {#each photos.slice(0, max) as p (p.id)}
      <li>
        <figure>
          {#if urls[p.id]}
            <button type="button" class="enlarge" onclick={(e) => enlarge(p, e)} aria-label={`Enlarge photo: ${p.caption}`}>
              <img src={urls[p.id]} alt={p.caption} />
            </button>
          {:else if failed[p.id]}
            <div class="missing">Photo not installed</div>
          {:else}
            <div class="missing" aria-hidden="true">…</div>
          {/if}
          <figcaption>
            <span>{p.caption}</span>
            <span class="hint">{p.credit}</span>
            {#if p.sourceUrl}<span class="hint">Source: {p.sourceUrl}</span>{/if}
            {#if p.household && ondelete}<button type="button" class="small" onclick={() => ondelete(p)}>Remove photo<span class="sr-only">: {p.caption}</span></button>{/if}
          </figcaption>
        </figure>
      </li>
    {/each}
  </ul>
  <p class="hint">{NEVER_PROOF}</p>
{/if}

<!-- A click on the dialog itself (not its contents) is a click on the backdrop. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="big" aria-labelledby="ps-big-h" onclose={() => big && shrink()} onclick={(e) => e.target === dialog && shrink()}>
  {#if big}
    <div class="inner">
      <button type="button" class="x" onclick={shrink} aria-label="Close" title="Close (Esc)">✕</button>
      <h2 id="ps-big-h" class="sr-only">{big.caption}</h2>
      <img src={urls[big.id]} alt={big.caption} />
      <p>{big.caption} <span class="hint">{big.credit}</span></p>
      <p class="hint">{NEVER_PROOF}</p>
    </div>
  {/if}
</dialog>

<style>
  .photos {
    list-style: none;
    padding: 0;
    margin: 0.5rem 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(11rem, 100%), 1fr));
    gap: 0.75rem;
  }
  figure {
    margin: 0;
  }
  img,
  .missing {
    width: 100%;
    aspect-ratio: 4 / 3;
    object-fit: cover;
    border-radius: 0.25rem;
    border: 1px solid var(--divider);
    background: var(--surface-2);
  }
  .missing {
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }
  figcaption {
    display: flex;
    flex-direction: column;
    font-size: 0.85rem;
    gap: 0.1rem;
    margin-top: 0.25rem;
    overflow-wrap: anywhere;
  }
  .enlarge {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    cursor: zoom-in;
  }
  .enlarge:focus-visible {
    outline: 3px solid var(--focus, currentColor);
    outline-offset: 2px;
  }
  .big {
    max-width: 95vw;
    max-height: 95vh;
    border: 1px solid var(--divider);
    border-radius: 0.4rem;
    background: var(--surface);
    color: inherit;
    padding: 0;
  }
  .inner {
    position: relative;
    padding: 2.75rem 0.75rem 0.75rem;
  }
  .x {
    position: absolute;
    top: 0.4rem;
    right: 0.4rem;
    width: 2.5rem;
    height: 2.5rem;
    font-size: 1.5rem;
    line-height: 1;
    font-weight: 700;
    border: 2px solid currentColor;
    border-radius: 0.3rem;
    background: var(--surface-2);
    color: inherit;
    cursor: pointer;
  }
  .x:hover {
    background: var(--bg);
  }
  .x:focus-visible {
    outline: 3px solid var(--focus, currentColor);
    outline-offset: 2px;
  }
  .big::backdrop {
    background: rgb(0 0 0 / 0.7);
  }
  .big img {
    width: auto;
    max-width: 90vw;
    max-height: 75vh;
    aspect-ratio: auto;
    object-fit: contain;
    display: block;
    margin: 0 auto;
  }
  .small {
    align-self: flex-start;
    font-size: 0.85rem;
  }
</style>
