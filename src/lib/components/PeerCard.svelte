<!--
  One paired household (Phase 9). Used on two screens (the author, 2026-11-25):
  - Village: every paired household. What we share, what they share, the people
    who belong to them, a package by file, and revoke.
  - Fellowship: our closest households. All of that, plus the twice-yearly
    "still close?" and moving back to the village.
  (Stored values stay "community" = village and "cooperation" = fellowship.)
-->
<script lang="ts">
  import { api, type CommunityView, type Contact, type PeerView } from '../api';
  import { go } from '../stores/nav.svelte';
  import ApprovalBox from './ApprovalBox.svelte';

  let {
    p,
    v,
    outside,
    mode,
    onchanged,
    say,
    fail,
    startOpen = false,
  }: {
    p: PeerView;
    v: CommunityView;
    outside: Contact[];
    mode: 'village' | 'fellowship';
    onchanged: () => Promise<void>;
    say: (m: string) => void;
    fail: (e: unknown) => void;
    /** Open at once (just paired: choose what to share). */
    startOpen?: boolean;
  } = $props();

  const end = (t: string) => (t.endsWith('.') ? t : `${t}.`);
  const fellow = $derived(p.level === 'cooperation');
  let open = $state(false);
  $effect(() => {
    if (startOpen && !open) toggleOpen();
  });
  let draft = $state<{ cats: string[]; contacts: string[]; agreed: string[] }>({ cats: [], contacts: [], agreed: [] });
  let levelAgreed = $state<string[]>([]);
  let revokeBy = $state('');
  function toggleOpen() {
    open = !open;
    draft = { cats: [...p.shares], contacts: [...p.contacts], agreed: [] };
    levelAgreed = [];
    revokeBy = '';
  }
  function toggleCat(c: string, on: boolean) {
    draft.cats = on ? [...new Set([...draft.cats, c])] : draft.cats.filter((x) => x !== c);
  }
  function toggleContact(c: string, on: boolean) {
    draft.contacts = on ? [...new Set([...draft.contacts, c])] : draft.contacts.filter((x) => x !== c);
  }
  async function run(f: () => Promise<unknown>, msg: string) {
    try {
      await f();
      say(msg);
      await onchanged();
    } catch (e) {
      fail(e);
    }
  }
  const saveShares = () => run(() => api.communitySetShares(p.id, draft.cats, draft.contacts, draft.agreed), `Sharing with ${p.name} saved.`);
  const setLevel = (level: 'community' | 'cooperation') =>
    run(() => api.communitySetLevel(p.id, level, levelAgreed), level === 'cooperation' ? end(`${p.name} is now in our fellowship`) : end(`${p.name} is back in the village`));
  const stillClose = (yes: boolean) =>
    run(() => api.communityCloseCheck(p.id, yes, levelAgreed), yes ? end(`Still close with ${p.name}`) : end(`${p.name} is back in the village`));
  const reconfirm = () => run(() => api.communityReconfirm(p.id), `Trust with ${p.name} reconfirmed.`);
  const revoke = () => run(() => api.communityRevoke(p.id, revokeBy), end(`Stopped sharing with ${p.name}`));
  const link = (personId: string, on: boolean) => run(() => api.communityLinkPerson(p.id, personId, on), on ? 'Linked.' : 'Unlinked.');
  async function savePackage() {
    const path = await api.chooseCommunitySave(`To ${p.name}.adjx`, 'package');
    if (!path) return;
    await run(() => api.communitySavePackage(p.id, path), `Package for ${p.name} saved. It can go to them by any means: only they can open it.`);
  }
  const days = (d: number | null) => (d == null ? 'not measured' : `${d} day${d === 1 ? '' : 's'}`);
</script>

