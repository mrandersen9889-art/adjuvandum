<!--
  Add or change the household's own guide, quick card, family recipe, note or
  document (a PDF or owner's manual). Built-in guides can't be changed here;
  they come with the app and are replaced when it updates.
-->
<script lang="ts">
  import { api, errorText, type GuideInput, type GuideKind } from '../api';
  import { untrack } from 'svelte';
  import { readAsBase64 } from '../files';
  import { announce } from '../stores/announce.svelte';

  let { id, onsaved, oncancel }: { id: string | null; onsaved: (id: string, title: string) => void; oncancel: () => void } = $props();

  const KINDS: { value: GuideKind; label: string }[] = [
    { value: 'note', label: 'Note' },
    { value: 'recipe', label: 'Family recipe' },
    { value: 'guide', label: 'Step-by-step guide' },
    { value: 'quick_card', label: 'Quick card (one printed page)' },
    { value: 'document', label: 'Document (PDF, owner’s manual)' },
  ];

  let g = $state<GuideInput>({ kind: 'note', title: '' });
  let stepsText = $state('');
  let practiceText = $state('');
  let file = $state<File | null>(null);
  let existingFile = $state<string | null>(null);
  let errors = $state<string[]>([]);
  let busy = $state(false);
  let skills = $state<string[]>([]);

  api.skillSuggestions().then((s) => (skills = s.map((x) => x.name))).catch(() => {});
  const editing = untrack(() => id); // the editor opens for one guide
  if (editing) {
    api.guide(editing).then((x) => {
      g = { kind: x.kind, title: x.title, summary: x.summary, body: x.body, skillName: x.skillName, source: x.source, sourceUrl: x.sourceUrl };
      stepsText = x.steps.join('\n');
      practiceText = x.practiceChecklist.join('\n');
      existingFile = x.fileName;
    });
  }

  const lines = (t: string) => t.split('\n').map((s) => s.trim()).filter(Boolean);

  async function save() {
    errors = [];
    if (!g.title.trim()) errors.push('Give it a title.');
    if (g.kind === 'document' && !file && !existingFile) errors.push('Choose the file to keep.');
    if (file && file.size > 50 * 1024 * 1024) errors.push('That file is over 50 MB. Save a smaller copy first.');
    if (errors.length) return;
    busy = true;
    try {
      const input: GuideInput = { ...g, steps: lines(stepsText), practiceChecklist: lines(practiceText) };
      if (file) {
        input.fileName = file.name;
        input.fileMime = file.type || 'application/octet-stream';
        input.fileBase64 = await readAsBase64(file);
      }
      const saved = await api.saveGuide(id, input);
      announce(`${g.title} saved.`);
      onsaved(saved, g.title);
    } catch (e) {
      errors = [errorText(e)];
    } finally {
      busy = false;
    }
  }
</script>

<section aria-labelledby="ge-h">
  <h2 id="ge-h">{id ? 'Edit' : 'Add to the library'}</h2>
  <div class="field">
    <label for="ge-kind">What is it?</label>
    <select id="ge-kind" bind:value={g.kind}>
      {#each KINDS as k (k.value)}<option value={k.value}>{k.label}</option>{/each}
    </select>
  </div>
  <div class="field">
    <label for="ge-title">Title</label>
    <input id="ge-title" type="text" bind:value={g.title} />
  </div>
  <div class="field">
    <label for="ge-summary">One-line summary (optional)</label>
    <input id="ge-summary" type="text" bind:value={g.summary} />
  </div>
  <div class="field">
    <label for="ge-body">Text</label>
    <textarea id="ge-body" rows="8" bind:value={g.body} aria-describedby="ge-body-h"></textarea>
    <span class="hint" id="ge-body-h">Leave a blank line between paragraphs.</span>
  </div>
  {#if g.kind !== 'note' && g.kind !== 'document'}
    <div class="field">
      <label for="ge-steps">Steps, one per line (optional)</label>
      <textarea id="ge-steps" rows="6" bind:value={stepsText}></textarea>
    </div>
  {/if}
  {#if g.kind === 'guide' || g.kind === 'quick_card'}
    <div class="field">
      <label for="ge-skill">Skill it teaches (optional)</label>
      <input id="ge-skill" type="text" list="ge-skills" bind:value={g.skillName} />
      <datalist id="ge-skills">{#each skills as s (s)}<option value={s}></option>{/each}</datalist>
    </div>
    <div class="field">
      <label for="ge-practice">Practice checklist, one step per line (optional)</label>
      <textarea id="ge-practice" rows="4" bind:value={practiceText} aria-describedby="ge-practice-h"></textarea>
      <span class="hint" id="ge-practice-h">What a learner does hands-on before someone at “Can teach” signs them off.</span>
    </div>
  {/if}
  <div class="field">
    <label for="ge-source">Where it comes from (optional)</label>
    <input id="ge-source" type="text" bind:value={g.source} aria-describedby="ge-source-h" />
    <span class="hint" id="ge-source-h">A book, a person, a website. Naming the source keeps the library honest.</span>
  </div>
  <div class="field">
    <label for="ge-file">{g.kind === 'document' ? 'File' : 'Attach a file (optional)'}</label>
    <input id="ge-file" type="file" onchange={(e) => (file = e.currentTarget.files?.[0] ?? null)} aria-describedby="ge-file-h" />
    <span class="hint" id="ge-file-h">{existingFile ? `Now: ${existingFile}. Choose a file only to replace it. ` : ''}Kept inside the encrypted database, up to 50 MB.</span>
  </div>
  {#if errors.length}<ul class="error-list" role="alert">{#each errors as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
  <div class="row">
    <button type="button" class="primary" disabled={busy} onclick={save}>Save</button>
    <button type="button" onclick={oncancel}>Cancel</button>
  </div>
</section>

<style>
  textarea {
    width: 100%;
    max-width: 48rem;
  }
  .error-list {
    list-style: none;
    padding: 0;
  }
</style>
