<!--
  One guide, quick card, manual, household document, recipe or note: steps,
  the hands-on practice checklist, its source, what it needs (links, both
  ways), and an attached file. PDFs open inside the window from memory
  (a blob: URL), so a household document is never written to disk to view it.
-->
<script lang="ts">
  import { api, today, errorText, type Guide } from '../api';
  import type { Open } from '../library';
  import { blobUrl, sizeText } from '../files';
  import { announce } from '../stores/announce.svelte';
  import LinksPanel from './LinksPanel.svelte';
  import { printHtml } from '../print';

  const EVIDENCE_WORD = { supported: 'Supported.', mixed: 'Mixed or partly out of date.', none: 'No backing found.' } as const;
  const EVIDENCE_CUE = { supported: 'good', mixed: 'info', none: 'warn' } as const;

  let { id, open, onpractice, ondeleted }: { id: string; open: Open; onpractice: (g: Guide) => void; ondeleted: () => void } = $props();
  let g = $state<Guide | null>(null);
  let error = $state('');
  let fileUrl = $state<string | null>(null);
  let fileErr = $state('');

  $effect(() => {
    void id;
    g = null;
    api.guide(id).then((x) => (g = x)).catch((e) => (error = errorText(e)));
    return () => {
      if (fileUrl) URL.revokeObjectURL(fileUrl);
      fileUrl = null;
    };
  });

  async function showFile() {
    fileErr = '';
    try {
      const f = await api.guideFile(id);
      const url = blobUrl(f.base64, f.mime);
      if (!url) throw new Error('This window cannot show the file.');
      fileUrl = url;
    } catch (e) {
      fileErr = errorText(e);
    }
  }

  async function printCard() {
    if (!g) return;
    try {
      await printHtml(await api.binderHtml([g.id]));
    } catch (e) {
      error = errorText(e);
    }
  }

  async function saveCard() {
    if (!g) return;
    const path = await api.chooseHtmlPath(`${g.title.replace(/[^\w -]/g, '')}.html`);
    if (!path) return;
    try {
      await api.exportBinder(path, [g.id]);
      announce('Saved. Open the file to print it later.');
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove() {
    if (!g) return;
    try {
      await api.deleteGuide(g.id);
      announce(`${g.title} removed.`);
      ondeleted();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

{#if error}
  <p class="error" role="alert">{error}</p>
{:else if !g}
  <p role="status">Loading…</p>
{:else}
  <article aria-labelledby="guide-h" class:card-view={g.kind === 'quick_card'}>
    <h2 id="guide-h">{g.title}</h2>
    <p class="hint">{g.kindLabel}{g.origin === 'seed' ? ' · built in' : ' · yours'}{g.skillName ? ` · teaches ${g.skillName}` : ''}</p>
    {#if g.summary}<p><em>{g.summary}</em></p>{/if}
    {#each (g.body ?? '').split(/\n\n+/).filter((p) => p.trim()) as para, i (i)}
      <p class="para">{para}</p>
    {/each}
    {#if g.steps.length}
      <ol class="steps">{#each g.steps as s, i (i)}<li>{s}</li>{/each}</ol>
    {/if}
    {#if g.practiceChecklist.length}
      <section aria-labelledby="pc-h">
        <h3 id="pc-h">Practice checklist</h3>
        <p class="hint">Do each of these hands-on. Someone at “Can teach” signs the session off, which moves the learner up a level.</p>
        <ul>{#each g.practiceChecklist as s, i (i)}<li>{s}</li>{/each}</ul>
        <button type="button" onclick={() => onpractice(g!)}>Log practice with this guide</button>
      </section>
    {/if}

    {#if g.kind === 'manual' && g.topic}<p class="hint">Shelf: {g.topic}</p>{/if}

    {#if g.readerNote}
      <section aria-labelledby="rn-h" class="reader-note">
        <h3 id="rn-h">{g.readerNote.title}</h3>
        <p>{g.readerNote.text}</p>
        {#each g.readerNote.sources as s (s.url)}
          <p class="hint">
            {s.title}. {s.org}. {s.url}
            {#if s.bookId}<button type="button" class="linkish" onclick={() => open({ name: 'guide', id: s.bookId!, title: s.title })}>Read it in this Library</button>{/if}
          </p>
        {/each}
      </section>
    {/if}

    {#if g.evidence}
      <section aria-labelledby="ev-h">
        <h3 id="ev-h">Evidence: what modern research says</h3>
        <p><span class={`cue ${EVIDENCE_CUE[g.evidence.verdict]}`}>{EVIDENCE_WORD[g.evidence.verdict]}</span> {g.evidence.text}</p>
        {#if g.evidence.sources.length}
          <ul class="plain">
            {#each g.evidence.sources as s (s.url)}
              <li class="hint">
                {s.title}. {s.org} ({s.country}). {s.url}
                {#if s.bookId}<button type="button" class="linkish" onclick={() => open({ name: 'guide', id: s.bookId!, title: s.title })}>Read it in this Library</button>{/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="hint">No study applies; this is a plain statement, not a finding.</p>
        {/if}
      </section>
    {/if}

    {#if g.resourcePath || g.fileName}
      <section aria-labelledby="file-h">
        <h3 id="file-h">{g.kind === 'manual' ? 'The manual' : 'Attached file'}</h3>
        {#if g.fileName}<p>{g.fileName} <span class="hint">{sizeText(g.fileSize)}</span></p>{/if}
        {#if g.license}<p class="hint">{g.license}{g.householdUntil && today() < g.householdUntil ? ` · For this household only until ${g.householdUntil}: do not share copies of it before then.` : g.commercialOk ? '' : ' · free to share, but not included in a sold edition'}</p>{/if}
        {#if fileUrl}
          <iframe class="viewer" src={fileUrl} title={g.title}></iframe>
        {:else}
          <button type="button" onclick={showFile}>Open {g.kind === 'manual' ? 'the manual' : g.fileName}</button>
        {/if}
        {#if fileErr}<p class="error" role="alert">{fileErr}</p>{/if}
      </section>
    {/if}

    <p class="hint source">Source: {g.source ?? 'the household'}{#if g.sourceUrl} · {g.sourceUrl}{/if}</p>

    {#if g.skillName}
      <section aria-labelledby="gp-h">
        <h3 id="gp-h">Who knows {g.skillName}</h3>
        {#if g.people.length}
          <ul class="plain">
            {#each g.people as p (p.personId)}<li>{p.person}: {p.levelName}{p.level === 4 ? ' (can teach this and sign off practice)' : ''}</li>{/each}
          </ul>
        {:else}
          <p class="hint">No one in the household lists this skill yet. Add it on the Skills screen and it shows here.</p>
        {/if}
      </section>
    {/if}

    <section aria-labelledby="gl-h">
      <h3 id="gl-h">Needs and related</h3>
      {#if g.links.length}
        <ul class="plain">
          {#each g.links as l (l.id)}
            <li>
              {l.label}:
              {#if l.otherType === 'catalog_item'}
                <button type="button" class="linkish" onclick={() => open({ name: 'herb', id: l.otherId, title: l.otherName })}>{l.otherName}</button>
              {:else if l.otherType === 'guide'}
                <button type="button" class="linkish" onclick={() => open({ name: 'guide', id: l.otherId, title: l.otherName })}>{l.otherName}</button>
              {:else}
                {l.otherName}
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="hint">Nothing linked yet.</p>
      {/if}
      <details>
        <summary>Add or remove links</summary>
        <LinksPanel entityType="guide" entityId={g.id} bind:links={g.links} />
      </details>
    </section>

    <div class="row">
      {#if g.kind === 'quick_card'}
        <button type="button" onclick={printCard}>Print this card</button>
        <button type="button" onclick={saveCard}>Save as a file</button>
      {/if}
      {#if g.origin === 'household'}
        <button type="button" onclick={() => open({ name: 'edit', id: g!.id, title: `Edit: ${g!.title}` })}>Edit</button>
        <button type="button" onclick={remove}>Remove</button>
      {/if}
    </div>
  </article>
{/if}

<style>
  .card-view {
    border: 3px solid var(--border);
    border-radius: 0.4rem;
    padding: 0.75rem 1.25rem;
  }
  .para {
    white-space: pre-line;
    max-width: 48rem;
  }
  .steps li {
    margin-bottom: 0.4rem;
    max-width: 48rem;
  }
  .viewer {
    width: 100%;
    height: 70vh;
    border: 1px solid var(--border);
  }
  .source {
    overflow-wrap: anywhere;
  }
  .reader-note {
    border-left: 0.3rem solid var(--accent);
    padding-left: 0.75rem;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 0;
  }
  details summary {
    cursor: pointer;
    min-height: 2rem;
  }
</style>