<section class="card peer" class:fellow aria-labelledby={`pc-${p.id}`}>
  <h2 id={`pc-${p.id}`}>
    <button type="button" class="linkish" aria-expanded={open} onclick={toggleOpen}>{p.name}</button>
    <span class="badge">{p.revokedOn ? 'Revoked' : fellow ? 'Fellowship' : 'Village'}</span>
  </h2>
  <p class="hint">
    {#if p.groupName}Speaks for {p.groupName}. {/if}Paired {p.pairedOn}. ID {p.id}.
    {#if p.received}Last heard from {p.received.daysOld} day{p.received.daysOld === 1 ? '' : 's'} ago{p.received.stale ? ': stale, swap news again soon' : ''}.{:else}Nothing received yet.{/if}
  </p>
  {#if p.revokedOn}
    <p class="hint">You stopped sharing with {p.name} on {p.revokedOn}. To start again, meet them again (Village › 1 Meet a new household): their card and words bring them back.</p>
  {/if}
  {#if p.trust === 'unsure' && !p.revokedOn}
    <p class="warn">Trust not reconfirmed in a year: counted as unsure. <button type="button" onclick={reconfirm}>We met and reconfirmed</button></p>
  {/if}
  {#if mode === 'fellowship' && p.closeDue}
    <div class="warn">
      <p>Still close with {p.name}? (asked twice a year)</p>
      <ApprovalBox id={`pc-close-${p.id}`} deciders={v.deciders} problem={v.decidersProblem} bind:agreed={levelAgreed} />
      <button type="button" onclick={() => stillClose(true)}>Yes, still close</button>
      <button type="button" onclick={() => stillClose(false)}>No: back to the village</button>
    </div>
  {/if}
  {#if mode === 'village' && fellow && !p.revokedOn}
    <p class="hint">In our fellowship: <button type="button" class="linkish" onclick={() => go('fellowship')}>see Fellowship</button>.</p>
  {/if}

  {#if open && !p.revokedOn}
    <h3>Their six words</h3>
    <p class="mono">{p.fingerprint.join(' ')}</p>

    <h3>What we share with {p.name}</h3>
    {#each v.categories as [k, label] (k)}
      <label class="check">
        <input type="checkbox" checked={draft.cats.includes(k)} disabled={k === 'town' && !fellow} onchange={(e) => toggleCat(k, e.currentTarget.checked)} />
        {label}
      </label>
    {/each}
    {#if draft.cats.includes('contacts')}
      <fieldset>
        <legend>Contacts to share (one by one)</legend>
        {#each outside as c (c.id)}
          <label class="check"><input type="checkbox" checked={draft.contacts.includes(c.id)} onchange={(e) => toggleContact(c.id, e.currentTarget.checked)} /> {c.name}{c.trade ? `, ${c.trade}` : ''}</label>
        {:else}
          <p class="hint">No outside contacts yet (Relationships).</p>
        {/each}
      </fieldset>
    {/if}
    <ApprovalBox id={`pc-share-${p.id}`} deciders={v.deciders} problem={v.decidersProblem} bind:agreed={draft.agreed} />
    <button type="button" class="primary" onclick={saveShares}>Save what we share</button>

    <h3>What {p.name} shares with us</h3>
    {#if !p.received}
      <p class="hint">Nothing yet. It arrives when you swap news.</p>
    {:else}
      {@const s = p.received.share}
      {#if p.received.stale}<p class="warn">Received {p.received.receivedOn}: more than 30 days old. Visit and swap news again.</p>{/if}
      {#if s.coverage}
        <table class="data"><caption>Days of coverage</caption><thead><tr><th scope="col">Lifeline</th><th scope="col">Covered</th></tr></thead>
          <tbody>{#each s.coverage as c (c.lifeline)}<tr><th scope="row">{c.lifeline}</th><td>{days(c.days)}{c.status === 'out' ? ' (under 72 hours)' : c.status === 'low' ? ' (under their target)' : ''}</td></tr>{/each}</tbody>
        </table>
      {/if}
      {#if s.offers}<p><strong>Has extra:</strong> {s.offers.length ? s.offers.join(', ') : 'nothing listed'}</p>{/if}
      {#if s.needs}<p><strong>Lacks:</strong> {s.needs.length ? s.needs.join(', ') : 'nothing listed'}</p>{/if}
      {#if s.skills}<p><strong>Skills:</strong> {s.skills.length ? s.skills.map((k) => (k.people.length ? `${k.skill} (${k.people.join(', ')})` : `${k.skill} (${k.count})`)).join('; ') : 'none listed'}</p>{/if}
      {#if s.employability}
        <ul>{#each s.employability as w (w.tag)}<li><strong>{w.person}</strong> <span class="hint mono">{w.tag}</span>: {[...w.careers, ...w.roles.map((r) => `role: ${r}`), ...w.teaches.map((t) => `teaches ${t}`)].join('; ')}</li>{/each}</ul>
      {/if}
      {#if s.town}<p><strong>Town:</strong> {s.town}</p>{/if}
      {#if s.contacts?.length}<p><strong>Contacts:</strong> {s.contacts.map((c) => `${c.name}${c.phone ? ` (${c.phone})` : ''}`).join('; ')}</p>{/if}
    {/if}

    {#if mode === 'fellowship'}
      <h3>Our fellowship</h3>
      <ApprovalBox id={`pc-lvl-${p.id}`} deciders={v.deciders} problem={v.decidersProblem} bind:agreed={levelAgreed} />
      <button type="button" onclick={() => setLevel('community')}>Move {p.name} back to the village</button>
    {/if}

    <h3>People who belong to {p.name}</h3>
    <p class="hint">Gifts to these people (Giving screen) go into the aid ledger with {p.name}.</p>
    {#each outside as c (c.id)}
      <label class="check"><input type="checkbox" checked={p.people.includes(c.id)} onchange={(e) => link(c.id, e.currentTarget.checked)} /> {c.name}</label>
    {/each}

    <h3>Send or stop</h3>
    <button type="button" onclick={savePackage}>Save a package for {p.name} to a file…</button>
    <div class="field">
      <label for={`pc-rev-${p.id}`}>Stop sharing with {p.name} at once (any one of you may)</label>
      <select id={`pc-rev-${p.id}`} bind:value={revokeBy}>
        <option value="">Who is stopping it?</option>
        {#each v.deciders?.people ?? [] as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
      </select>
    </div>
    <button type="button" class="danger" disabled={!revokeBy} onclick={revoke}>Revoke the pairing</button>
  {/if}
</section>

<style>
  .mono {
    font-family: ui-monospace, Consolas, monospace;
  }
  .check {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    margin: 0.2rem 0;
  }
  .badge {
    font-size: 0.8rem;
    font-weight: 600;
    border: 1px solid var(--divider);
    border-radius: 1rem;
    padding: 0.05rem 0.6rem;
    margin-left: 0.5rem;
    vertical-align: middle;
  }
  .peer.fellow {
    border-left: 4px solid var(--accent);
  }
  .warn {
    color: var(--accent-strong);
    font-weight: 700;
  }
  @media (forced-colors: active) {
    .peer.fellow {
      border-left-color: CanvasText;
    }
  }
</style>
