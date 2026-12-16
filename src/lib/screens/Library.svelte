<!--
  The Reference Library (Phase 4; spec: "Reference library (decided)").

  Search first: one box searches the catalog, guides, quick cards, manuals,
  household documents and finds (full text, offline). Below it, the library
  by kind: quick cards and guides, herbs and fungi, finds, practice, and the
  printed binder. Every page has a Back button and a breadcrumb trail, and
  every link opens its page, so no page is a dead end.
-->
<script lang="ts">
  import { api, errorText, eventStamp, type Guide, type LibraryHit, type LibraryOverview, type SearchGroup } from '../api';
  import { snippetParts, type LibView } from '../library';
  import { announce } from '../stores/announce.svelte';
  import { screenDef, pending } from '../stores/nav.svelte';
  import HerbView from '../components/HerbView.svelte';
  import GuideView from '../components/GuideView.svelte';
  import GuideEditor from '../components/GuideEditor.svelte';
  import FindForm from '../components/FindForm.svelte';
  import PracticePanel from '../components/PracticePanel.svelte';
  import RolePages from '../components/RolePages.svelte';
  import BooksCard from '../components/BooksCard.svelte';
  import { NEVER_PROOF } from '../safety';
  import { printHtml } from '../print';

  type Tab = 'guides' | 'manuals' | 'roles' | 'herbs' | 'finds' | 'practice' | 'binder';
  const TABS: { id: Tab; label: string }[] = [
    { id: 'guides', label: 'Guides and cards' },
    { id: 'manuals', label: 'Manuals' },
    { id: 'roles', label: 'Skills and roles' },
    { id: 'herbs', label: 'Herbs and fungi' },
    { id: 'finds', label: 'Finds' },
    { id: 'practice', label: 'Practice' },
    { id: 'binder', label: 'Binder' },
  ];
  let tab = $state<Tab>('guides');
  // Manuals in the order of knowledge, or by need: Maslow level › trade (author, 2026-12-07, the Ordinis crosswalk).
  let manualOrder = $state<'branch' | 'need'>('branch');
  let practiceGuide = $state<string | null>(null);

  let ov = $state<LibraryOverview | null>(null);
  let loadErr = $state('');
  async function reload() {
    try {
      ov = await api.libraryOverview();
    } catch (e) {
      loadErr = errorText(e);
    }
  }
  reload();

  // ----- pages and the trail -----
  let trail = $state<LibView[]>([{ name: 'home' }]);
  const view = $derived(trail[trail.length - 1]);
  let pageTop: HTMLElement | undefined = $state();
  function open(v: LibView) {
    trail.push(v);
    announce(`Opened ${'title' in v ? v.title : 'Library'}`);
    queueMicrotask(() => pageTop?.focus());
  }
  // Opened from the notice about the books beside the installer: straight to Manuals.
  $effect(() => {
    if (!pending.books) return;
    pending.books = false;
    tab = 'manuals';
  });
  // Skills › Practice it (audit L2): the Practice tab, at a guide whose title names the skill when there is one.
  $effect(() => {
    const skill = pending.practice;
    if (!skill || !ov) return;
    pending.practice = null;
    const words = skill.toLowerCase();
    practiceGuide = ov.guides.find((g) => g.title.toLowerCase().includes(words))?.id ?? null;
    tab = 'practice';
  });
  // Opened from elsewhere (e.g. a town in reach → the map-reading manual).
  $effect(() => {
    const g = pending.guide;
    if (!g) return;
    pending.guide = null;
    trail = [{ name: 'home' }];
    open({ name: 'guide', id: g.id, title: g.title });
  });
  function backOne() {
    if (trail.length > 1) trail.pop();
    if (trail.length === 1) reload();
    queueMicrotask(() => pageTop?.focus());
  }
  function home() {
    trail = [{ name: 'home' }];
    reload();
  }
  function crumb(i: number) {
    trail = trail.slice(0, i + 1);
    if (i === 0) reload();
  }

  // ----- search -----
  let query = $state('');
  let hits = $state<LibraryHit[]>([]);
  let searched = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Filter by (user, 2026-11-24): what kind of page, and for manuals, which branch of knowledge.
  const FILTERS: { id: SearchGroup | null; label: string }[] = [
    { id: null, label: 'All' },
    { id: 'guides', label: 'Guides and cards' },
    { id: 'manuals', label: 'Manuals' },
    { id: 'herbs', label: 'Herbs and fungi' },
    { id: 'finds', label: 'Finds' },
    { id: 'catalog', label: 'Supplies catalog' },
  ];
  let filter = $state<SearchGroup | null>(null);
  let branch = $state('');
  function setFilter(f: SearchGroup | null) {
    filter = f;
    if (f !== 'manuals') branch = '';
    onQuery(true);
  }
  function onQuery(now = false) {
    clearTimeout(timer);
    const q = query.trim();
    if (q.length < 2) {
      hits = [];
      searched = false;
      return;
    }
    timer = setTimeout(async () => {
      hits = await api.librarySearch(q, filter, filter === 'manuals' && branch ? branch : null).catch(() => []);
      searched = true;
    }, now ? 0 : 200);
  }
  function openHit(h: LibraryHit) {
    if (h.kind === 'guide') open({ name: 'guide', id: h.id, title: h.title });
    else if (h.kind === 'catalog_item') open({ name: 'herb', id: h.id, title: h.title });
    else {
      tab = 'finds';
      query = '';
      hits = [];
    }
  }

  // ----- finds -----
  let finds = $state<import('../api').FindRow[]>([]);
  $effect(() => {
    if (tab === 'finds' && view.name === 'home') api.finds().then((f) => (finds = f)).catch(() => {});
  });

  // ----- binder -----
  let binderMsg = $state('');
  async function printBinder() {
    binderMsg = '';
    try {
      await printHtml(await api.binderHtml(null));
      await api.binderPrinted();
      binderMsg = 'Sent to the print dialog.';
      await reload();
    } catch (e) {
      binderMsg = errorText(e);
    }
  }
  async function exportBinder() {
    binderMsg = '';
    const path = await api.chooseHtmlPath('Adjuvandum binder.html');
    if (!path) return;
    try {
      await api.exportBinder(path, null);
      binderMsg = 'Saved. Open the file in a web browser and print it.';
      announce(binderMsg);
      await reload();
    } catch (e) {
      binderMsg = errorText(e);
    }
  }

  const herbGroups = $derived(ov ? [...new Set(ov.herbs.map((h) => h.group))] : []);
  const KIND_ORDER = ['quick_card', 'guide', 'document', 'recipe', 'note'];
  // Manuals in the order of knowledge (user, 2026-11-24): Branch › Subject › Section.
  // A manual's topic names its one shelf, chosen by its end; the order and each
  // branch's definition come from the manifest.
  const manuals = $derived(ov ? ov.guides.filter((g) => g.kind === 'manual') : []);
  // The Library's own guides and cards sit on their shelves too, beside the manuals.
  const shelved = $derived(ov ? ov.guides.filter((g) => g.kind === 'manual' || (g.origin === 'seed' && g.topic)) : []);
  const shelves = $derived.by(() => {
    const at = (t: string | null) => (t ?? '').split(' › ');
    const known = new Set<string>();
    const branches = (ov?.branches ?? [])
      .map((b) => ({
        ...b,
        subjects: b.subjects
          .map((s) => {
            const list = shelved.filter((m) => at(m.topic)[0] === b.name && at(m.topic)[1] === s.name);
            list.forEach((m) => known.add(m.id));
            // Books shelved elsewhere and also listed here (never a second copy): "shelved in ...".
            const also = (s.also ?? []).flatMap((x) => {
              const m = shelved.find((g) => g.id === x.id);
              return m ? [{ ...m, alsoIn: x.section, home: at(m.topic).slice(1).join(' › ') }] : [];
            });
            const parts = [...(list.some((m) => !at(m.topic)[2]) || !s.sections.length ? [''] : []), ...s.sections];
            const sections = parts.map((p) => ({
              name: p,
              list: [...list.filter((m) => (at(m.topic)[2] ?? '') === p).map((m) => ({ ...m, home: '' })), ...also.filter((m) => m.alsoIn === p)],
            }));
            return { ...s, count: list.length, sections: sections.filter((p) => p.list.length) };
          })
          .filter((s) => s.count),
      }))
      .filter((b) => b.subjects.length);
    return { branches, other: manuals.filter((m) => !known.has(m.id)) };
  });
  const gaps = $derived(ov ? ov.coverage.filter((c) => c.guides.length === 0) : []);
  const KIND_HEAD: Record<string, string> = {
    quick_card: 'Quick cards', guide: 'Guides', manual: 'Manuals', document: 'Household documents', recipe: 'Family recipes', note: 'Notes',
  };
  function startPractice(g: Guide) {
    practiceGuide = g.id;
    tab = 'practice';
    home();
  }
