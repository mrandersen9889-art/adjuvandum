<!--
  Prepare for a visit (Phase 9 stage 3, step 1; docs/phase9-intake.md, "The Table").

  Background: everything this household could tell the other, worked out when the screen opens
  (community/visit.rs), every category whether it is on or not, so nothing goes out unseen.
  Foreground: the heads sit down together, untick what that household should not see, list what
  to bring, ask, talk over and promise, and agree once. Unticking is the same switch as "What we
  share" on the household's card. The list can be jotted down by anyone ("Save the list"); it
  counts as changed until both agree again. Go to the Table (step 2) starts from this.
-->
<script lang="ts">
  import { api, errorText, type CategoryPreview, type CommunityView, type Contact, type ProductRow, type Visit, type VisitItem, type VisitKind } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from './ApprovalBox.svelte';

  let { v, outside, peerId = null, onchanged }: { v: CommunityView; outside: Contact[]; peerId?: string | null; onchanged?: () => void } = $props();

  const KINDS: [VisitKind, string, string][] = [
    ['bring', 'To bring, lend or do for them', 'For example: two dozen eggs; lend the chainsaw; help with the roof'],
    ['ask', 'To ask them for', 'For example: help splitting wood; a ride to the clinic'],
    ['talk', 'To talk over', 'For example: a drill together in spring; who checks on the Browns'],
    ['promise', 'To promise', 'For example: firewood on Saturday'],
  ];

  const live = $derived(v.peers.filter((p) => !p.revokedOn));
  // svelte-ignore state_referenced_locally
  let chosen = $state<string>(peerId ?? '');
  let visit = $state<Visit | null>(null);
  let draft = $state<{ cats: string[]; contacts: string[]; items: VisitItem[]; notes: string; agreed: string[] }>({ cats: [], contacts: [], items: [], notes: '', agreed: [] });
  let add = $state<{ kind: VisitKind; what: string; productId: string; quantity: number; sort: Sort; skill: string }>({ kind: 'bring', what: '', productId: '', quantity: 1, sort: 'stock', skill: '' });
  // What a thing to bring or promise is (author, 2026-11-30): one of our things, a skill someone here can
  // teach (practiced or better), work, or something else. It goes on the Table as that kind.
  type Sort = 'stock' | 'skill' | 'work' | 'other';
  const SORT_KIND = { stock: 'good', skill: 'skill', work: 'service', other: 'good' } as const;
  let teachable = $state<string[]>([]);
  api.personSkills().then((s) => (teachable = [...new Set(s.filter((x) => x.level >= 2).map((x) => x.skill))].sort())).catch(() => {});
  // "To bring" and "To promise" can be one of our own things (the author, 2026-11-28): how many we have is read fresh.
  let products = $state<ProductRow[]>([]);
  api.products(null, null).then((p) => (products = p)).catch(() => {});
  const fromStock = $derived(add.kind === 'bring' || add.kind === 'promise');
  let msg = $state('');
  let err = $state('');
  let busy = $state(false);

  const say = (m: string) => {
    msg = m;
    err = '';
    announce(m);
  };
  const fail = (e: unknown) => {
    err = errorText(e);
    msg = '';
    announce(err);
  };

  $effect(() => {
    if (!chosen && live.length === 1) chosen = live[0].id;
  });
  $effect(() => {
    if (chosen) load(chosen);
    else visit = null;
  });

  /** keepTicks: after saving only the list, keep the ticks not yet agreed. */
  function fill(x: Visit, keepTicks = false) {
    visit = x;
    // Everything is ticked to start; untick what they should not see.
    const cats = keepTicks ? draft.cats : x.fresh ? x.categories.filter((c) => c.allowed).map((c) => c.id) : x.categories.filter((c) => c.shared).map((c) => c.id);
    const contacts = keepTicks ? draft.contacts : [...x.contacts];
    draft = { cats, contacts, items: x.items.map((i) => ({ ...i })), notes: x.notes, agreed: [] };
  }
  async function load(id: string) {
    try {
      fill(await api.communityVisit(id));
    } catch (e) {
      fail(e);
    }
  }

  const sharingChanged = $derived(!!visit && (visit.fresh || draft.cats.slice().sort().join() !== visit.categories.filter((c) => c.shared).map((c) => c.id).sort().join()));

  function toggleCat(c: CategoryPreview, on: boolean) {
    draft.cats = on ? [...new Set([...draft.cats, c.id])] : draft.cats.filter((x) => x !== c.id);
  }
  function toggleContact(id: string, on: boolean) {
    draft.contacts = on ? [...new Set([...draft.contacts, id])] : draft.contacts.filter((x) => x !== id);
  }
  function addItem() {
    // Written as a lesson under another kind: it is a skill to teach (hand-test 2026-11-30).
    if (fromStock && add.sort !== 'skill' && !add.productId && /^(teach(ing)?|lesson)/i.test(add.what.trim())) {
      add.sort = 'skill';
      err = teachable.length ? 'That is a lesson: choose which of your skills to teach.' : 'That is a lesson, and no one here has a skill recorded at "Practiced" or better yet (Household).';
      return;
    }
    const sort: Sort | null = fromStock ? add.sort : null;
    const p = sort === 'stock' && add.productId ? products.find((x) => x.id === add.productId) : undefined;
    if (sort === 'skill' && !add.skill) {
      err = 'Choose the skill to teach.';
      return;
    }
    const what = sort === 'skill' ? `Teach ${add.skill.toLowerCase()}` : add.what.trim() || (p ? `${p.brand ? `${p.brand} ` : ''}${p.name}` : '');
    if (!what) {
      err = 'Write a few words saying what it is, or choose it from the inventory.';
      return;
    }
    draft.items = [
      ...draft.items,
      { id: null, kind: add.kind, what, lifeline: null, productId: p ? p.id : null, quantity: p ? add.quantity : null, tableKind: sort ? SORT_KIND[sort] : null },
    ];
    add.skill = '';
    say(`Added to the list: ${what}. Save the list, or agree, to keep it.`);
    add.what = '';
    add.productId = '';
    add.quantity = 1;
  }
  function removeItem(i: number) {
    const gone = draft.items[i];
    draft.items = draft.items.filter((_, k) => k !== i);
    say(`Taken off the list: ${gone.what}.`);
  }

  async function saveList() {
    if (!visit) return;
    busy = true;
    try {
      const pending = sharingChanged;
      fill(await api.communityVisitDraft(visit.peerId, draft.items, draft.notes), true);
      say(pending ? 'List saved. What you share changes only once you both agree.' : 'List saved.');
      onchanged?.();
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }
  async function agree() {
    if (!visit) return;
    busy = true;
    try {
      const name = visit.peer;
      fill(await api.communityVisitAgree(visit.peerId, draft.cats, draft.contacts, draft.items, draft.notes, draft.agreed));
      say(`Ready for the visit to ${name}${name.endsWith(".") ? "" : "."}`);
      onchanged?.();
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  const status = $derived.by(() => {
    if (!visit) return '';
    if (!visit.agreedAt) return 'Not prepared yet.';
    const on = visit.agreedAt.slice(0, 10);
    return visit.changedSince ? `Changed since ${visit.agreedBy} agreed on ${on}: agree again before you go.` : `Ready: agreed by ${visit.agreedBy} on ${on}.`;
  });
</script>

<section class="card" aria-labelledby="vp-h">
  <h2 id="vp-h">Prepare for a visit</h2>
  <p class="lead">
    Sit down together before you go. Everything you could tell them is shown below and ticked; <strong>untick anything this household should not
    see</strong>. Then list what to bring, ask, talk over and promise. Agree once, here; at the Table, one of you can carry on.
  </p>

  {#if !live.length}
    <p class="hint">Meet a household first (Start here, 1).</p>
  {:else}
    <label class="field">
      <span>Which household are you visiting?</span>
      <select bind:value={chosen}>
        <option value="" disabled>Choose a household</option>
        {#each live as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </label>
  {/if}

  {#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}

  {#if visit}
    <p class="status" class:ready={visit.agreedAt && !visit.changedSince}>{status}</p>
    <p class="hint">
      {visit.theirNewsDays === null
        ? `No news from ${visit.peer} yet: it arrives when you go to the Table.`
        : visit.theirNewsDays === 0
          ? `Their latest news came today.`
          : `Their latest news is ${visit.theirNewsDays} ${visit.theirNewsDays === 1 ? 'day' : 'days'} old.`}
    </p>

    <h3 id="vp-see">What {visit.peer} would see</h3>
    {#if visit.fresh}<p class="hint">Nothing has been shared with {visit.peer} yet, so everything starts ticked.</p>{/if}
    <ul class="cats" aria-labelledby="vp-see">
      {#each visit.categories as c (c.id)}
        <li class:blocked={!draft.cats.includes(c.id)}>
          <label class="check">
            <input type="checkbox" checked={draft.cats.includes(c.id)} disabled={!c.allowed} aria-describedby={`vp-l-${c.id}`} onchange={(e) => toggleCat(c, e.currentTarget.checked)} />
            <strong>{c.label}</strong>{#if c.allowed && !draft.cats.includes(c.id)}<span class="tag">blocked</span>{/if}
          </label>
          <ul class="lines" id={`vp-l-${c.id}`}>
            {#each c.lines as l, i (i)}<li>{l}</li>{/each}
          </ul>
          {#if c.id === 'contacts' && draft.cats.includes('contacts')}
            <fieldset>
              <legend>Contacts to share (one by one)</legend>
              {#each outside as o (o.id)}
                <label class="check"><input type="checkbox" checked={draft.contacts.includes(o.id)} onchange={(e) => toggleContact(o.id, e.currentTarget.checked)} /> {o.name}{o.trade ? `, ${o.trade}` : ''}</label>
              {:else}
                <p class="hint">No outside contacts yet (Relationships).</p>
              {/each}
            </fieldset>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="never"><strong>Never shared, with anyone:</strong> your items, how many you have, where they are kept, and your street address.</p>

    <h3>Already between us</h3>
    {#if !visit.loans.length && !visit.requests.length}
      <p class="hint">No loans out and no open requests between you.</p>
    {:else}
      <ul>
        {#each visit.loans as l, i (i)}
          <li>
            {l.direction === 'given' ? `Ours, with them: ${l.what}` : `Theirs, with us: ${l.what}`}{l.returnDue ? `, due back ${l.returnDue}` : ''}{#if l.overdue}<span class="tag warn">overdue</span>{/if}
          </li>
        {/each}
        {#each visit.requests as r, i (i)}
          <li>
            {r.side === 'ours' ? `We asked them (${r.kind}): ${r.what}` : `They asked us (${r.kind}): ${r.what}`}{#if r.urgent}<span class="tag warn">urgent</span>{/if}{#if r.answered}<span class="tag">answered</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}

    <h3>Our list for the visit</h3>
    {#each KINDS as [k, label] (k)}
      {@const mine = draft.items.map((it, i) => ({ it, i })).filter((x) => x.it.kind === k)}
      {#if mine.length}
        <h4>{label}</h4>
        <ul class="items">
          {#each mine as { it, i } (i)}
            <li>
              <input type="text" aria-label={`${label}: item ${i + 1}`} bind:value={draft.items[i].what} />
              {#if it.productId}<span class="hint">{it.quantity ?? 1} to bring{it.onHand != null ? `; ${it.onHand} ${it.unit ?? ''} on hand now` : ''}</span>{/if}
              <button type="button" onclick={() => removeItem(i)} aria-label={`Remove ${it.what}`}>Remove</button>
            </li>
          {/each}
        </ul>
      {/if}
    {/each}
    <div class="add" role="group" aria-label="Add to the list">
      <label class="field">
        <span>Kind</span>
        <select bind:value={add.kind}>
          {#each KINDS as [k, label] (k)}<option value={k}>{label}</option>{/each}
        </select>
      </label>
      {#if fromStock}
        <label class="field">
          <span>What is it?</span>
          <select bind:value={add.sort}>
            <option value="stock">One of our things (from the inventory)</option>
            <option value="skill" disabled={teachable.length === 0}>A skill to teach{teachable.length === 0 ? ' (no one has one recorded yet)' : ''}</option>
            <option value="work">Work or help</option>
            <option value="other">Something else</option>
          </select>
        </label>
      {/if}
      {#if fromStock && add.sort === 'skill'}
        <label class="field">
          <span>Skill to teach</span>
          <select bind:value={add.skill}>
            <option value="">Choose…</option>
            {#each teachable as s (s)}<option value={s}>{s}</option>{/each}
          </select>
        </label>
      {/if}
      {#if fromStock && add.sort === 'stock'}
        <label class="field">
          <span>From our inventory</span>
          <select bind:value={add.productId}>
            <option value="">Not from the inventory</option>
            {#each products as p (p.id)}<option value={p.id}>{p.brand ? `${p.brand} ` : ''}{p.name}</option>{/each}
          </select>
        </label>
        {#if add.productId}
          <label class="field">
            <span>How many</span>
            <input type="number" min="0" step="any" bind:value={add.quantity} />
          </label>
        {/if}
      {/if}
      {#if !(fromStock && add.sort === 'skill')}
      <label class="field grow">
        <span>What</span>
        <input type="text" bind:value={add.what} placeholder={KINDS.find((x) => x[0] === add.kind)?.[2]} onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addItem())} />
      </label>
      {/if}
      <button type="button" onclick={addItem}>Add to the list</button>
    </div>

    <label class="field">
      <span>Notes for the visit (only for us)</span>
      <textarea rows="3" bind:value={draft.notes}></textarea>
    </label>

    <p class="actions">
      <button type="button" disabled={busy} onclick={saveList}>Save the list</button>
      <span class="hint">Anyone in the household can jot things down; it waits for both of you to agree.</span>
    </p>

    <ApprovalBox id={`vp-agree-${visit.peerId}`} deciders={v.deciders} problem={v.decidersProblem} bind:agreed={draft.agreed} />
    <button type="button" class="primary" disabled={busy} onclick={agree}>We agree: ready for the visit</button>
    <p class="actions">
      <button type="button" disabled={busy} onclick={() => api.tableOpen(visit!.peerId).catch((e) => (err = errorText(e)))}>Go to the Table with {visit.peer}</button>
      <span class="hint">When you are together: the Table opens in its own window and finds them on the same Wi-Fi.</span>
    </p>
  {/if}
</section>

<style>
  .lead {
    max-width: 48rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    margin: 0.5rem 0;
    max-width: 40rem;
  }
  .field.grow {
    flex: 1;
  }
  .status {
    font-weight: bold;
  }
  .status.ready {
    border-left: 4px solid var(--accent);
    padding-left: 0.5rem;
  }
  .cats {
    list-style: none;
    padding: 0;
  }
  .cats > li {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem;
    margin: 0.4rem 0;
  }
  .cats > li.blocked .lines {
    text-decoration: line-through;
    opacity: 0.7;
  }
  .lines {
    margin: 0.2rem 0 0.2rem 1.6rem;
  }
  .tag {
    margin-left: 0.5rem;
    padding: 0 0.35rem;
    border: 1px solid currentColor;
    border-radius: 0.25rem;
    font-size: 0.85em;
  }
  .tag.warn {
    font-weight: bold;
  }
  .never {
    border-left: 4px solid var(--accent);
    padding-left: 0.6rem;
  }
  .items {
    list-style: none;
    padding: 0;
  }
  .items li {
    display: flex;
    gap: 0.5rem;
    margin: 0.3rem 0;
  }
  .items input {
    flex: 1;
  }
  .add {
    display: flex;
    gap: 0.75rem;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .actions {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    flex-wrap: wrap;
  }
</style>
