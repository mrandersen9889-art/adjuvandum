<!--
  One herb, plant or fungus (spec: "Two-tier herbal knowledge (decided)").

  Tier 1, clinical evidence: the Combined clinical rating first, then each
  source with its country of origin (Cochrane, WHO, EU well-established use,
  U.S.), with Asian traditional systems recorded alongside. Tier 2,
  traditional and field use, sits in its own panel and is never blended into
  the Tier 1 rating. Safety follows the stricter tier, so cautions, avoid-for
  and the household's own possible conflicts get their own panel. Look-alikes
  are shown side by side with photos. Photos are never proof of identity.
-->
<script lang="ts">
  import { api, errorText, eventStamp, today, type HerbPage, type PhotoRef } from '../api';
  import type { Open } from '../library';
  import { readAsBase64 } from '../files';
  import { announce } from '../stores/announce.svelte';
  import { NEVER_SAFE } from '../safety';
  import PhotoStrip from './PhotoStrip.svelte';
  import LinksPanel from './LinksPanel.svelte';

  let { id, open }: { id: string; open: Open } = $props();
  let h = $state<HerbPage | null>(null);
  let error = $state('');

  async function load() {
    try {
      h = await api.herbPage(id);
    } catch (e) {
      error = errorText(e);
    }
  }
  $effect(() => {
    void id;
    h = null;
    load();
  });

  // ----- the household's own photo -----
  let photoFile = $state<File | null>(null);
  let photoOn = $state(today());
  let photoPlace = $state('');
  let photoErr = $state('');
  async function addPhoto() {
    photoErr = '';
    if (!photoFile) return void (photoErr = 'Choose a photo first.');
    try {
      await api.addPhoto({ catalogItemId: id, mime: photoFile.type, base64: await readAsBase64(photoFile), takenOn: photoOn || null, place: photoPlace || null, caption: h?.name });
      announce('Photo added.');
      photoFile = null;
      photoPlace = '';
      await load();
    } catch (e) {
      photoErr = errorText(e);
    }
  }
  async function removePhoto(p: PhotoRef) {
    await api.deletePhoto(p.id).catch((e) => (photoErr = errorText(e)));
    await load();
  }

  const related = $derived(h ? h.links.filter((l) => l.linkType !== 'look_alike_of') : []);
</script>

