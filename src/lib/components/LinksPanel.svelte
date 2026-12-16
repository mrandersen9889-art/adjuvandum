<!--
  Typed two-way links for one record. A link added here also appears on the
  other record, worded from its side ("Needs" here shows as "Used by" there).
-->
<script lang="ts">
  import { api, errorText, type EntityType, type Hit, type LinkView } from '../api';
  import { LINK_KINDS } from '../entry';
  import { announce } from '../stores/announce.svelte';

  let { entityType, entityId, links = $bindable() }: { entityType: EntityType; entityId: string; links: LinkView[] } = $props();

  let adding = $state(false);
  let linkType = $state('needs');
  let query = $state('');
  let hits = $state<Hit[]>([]);
  let error = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  const KIND_WORD: Record<EntityType, string> = {
    product: 'Yours',
    catalog_item: 'Catalog',
    location: 'Location',
    person: 'Person',
    stress_event: 'Event',
    guide: 'Guide',
    forage_find: 'Find',
    photo: 'Photo',
    practice_log: 'Practice',
    skill: 'Skill',
    task: 'Task',
    goal: 'Goal',
  };

  function onQuery() {
    clearTimeout(timer);
    const q = query.trim();
    if (q.length < 2) return void (hits = []);
    timer = setTimeout(async () => {
      hits = (await api.search(q, ['product', 'catalog_item', 'guide', 'location', 'person']).catch(() => [])).filter(
        (h) => !(h.kind === entityType && h.id === entityId),
      );
    }, 150);
  }

  async function add(h: Hit) {
    error = '';
    try {
      await api.addLink(entityType, entityId, linkType, h.kind, h.id);
      links = await api.linksFor(entityType, entityId);
      const label = LINK_KINDS.find((k) => k.type === linkType)?.label ?? linkType;
      announce(`Linked: ${label} ${h.name}`);
      adding = false;
      query = '';
      hits = [];
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove(l: LinkView) {
    try {
      await api.removeLink(l.id);
      links = await api.linksFor(entityType, entityId);
      announce(`Link to ${l.otherName} removed`);
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<section class="card" aria-labelledby="links-h">
  <h3 id="links-h">Links</h3>
  {#if links.length === 0}
    <p class="hint">No links yet. Links connect what this needs, what it substitutes for, what it works with, and where it comes from.</p>
  {:else}
    <ul class="links">
      {#each links as l (l.id)}
        <li>
          <span class="label">{l.label}</span>
          <span>{l.otherName}</span>
          <span class="hint">{KIND_WORD[l.otherType]}{l.origin === 'seed' ? ' · from the catalog' : ''}</span>
          {#if l.origin === 'household'}
            <button type="button" onclick={() => remove(l)} aria-label={`Remove link: ${l.label} ${l.otherName}`}>Remove</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if adding}
    <div class="row add">
      <div class="field">
        <label for="link-type">This item…</label>
        <select id="link-type" bind:value={linkType}>
          {#each LINK_KINDS as k (k.type)}<option value={k.type}>{k.label}</option>{/each}
        </select>
      </div>
      <div class="field grow">
        <label for="link-search">…which record?</label>
        <input id="link-search" type="search" autocomplete="off" bind:value={query} oninput={onQuery} />
      </div>
    </div>
    {#if hits.length}
      <ul class="hits" aria-label="Records to link">
        {#each hits as h (h.kind + h.id)}
          <li><button type="button" onclick={() => add(h)}>{h.name} <span class="hint">{KIND_WORD[h.kind]} · {h.detail}</span></button></li>
        {/each}
      </ul>
    {/if}
    <button type="button" onclick={() => (adding = false)}>Cancel</button>
  {:else}
    <button type="button" onclick={() => (adding = true)}>Add a link</button>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .links,
  .hits {
    list-style: none;
    padding: 0;
    margin: 0 0 1rem;
  }
  .links li {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .label {
    font-weight: 700;
    min-width: 9rem;
  }
  .hits button {
    width: 100%;
    text-align: left;
    margin-bottom: 0.2rem;
  }
  .add {
    align-items: flex-end;
  }
  .grow {
    flex: 1;
  }
</style>