</script>

<h1 id="screen-title" tabindex="-1">Library</h1>

{#if trail.length > 1}
  <nav aria-label="Breadcrumb" class="crumbs">
    <ol>
      {#each trail as t, i (i)}
        <li>
          {#if i < trail.length - 1}
            <button type="button" class="linkish" onclick={() => crumb(i)}>{t.name === 'home' ? 'Library' : t.title}</button>
          {:else}
            <span aria-current="page">{t.name === 'home' ? 'Library' : t.title}</span>
          {/if}
        </li>
      {/each}
    </ol>
  </nav>
  <button type="button" onclick={backOne}>Back</button>
{/if}

<div class="page" tabindex="-1" bind:this={pageTop}>
  {#if view.name === 'herb'}
    <section class="card"><HerbView id={view.id} {open} /></section>
  {:else if view.name === 'guide'}
    <section class="card"><GuideView id={view.id} {open} onpractice={startPractice} ondeleted={backOne} /></section>
  {:else if view.name === 'edit'}
    <section class="card">
      <GuideEditor
        id={view.id}
        onsaved={(id, title) => {
          trail.pop();
          if (!trail.some((t) => t.name === 'guide' && t.id === id)) open({ name: 'guide', id, title });
        }}
        oncancel={backOne}
      />
    </section>
  {:else if view.name === 'find'}
    <section class="card">
      <FindForm catalogItemId={view.catalogItemId} herbs={ov?.herbs ?? []} onsaved={backOne} oncancel={backOne} />
    </section>
  {:else}
    <p class="hint">{screenDef('library').blurb}</p>

    <section class="card" aria-labelledby="ls-h">
      <h2 id="ls-h">Search the library</h2>
      <div class="field">
        <label for="lib-search">Search guides, herbs, fungi, manuals and finds</label>
        <input id="lib-search" type="search" autocomplete="off" bind:value={query} oninput={() => onQuery()} />
      </div>
      <div class="row filters" role="group" aria-label="Filter by">
        <span class="hint" aria-hidden="true">Filter by:</span>
        {#each FILTERS as f (f.label)}
          <button type="button" aria-pressed={filter === f.id} aria-label={`Filter by ${f.label}`} onclick={() => setFilter(f.id)}>{f.label}</button>
        {/each}
      </div>
      {#if filter === 'manuals' && ov}
        <div class="field">
          <label for="lib-branch">Branch of knowledge</label>
          <select id="lib-branch" bind:value={branch} onchange={() => onQuery(true)}>
            <option value="">All five branches</option>
            {#each ov.branches as b (b.name)}<option value={b.name}>{b.numeral}. {b.name}</option>{/each}
          </select>
        </div>
      {/if}
      <p class="sr-only" role="status">{searched ? `${hits.length} results` : ''}</p>
      {#if searched && hits.length === 0}<p class="hint">Nothing found.</p>{/if}
      {#if hits.length}
        <ul class="hits" aria-label="Search results">
          {#each hits as h (h.kind + h.id)}
            <li>
              <button type="button" onclick={() => openHit(h)} class:danger={h.dangerous}>
                <span class="hit-title">{#if h.dangerous}<span aria-hidden="true">⚠ </span>{/if}{h.title}</span>
                <span class="hint">{h.label}</span>
                <span class="snip">{#each snippetParts(h.snippet) as part, i (i)}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <div class="tabs" role="group" aria-label="Library sections">
      {#each TABS as t (t.id)}
        <button type="button" aria-pressed={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>
      {/each}
    </div>

    {#if loadErr}<p class="error" role="alert">{loadErr}</p>{/if}
    {#if !ov}
      <p role="status">Loading…</p>
    {:else if tab === 'guides'}
      <section class="card" aria-labelledby="lg-h">
        <h2 id="lg-h">Guides and cards</h2>
        <button type="button" class="primary" onclick={() => open({ name: 'edit', id: null, title: 'Add to the library' })}>Add a note, recipe, guide or document</button>
        {#each KIND_ORDER as k (k)}
          {@const list = ov.guides.filter((g) => g.kind === k)}
          {#if list.length}
            <h3>{KIND_HEAD[k]}</h3>
            <ul class="list">
              {#each list as g (g.id)}
                  <li>
                    <button type="button" class="linkish" onclick={() => open({ name: 'guide', id: g.id, title: g.title })}>{g.title}</button>
                    {#if g.summary}<span class="hint"> {g.summary}</span>{/if}
                  </li>
              {/each}
            </ul>
          {/if}
        {/each}
        {#if ov.unmatched.length}
          <p class="hint">Flagged for review: {ov.unmatched.map((u) => `${u.guide} needs “${u.name}”, which is not in the catalog`).join('; ')}.</p>
        {/if}
      </section>
    {:else if tab === 'manuals'}
      <BooksCard />
      <section class="card" aria-labelledby="lm-h">
        <h2 id="lm-h">Manuals</h2>
        <p class="hint">
          {manuals.length} public-domain manuals in the order of knowledge: branch, then subject, then section. Each book sits on one shelf, chosen by
          what it is for; the skill families below show its other uses. Open a subject to see its manuals.
        </p>
        <div class="order" role="group" aria-label="Order the manuals">
          <button type="button" aria-pressed={manualOrder === 'branch'} onclick={() => (manualOrder = 'branch')}>By branch of knowledge</button>
          <button type="button" aria-pressed={manualOrder === 'need'} onclick={() => (manualOrder = 'need')}>By need (Maslow level and trade)</button>
        </div>
        {#if manualOrder === 'need'}
          <p class="hint">
            The same books, by the need they serve most basically: each trade sits at the Maslow level most of its skills serve
            (the skills library), and a book is listed under every trade it serves. Doce Me, the companion learning app, uses this order too.
          </p>
          {#each ov.byNeed ?? [] as l (l.tier)}
            {#if l.trades.length}
              <section class="branch" aria-labelledby={`need-${l.tier}`}>
                <h3 id={`need-${l.tier}`}>{l.tier}. {l.name}</h3>
                {#each l.trades as t (t.name)}
                  <details class="shelf">
                    <summary><strong>{t.name}</strong> <span class="hint">({t.books.length})</span></summary>
                    <ul class="list">
                      {#each t.books as g (g.id)}
                        <li>
                          <button type="button" class="linkish" onclick={() => open({ name: 'guide', id: g.id, title: g.title })}>{g.title}</button>
                          {#if !g.home}<span class="hint"> (also serves a more basic need)</span>{/if}
                        </li>
                      {/each}
                    </ul>
                  </details>
                {/each}
              </section>
            {/if}
          {/each}
        {:else}
        {#each shelves.branches as b (b.name)}
          <section class="branch" aria-labelledby={`br-${b.numeral}`}>
            <h3 id={`br-${b.numeral}`}>{b.numeral}. {b.name}</h3>
            <p class="definition">{b.definition}</p>
            <p class="hint">After {b.basis}</p>
            {#each b.subjects as s (s.name)}
              <details class="shelf">
                <summary><strong>{s.name}</strong> <span class="hint">({s.count}) {s.about}</span></summary>
                {#each s.sections as sec (sec.name)}
                  {#if sec.name}<h4 class="section">{sec.name}</h4>{/if}
                  <ul class="list">
                    {#each sec.list as g (g.id)}
                      <li>
                        <button type="button" class="linkish" onclick={() => open({ name: 'guide', id: g.id, title: g.title })}>{g.title}</button>
                        {#if g.kind !== 'manual'}<span class="hint"> ({g.kindLabel})</span>{/if}
                        {#if g.home}<span class="hint"> (shelved in {g.home})</span>{:else if g.summary}<span class="hint"> {g.summary}</span>{/if}
                      </li>
                    {/each}
                  </ul>
                {/each}
              </details>
            {/each}
          </section>
        {/each}
        {/if}
        {#if shelves.other.length && manualOrder === 'branch'}
          <details class="shelf">
            <summary><strong>Not yet shelved</strong> <span class="hint">({shelves.other.length})</span></summary>
            <ul class="list">
              {#each shelves.other as g (g.id)}
                <li><button type="button" class="linkish" onclick={() => open({ name: 'guide', id: g.id, title: g.title })}>{g.title}</button></li>
              {/each}
            </ul>
          </details>
        {/if}
        <h3>Skills and the manuals that teach them</h3>
        <p class="hint">
          Every family of skills in the skills library should have at least one guide or manual.
          {gaps.length ? `Still missing: ${gaps.map((g) => g.family).join(', ')}.` : 'Every family has at least one.'}
        </p>
        <details class="shelf">
          <summary>Show each skill family</summary>
          <table class="data">
            <caption class="sr-only">Skill families and how many guides and manuals serve each</caption>
            <thead><tr><th scope="col">Skill family</th><th scope="col" class="num">Skills</th><th scope="col">Guides and manuals</th></tr></thead>
            <tbody>
              {#each ov.coverage as c (c.family)}
                <tr>
                  <th scope="row">{c.family}</th>
                  <td class="num">{c.skills.length}</td>
                  <td>{#if c.guides.length}{c.guides.length}: {c.guides.slice(0, 3).map(([, t]) => t).join('; ')}{c.guides.length > 3 ? '…' : ''}{:else}<span class="cue warn">None yet</span>{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </details>
      </section>
    {:else if tab === 'herbs'}
      <section class="card" aria-labelledby="lh-h">
        <h2 id="lh-h">Herbs and fungi</h2>
        <p class="hint">
          Each page shows Tier 1 (clinical evidence) and Tier 2 (traditional and field use) separately, the safety notes, and look-alikes
          side by side. {NEVER_PROOF}
          {#if !ov.photosInstalled}The photo library is not installed on this computer.{/if}
        </p>
        {#each herbGroups as grp (grp)}
          {@const list = ov.herbs.filter((h) => h.group === grp)}
          <h3 class:danger-h={list.some((h) => h.dangerous)}>{grp}</h3>
          <ul class="list cols">
            {#each list as h (h.id)}
              <li>
                <button type="button" class="linkish" onclick={() => open({ name: 'herb', id: h.id, title: h.name })}>
                  {#if h.dangerous}<span aria-hidden="true">⚠ </span>{/if}{h.name}
                </button>
                {#if h.dangerous}<span class="sr-only"> (dangerous)</span>{/if}
              </li>
            {/each}
          </ul>
        {/each}
      </section>
    {:else if tab === 'finds'}
      <section class="card" aria-labelledby="lf-h">
        <h2 id="lf-h">Finds</h2>
        <p class="hint">Plants and mushrooms found in the wild. A mushroom find needs the identification checklist first.</p>
        <button type="button" class="primary" onclick={() => open({ name: 'find', catalogItemId: null, title: 'Log a find' })}>Log a find</button>
        {#if finds.length === 0}
          <p class="hint">No finds logged yet.</p>
        {:else}
          <table class="data">
            <caption class="sr-only">Finds, newest first</caption>
            <thead><tr><th scope="col">Date</th><th scope="col">What</th><th scope="col">Where</th><th scope="col">Who</th><th scope="col">Taken?</th></tr></thead>
            <tbody>
              {#each finds as f (f.id)}
                <tr>
                  <td>{eventStamp(f.foundOn, f.recordedAt)}</td>
                  <th scope="row">
                    {#if f.catalogItemId}
                      <button type="button" class="linkish" onclick={() => open({ name: 'herb', id: f.catalogItemId!, title: f.name })}>{f.name}</button>
                    {:else}{f.name}{/if}
                  </th>
                  <td>{f.place ?? ''}</td>
                  <td>{f.person ?? ''}</td>
                  <td>{f.harvested ? `Harvested${f.gardenGrown ? ' (garden)' : ''}${f.amount ? `: ${f.amount}` : ''}` : 'Sighting'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>
    {:else if tab === 'roles'}
      <RolePages onopen={(id, title) => open({ name: 'guide', id, title })} />
    {:else if tab === 'practice'}
      <section class="card"><PracticePanel guides={ov.guides} startGuideId={practiceGuide} /></section>
    {:else if tab === 'binder'}
      <section class="card" aria-labelledby="lb-h">
        <h2 id="lb-h">The printed binder</h2>
        <p>
          For when the power is out: quick cards (one per page), guides, the dangerous plants and fungi to know on sight, every herb and fungus
          page, and your own notes and recipes. Sections are numbered, and links become “see §12”.
        </p>
        <p>
          {#if ov.binder.printedAt}
            Last saved for printing {ov.binder.printedAt.slice(0, 10)}.
            {#if ov.binder.changedSince.length || ov.binder.catalogChanged}
              <strong>Changed since:</strong> {ov.binder.changedSince.join(', ')}{ov.binder.catalogChanged ? (ov.binder.changedSince.length ? '; ' : '') + 'the catalog was updated' : ''}. Reprint it.
            {:else}
              Nothing has changed since.
            {/if}
          {:else}
            Not printed yet.
          {/if}
        </p>
        <p class="hint">
          Print sends it straight to Windows' print dialog, which can also make a PDF ("Microsoft Print to PDF"). Save as a file keeps a copy
          to print later or on another computer. Either way the copy is not encrypted: it holds your notes and recipes, so keep it somewhere safe.
        </p>
        <div class="row">
          <button type="button" class="primary" onclick={printBinder}>Print the binder</button>
          <button type="button" onclick={exportBinder}>Save the binder as a file</button>
        </div>
        {#if binderMsg}<p role="status">{binderMsg}</p>{/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .order {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0.5rem 0;
  }
  .crumbs ol {
    list-style: none;
    padding: 0;
    margin: 0 0 0.5rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .crumbs li:not(:last-child)::after {
    content: '›';
    margin-left: 0.4rem;
    color: var(--text-muted);
  }
  .page:focus {
    outline: none;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin: 0 0 1rem;
  }
  .tabs button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
    border-color: var(--accent);
  }
  .hits {
    list-style: none;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-width: 52rem;
  }
  .hits button {
    width: 100%;
    text-align: left;
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.1rem 1rem;
  }
  .hits button.danger {
    border-color: var(--danger);
  }
  .hit-title {
    font-weight: 700;
  }
  .snip {
    grid-column: 1 / -1;
    font-size: 0.9rem;
    color: var(--text-muted);
  }
  mark {
    background: var(--accent);
    color: var(--on-accent);
  }
  .list {
    list-style: none;
    padding: 0;
  }
  .list li {
    margin: 0.3rem 0;
  }
  .cols {
    columns: 16rem;
  }
  .branch {
    margin: 1.25rem 0 0.5rem;
  }
  .branch h3 {
    margin-bottom: 0.25rem;
  }
  .definition {
    max-width: 46rem;
    margin: 0.25rem 0;
  }
  .shelf {
    margin: 0.4rem 0;
  }
  .filters {
    flex-wrap: wrap;
    align-items: center;
    margin: 0.5rem 0;
  }
  .shelf summary {
    cursor: pointer;
    min-height: 2rem;
  }
  .shelf .section {
    font-size: 1rem;
    margin: 0.75rem 0 0.25rem 1rem;
  }
  .danger-h {
    color: var(--danger);
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 0;
    text-align: left;
  }
</style>