{#if error}
  <p class="error" role="alert">{error}</p>
{:else if !h}
  <p role="status">Loading…</p>
{:else}
  <article aria-labelledby="herb-h">
    <h2 id="herb-h" class:danger-title={h.gates.dangerous}>{#if h.gates.dangerous}<span aria-hidden="true">⚠ </span>{/if}{h.name}</h2>
    <p>
      {#if h.scientific.length}<em>{h.scientific.join(', ')}</em>{/if}{#if h.family} · {h.family}{/if}{#if h.group} · {h.group}{/if}
      {#if !h.active}<span class="cue warn">Reference only</span>{/if}
    </p>
    {#if h.what}<p>{h.what}</p>{/if}

    {#if h.gates.dangerous}
      <div class="panel danger" role="alert">
        <h3>Dangerous: know it on sight</h3>
        <p>{h.tier1[0]?.text ?? 'Never use.'}</p>
      </div>
    {/if}

    {#if h.gates.lookAlike || h.gates.carrotFamily || h.gates.fungus}
      <div class="panel danger">
        <h3>Before you use or forage it</h3>
        {#if h.gates.lookAlike}<p><strong>Look-alike warning:</strong> {h.gates.lookAlike}</p>{/if}
        {#if h.gates.carrotFamily}<p><strong>Carrot family: never forage.</strong> Bought or garden-grown only; poison hemlock and water hemlock are in the same family.</p>{/if}
        {#if h.gates.fungus}<p><strong>Mushroom:</strong> a find can be logged only after the identification checklist. {NEVER_SAFE}</p>{/if}
      </div>
    {/if}

    <PhotoStrip photos={h.photos} ondelete={removePhoto} />

    {#if !h.gates.dangerous}
      <div class="tiers">
        <section class="panel" aria-labelledby="t1-h">
          <h3 id="t1-h">Tier 1: clinical evidence</h3>
          <dl>
            {#each h.tier1 as c (c.label)}
              <dt>{c.label} <span class="hint">({c.origin})</span></dt>
              <dd>{c.text}</dd>
            {/each}
          </dl>
        </section>
        <section class="panel" aria-labelledby="t2-h">
          <h3 id="t2-h">Tier 2: traditional and field use</h3>
          <p class="hint">Kept apart from the Tier 1 rating. Traditional use is not evidence that it works.</p>
          {#if h.tier2.length === 0}
            <p class="hint">No traditional or field use recorded.</p>
          {:else}
            <dl>
              {#each h.tier2 as c (c.label)}
                <dt>{c.label} <span class="hint">({c.origin})</span></dt>
                <dd>{c.text}</dd>
              {/each}
            </dl>
          {/if}
        </section>
      </div>
    {/if}

    <section class="panel" aria-labelledby="safe-h">
      <h3 id="safe-h">Safety</h3>
      <p class="hint">Safety follows the stricter tier. Herbs count only as comfort and backup, never as covering a prescription.</p>
      {#if h.cautions}<p><strong>Cautions and interactions:</strong> {h.cautions}</p>{/if}
      {#if h.avoidFor}<p><strong>Avoid for:</strong> {h.avoidFor}</p>{/if}
      {#if h.householdWarnings.length}
        <div role="alert">
          <p><strong>Possible conflicts in this household:</strong></p>
          <ul>{#each h.householdWarnings as w (w)}<li>{w}</li>{/each}</ul>
          <p class="hint">Found by matching words, so it can miss things. Check with a doctor or pharmacist.</p>
        </div>
      {/if}
    </section>

    {#if h.facts.length}
      <dl class="facts">
        {#each h.facts as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
      </dl>
    {/if}
    <p class="hint">Source: {h.source ?? 'not recorded'}{#if h.sourceOrigins} · {h.sourceOrigins}{/if}</p>

    {#if h.lookAlikes.length}
      <section aria-labelledby="la-h">
        <h3 id="la-h">Look-alikes, side by side</h3>
        <div class="side">
          <div class="col">
            <h4>{h.name}</h4>
            <PhotoStrip photos={h.photos} max={2} />
          </div>
          {#each h.lookAlikes as l (l.id)}
            <div class="col" class:danger-col={l.dangerous}>
              <h4>{#if l.dangerous}<span aria-hidden="true">⚠ </span>{/if}{l.name}{#if l.dangerous} <span class="cue warn">Dangerous</span>{/if}</h4>
              {#if l.warning}<p class="hint">{l.warning}</p>{/if}
              <PhotoStrip photos={l.photos} max={2} />
              <button type="button" onclick={() => open({ name: 'herb', id: l.id, title: l.name })}>Open {l.name}</button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if h.guides.length}
      <section aria-labelledby="hg-h">
        <h3 id="hg-h">Guides</h3>
        <ul class="plain">
          {#each h.guides as g (g.id)}<li><button type="button" class="linkish" onclick={() => open({ name: 'guide', id: g.id, title: g.title })}>{g.title}</button> <span class="hint">{g.kindLabel}</span></li>{/each}
        </ul>
      </section>
    {/if}

    <section aria-labelledby="rel-h">
      <h3 id="rel-h">Related</h3>
      {#if related.length}
        <ul class="plain">
          {#each related as l (l.id)}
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
        <LinksPanel entityType="catalog_item" entityId={h.id} bind:links={h.links} />
      </details>
    </section>

    <section aria-labelledby="finds-h">
      <h3 id="finds-h">Finds</h3>
      {#if h.finds.length}
        <ul class="plain">
          {#each h.finds as f (f.id)}<li>{eventStamp(f.foundOn, f.recordedAt)}: {f.harvested ? 'harvested' : 'sighting'}{f.place ? `, ${f.place}` : ''}{f.person ? ` (${f.person})` : ''}</li>{/each}
        </ul>
      {:else}
        <p class="hint">No finds logged.</p>
      {/if}
      <button type="button" onclick={() => open({ name: 'find', catalogItemId: h!.id, title: `Log a find: ${h!.name}` })}>Log a find of {h.name}</button>
    </section>

    <details class="panel">
      <summary>Add your own photo</summary>
      <p class="hint">Your photo is kept inside the encrypted database.</p>
      <div class="row">
        <div class="field">
          <label for="hp-file">Photo</label>
          <input id="hp-file" type="file" accept="image/jpeg,image/png,image/webp" onchange={(e) => (photoFile = e.currentTarget.files?.[0] ?? null)} />
        </div>
        <div class="field"><label for="hp-on">Taken on</label><input id="hp-on" type="date" bind:value={photoOn} /></div>
        <div class="field"><label for="hp-place">Where</label><input id="hp-place" type="text" bind:value={photoPlace} /></div>
      </div>
      {#if photoErr}<p class="error" role="alert">{photoErr}</p>{/if}
      <button type="button" onclick={addPhoto}>Add photo</button>
    </details>
  </article>
{/if}

<style>
  .panel {
    border: 1px solid var(--border);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 1rem;
  }
  .panel.danger,
  .danger-col {
    border: 2px solid var(--danger);
  }
  .danger-title {
    color: var(--danger);
  }
  .tiers {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
    gap: 0 1rem;
  }
  dl dt {
    font-weight: 700;
    margin-top: 0.4rem;
  }
  dl dd {
    margin: 0;
  }
  .facts {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.2rem 1rem;
  }
  .facts dt {
    margin: 0;
  }
  .side {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr));
    gap: 1rem;
  }
  .col {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem;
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
