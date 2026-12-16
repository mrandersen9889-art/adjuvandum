<!--
  Village (Phase 9; spec: "Community layer (decided)"; docs/phase9-intake.md). The author named
  the wider circle the Village and the close circle the Fellowship (2026-11-25); the close
  circle has its own screen (Fellowship.svelte).

  Four tabs (regrouped from eight, approved 2026-11-30; nothing removed, only moved):
  - Start here: Meet, Go to the Table, Record help; Prepare a visit opens from it.
  - Records: Exchanges, Requests and the Aid ledger, by a small inner switch.
  - Households: This household and Paired households, by a small inner switch.
  - Other ways to swap: the Courier stick.
  What each part holds:
  - This household: its name, the group it speaks for, its ID and six words, the card
    for pairing, and the household key file (sealed with the recovery key).
  - Paired households: pair in person (their card + their six words), then for each:
    what we share (both spouses agree), what they share (PeerCard.svelte; the Fellowship has its own screen),
    trust, the twice-yearly "still close?", linked people, and revoke.
  - Courier stick: send and receive sealed packages on a USB stick or SD card.
  - Aid ledger: help given and received, loans with return dates, no balances.
  - Prepare a visit (stage 3, step 1): what each household would see, what to block, the list for the Table (VisitPrep.svelte).
  - Requests (stage 2): needs and offers to chosen households, "We can help", passing along for a group (VillageRequests.svelte).
  Nothing is shared until turned on; items, quantities and storage places never are.
-->
<script lang="ts">
  import VillageTabs from '../components/VillageTabs.svelte';
  import { api, errorText, today, type AidRow, type CommunityView, type Contact, type PeerView, type ReceiveResult, type SendResult } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from '../components/ApprovalBox.svelte';
  import CommunityStart from '../components/CommunityStart.svelte';
  import PeerCard from '../components/PeerCard.svelte';
  import VillageRequests from '../components/VillageRequests.svelte';
  import VisitPrep from '../components/VisitPrep.svelte';
  import ExchangeRecords from '../components/ExchangeRecords.svelte';
  import { frames, svg } from '../qr';
  import { printHtml } from '../print';

  // `tab` is the part on screen; the four tabs each hold one or more parts.
  type Tab = 'start' | 'visit' | 'exchanges' | 'requests' | 'self' | 'peers' | 'courier' | 'ledger';
  type Group = 'start' | 'records' | 'households' | 'other';
  const TABS: { id: Group; label: string; parts: { id: Tab; label: string }[] }[] = [
    { id: 'start', label: 'Start here', parts: [{ id: 'start', label: 'Start here' }, { id: 'visit', label: 'Prepare for a visit' }] },
    {
      id: 'records',
      label: 'Records',
      parts: [
        { id: 'exchanges', label: 'Exchanges' },
        { id: 'requests', label: 'Requests' },
        { id: 'ledger', label: 'Aid ledger' },
      ],
    },
    {
      id: 'households',
      label: 'Households',
      parts: [
        { id: 'self', label: 'This household' },
        { id: 'peers', label: 'Paired households' },
      ],
    },
    { id: 'other', label: 'Other ways to swap', parts: [{ id: 'courier', label: 'Courier stick' }] },
  ];
  let tab = $state<Tab>('start');
  const group = $derived(TABS.find((g) => g.parts.some((x) => x.id === tab))!);
  // Each tab remembers the part last open in it (Prepare a visit always starts closed).
  const lastPart: Partial<Record<Group, Tab>> = {};
  function openTab(g: (typeof TABS)[number]) {
    tab = (g.id !== 'start' && lastPart[g.id]) || g.parts[0].id;
    reload();
  }
  function openPart(t: Tab) {
    tab = t;
    lastPart[group.id] = t;
    reload();
  }

  let v = $state<CommunityView | null>(null);
  let contacts = $state<Contact[]>([]);
  let loadErr = $state('');
  let msg = $state('');
  let err = $state('');
  async function reload() {
    try {
      v = await api.community();
      contacts = await api.contacts().catch(() => []);
      if (v.me && tab === 'self' && v.peers.length) {
        /* keep the tab the household chose */
      }
    } catch (e) {
      loadErr = errorText(e);
    }
  }
  reload();
  const members = $derived(contacts.filter((c) => c.household));
  const outside = $derived(contacts.filter((c) => !c.household && c.contactKind !== 'organization'));
  /** End a sentence without doubling a period a name already ends with ("Oak Ave."). */
  const end = (t: string) => (t.endsWith('.') ? t : `${t}.`);
  const say = (m: string) => {
    msg = m;
    err = '';
    announce(m);
  };
  const fail = (e: unknown) => {
    err = errorText(e);
    msg = '';
  };

  // ----- this household -----
  let newName = $state('');
  let newGroup = $state('');
  let speaksForGroup = $state(false);
  async function create() {
    try {
      await api.communityCreate(newName, speaksForGroup ? newGroup : null);
      say('Your household is ready for the village. Say your six words to each household you meet.');
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  let editName = $state('');
  let editGroup = $state('');
  let editing = $state(false);
  function startEdit() {
    editName = v?.me?.name ?? '';
    editGroup = v?.me?.groupName ?? '';
    editing = true;
  }
  async function saveEdit() {
    try {
      await api.communityUpdate(editName, editGroup.trim() ? editGroup : null);
      editing = false;
      say('Saved.');
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  async function saveCard() {
    const path = await api.chooseCommunitySave(`${v?.me?.name ?? 'household'} card.adjcard`, 'card');
    if (!path) return;
    try {
      await api.communitySaveCard(path);
      say('Card saved. Hand it over on a stick, then read your six words aloud.');
    } catch (e) {
      fail(e);
    }
  }
  // The printed card (Phase 9, QR): the code, the name and the ID. Never the six words: those are
  // said in person, so a forged card cannot carry matching words.
  async function printCard() {
    try {
      const text = await api.communityCard();
      const pic = await svg(frames(text, 'c')[0]);
      const esc = (t: string) => t.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);
      await printHtml(`<!doctype html><html><head><meta charset="utf-8"><title>Household card</title>
        <style>body{font-family:'Atkinson Hyperlegible',Arial,sans-serif;margin:2rem}.card{border:2px solid #000;border-radius:8px;padding:1rem;width:20rem}
        .card svg{width:100%;height:auto}h1{font-size:1.3rem;margin:.2rem 0}p{margin:.3rem 0}</style></head>
        <body><div class="card"><h1>${esc(v!.me!.name)}</h1>${v!.me!.groupName ? `<p>Speaks for ${esc(v!.me!.groupName)}</p>` : ''}
        ${pic}<p>Household ID ${esc(v!.me!.householdId)}</p>
        <p>To pair: read this code with Adjuvandum (Village, 1 Meet a new household, Use QR codes), then ask us, in person, to say our six words.</p>
        </div></body></html>`);
    } catch (e) {
      fail(e);
    }
  }
  let recovery = $state('');
  async function saveKey() {
    const path = await api.chooseCommunitySave('household key.adjkey', 'key');
    if (!path) return;
    try {
      await api.communitySaveKey(path, recovery);
      recovery = '';
      say('Household key saved. Keep that stick somewhere safe, apart from this computer.');
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  async function restoreKey() {
    const path = await api.chooseCommunityFile('key');
    if (!path) return;
    try {
      await api.communityRestoreKey(path, recovery);
      recovery = '';
      say('Household key restored: this is the same household as before.');
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  let folder = $state('');
  let folderNote = $state<string | null>(null);
  let folderChosen = $state(false);
  async function loadFolder() {
    const pl = await api.communityPlaces().catch(() => null);
    folder = pl?.sharingFolder ?? '';
    folderNote = pl?.folderNote ?? null;
    folderChosen = pl?.chosen ?? false;
  }
  async function autoFolder() {
    try {
      await api.communitySetFolder('');
      await loadFolder();
      say('Back to the automatic Community Sharing folder.');
    } catch (e) {
      fail(e);
    }
  }
  $effect(() => {
    if (tab === 'self') loadFolder();
  });
  async function changeFolder() {
    const f = await api.chooseFolder();
    if (!f) return;
    try {
      await api.communitySetFolder(f);
      await loadFolder();
      say('Community Sharing folder changed.');
    } catch (e) {
      fail(e);
    }
  }
  async function optout(personId: string, share: boolean) {
    try {
      await api.communitySetOptout(personId, !share);
      await reload();
    } catch (e) {
      fail(e);
    }
  }

  // ----- pairing -----
  let cardPath = $state<string | null>(null);
  /** The household just paired: its card opens, to choose what to share. */
  let justPaired = $state<string | null>(null);
  let words = $state('');
  let pairAgreed = $state<string[]>([]);
  async function chooseCard() {
    cardPath = await api.chooseCommunityFile('card');
  }
  async function pair() {
    if (!cardPath) return fail('Open their household card first.');
    try {
      const p = await api.communityPair(cardPath, words, pairAgreed);
      cardPath = null;
      words = '';
      pairAgreed = [];
      say(`${end(`Paired with ${p.name}`)} Nothing is shared yet: choose what to share below.`);
      justPaired = p.id;
      await reload();
    } catch (e) {
      fail(e);
    }
  }

  // ----- courier -----
  let sent = $state<SendResult | null>(null);
  let got = $state<ReceiveResult | null>(null);
  let busy = $state(false);
  // The stick last used, remembered on this computer only (a drive letter, nothing more).
  const STICK_KEY = 'adjuvandum.courierStick';
  let stick = $state<string | null>((() => {
    try {
      return localStorage.getItem(STICK_KEY);
    } catch {
      return null;
    }
  })());
  async function chooseStick() {
    const folder = await api.chooseFolder();
    if (!folder) return;
    stick = folder;
    try {
      localStorage.setItem(STICK_KEY, folder);
    } catch {
      /* not remembered: fine */
    }
  }
  async function send(quiet = false) {
    if (!stick) return;
    try {
      sent = await api.communitySend(stick);
      if (!quiet) got = null;
      if (!quiet) say(sent.written.length ? end(`Left packages for ${sent.written.join(', ')}`) : 'Nothing to send: no household has anything turned on.');
    } catch (e) {
      fail(e);
      throw e;
    }
  }
  async function receive(quiet = false) {
    if (!stick) return;
    try {
      got = await api.communityReceive(stick);
      if (!quiet) sent = null;
      if (!quiet) say(got.accepted.length ? end(`Received from ${got.accepted.join(', ')}`) : 'Nothing on the stick for this household.');
    } catch (e) {
      fail(e);
      throw e;
    }
  }
  /** Receive first (so what arrives is current), then leave ours: one press at each stop. */
  async function exchange() {
    busy = true;
    try {
      await receive(true);
      await send(true);
      const from = got?.accepted.length ? `received from ${got.accepted.join(', ')}` : 'nothing waiting for you';
      const to = sent?.written.length ? `left packages for ${sent.written.join(', ')}` : 'nothing to leave';
      say(end(`Exchange done: ${from}; ${to}`));
      await reload();
    } catch {
      /* the error is shown */
    } finally {
      busy = false;
    }
  }
  async function openPackage() {
    const path = await api.chooseCommunityFile('package');
    if (!path) return;
    try {
      const from = await api.communityOpenPackage(path);
      say(end(`Received from ${from}`));
      await reload();
    } catch (e) {
      fail(e);
    }
  }

  // ----- ledger -----
  let ledger = $state<AidRow[]>([]);
  let aid = $state({ peerId: '', direction: 'given' as 'given' | 'received', kind: 'gift', what: '', forWhom: '', onDate: today(), returnDue: '' });
  async function loadLedger() {
    ledger = await api.communityLedger().catch(() => []);
  }
  $effect(() => {
    if (tab === 'ledger') loadLedger();
  });
  async function addAid() {
    try {
      await api.communityAddAid({ ...aid, forWhom: aid.forWhom || null, returnDue: aid.kind === 'loan' && aid.returnDue ? aid.returnDue : null });
      aid = { ...aid, what: '', forWhom: '', returnDue: '' };
      say('Entry added to the aid ledger.');
      await loadLedger();
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  async function returned(r: AidRow) {
    try {
      await api.communityAidReturned(r.id);
      await loadLedger();
    } catch (e) {
      fail(e);
    }
  }
  async function arrived(r: AidRow) {
    try {
      await api.communityAidArrived(r.id);
      say(`Marked arrived. ${r.peer} will see it after your next Swap news.`);
      await loadLedger();
    } catch (e) {
      fail(e);
    }
  }
  async function removeAid(r: AidRow) {
    try {
      await api.communityRemoveAid(r.id);
      await loadLedger();
    } catch (e) {
      fail(e);
    }
  }

  const live = $derived((v?.peers ?? []).filter((p) => !p.revokedOn));
  const catLabel = (k: string) => v?.categories.find(([c]) => c === k)?.[1] ?? k;
  const kindLabel = (k: string) => v?.aidKinds.find(([c]) => c === k)?.[1] ?? k;
  const days = (d: number | null) => (d == null ? 'not measured' : `${d} day${d === 1 ? '' : 's'}`);
</script>

<h1 id="screen-title" tabindex="-1">Village and Barter</h1>
<VillageTabs />
<p class="hint">
  The households you have met and paired with, in person: your village. Nothing is shared until you turn it on for a household, and items, quantities and where things are kept are never
  shared. What you receive goes stale after 30 days and is removed after 90: a reason to visit.
</p>

{#if loadErr}<p class="error" role="alert">{loadErr}</p>{/if}
{#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
{#if err}<p class="error" role="alert">{err}</p>{/if}

{#if !v}
  <p role="status">Loading…</p>
{:else if !v.me}
  <section class="card" aria-labelledby="cm-new-h">
    <h2 id="cm-new-h">Set up this household</h2>
    <p>Choose the name other households will know you by. This makes the household's own keys; they never leave this computer.</p>
    <div class="field"><label for="cm-name">Household name</label><input id="cm-name" bind:value={newName} placeholder="Smith, Elm St." /></div>
    <label class="check"><input type="checkbox" bind:checked={speaksForGroup} /> This household speaks for a group (a parish, CERT team or co-op)</label>
    {#if speaksForGroup}
      <div class="field"><label for="cm-group">Group name</label><input id="cm-group" bind:value={newGroup} placeholder="St. Mary's Parish" /></div>
    {/if}
    <button type="button" class="primary" onclick={create}>Make this household's identity</button>
    <details>
      <summary>Rebuilt computer? Restore the household key instead</summary>
      <p class="hint">Use the household key file saved earlier and the recovery key that was current then. Paired households will still know you.</p>
      <div class="field"><label for="cm-rec0">Recovery key</label><input id="cm-rec0" bind:value={recovery} autocomplete="off" /></div>
      <button type="button" onclick={restoreKey}>Open the household key file…</button>
    </details>
  </section>
{:else}
  <div class="tabs" role="group" aria-label="Village sections">
    {#each TABS as g (g.id)}
      <button type="button" aria-pressed={group.id === g.id} onclick={() => openTab(g)}>{g.label}</button>
    {/each}
  </div>
  {#if group.id !== 'start' && group.parts.length > 1}
    <div class="tabs inner" role="group" aria-label={`${group.label}: which part`}>
      {#each group.parts as x (x.id)}
        <button type="button" aria-pressed={tab === x.id} onclick={() => openPart(x.id)}>{x.label}</button>
      {/each}
    </div>
  {/if}

  {#if tab === 'start'}
    <CommunityStart {v} onchanged={reload} onprepare={() => openPart('visit')} />
  {:else if tab === 'visit'}
    <p><button type="button" onclick={() => openPart('start')}>‹ Back to Start here</button></p>
    <VisitPrep {v} {outside} onchanged={reload} />
  {:else if tab === 'exchanges'}
    <ExchangeRecords />
  {:else if tab === 'requests'}
    <VillageRequests {v} onchanged={reload} />
  {:else if tab === 'self'}
    <section class="card" aria-labelledby="cm-me-h">
      <h2 id="cm-me-h">{v.me.name}</h2>
      {#if v.me.groupName}<p>Speaks for <strong>{v.me.groupName}</strong>.</p>{/if}
      <p>Household ID: <strong class="mono">{v.me.householdId}</strong></p>
      <h3 id="cm-say-h">Say these words to the other household</h3>
      <p class="words" aria-labelledby="cm-say-h">{#each v.me.fingerprint as w, i (i)}<span>{i < v.me.fingerprint.length - 1 ? `${w} ` : w}</span>{/each}</p>
      <p class="hint">When you pair in person, read them aloud. The other household types them in; if one word differs, the pairing is refused.</p>
      <button type="button" class="primary" onclick={saveCard}>Save our card for pairing…</button>
      <button type="button" onclick={printCard}>Print our card (QR code)</button>
      {#if editing}
        <div class="field"><label for="cm-ename">Household name</label><input id="cm-ename" bind:value={editName} /></div>
        <div class="field"><label for="cm-egroup">Speaks for a group (leave empty if not)</label><input id="cm-egroup" bind:value={editGroup} /></div>
        <button type="button" onclick={saveEdit}>Save</button>
        <button type="button" onclick={() => (editing = false)}>Cancel</button>
      {:else}
        <button type="button" onclick={startEdit}>Change name or group</button>
      {/if}
    </section>

    <section class="card" aria-labelledby="cm-folder-h">
      <h2 id="cm-folder-h">Community Sharing folder</h2>
      <p><strong>You don't need to do anything here.</strong> The app makes this folder for you and keeps your latest news for each household in it. Anything put here for you is picked up when you Swap news. Bluetooth, QR codes and the USB stick all draw from it.</p>
      <p class="mono">{folder}</p>
      {#if folderNote}<p class="warn">{folderNote}</p>{/if}
      <details>
        <summary>Use a different folder on this computer (rarely needed)</summary>
        <p class="hint">Keep it on this computer, not on the USB stick: the stick is found by itself when you Meet or Swap news.</p>
        <button type="button" onclick={changeFolder}>Choose another folder…</button>
        {#if folderChosen}<button type="button" onclick={autoFolder}>Go back to the automatic folder</button>{/if}
      </details>
    </section>

    <section class="card" aria-labelledby="cm-dec-h">
      <h2 id="cm-dec-h">Who decides</h2>
      {#if v.deciders}
        <p>{v.deciders.people.map((p) => p.name).join(' and ')}. {v.deciders.why}</p>
      {:else}
        <p class="error">{v.decidersProblem}</p>
      {/if}
      <p class="hint">If someone is missing, mark them missing on the Household screen: their say passes to the next in line until they are found.</p>
    </section>

    <section class="card" aria-labelledby="cm-work-h">
      <h2 id="cm-work-h">Work and roles shared with the village</h2>
      <p class="hint">When "employability" is turned on for a household, each person's careers, the roles they have taken up and what they can teach are shared with their name. Each person may stay out.</p>
      {#each members as m (m.id)}
        <label class="check"><input type="checkbox" checked={!v.optouts.includes(m.id)} onchange={(e) => optout(m.id, e.currentTarget.checked)} /> Share {m.name}'s work and roles</label>
      {/each}
    </section>

    <section class="card" aria-labelledby="cm-key-h">
      <h2 id="cm-key-h">Household key</h2>
      <p>
        If this computer is lost, the household key lets a new installation be the same household, so paired households still know you. It is sealed with your
        recovery key.
      </p>
      <p class="hint">{v.me.keySavedAt ? `Last saved ${v.me.keySavedAt.slice(0, 10)}. Save it again after printing a new recovery key.` : 'Not saved yet.'}</p>
      <div class="field"><label for="cm-rec">Recovery key</label><input id="cm-rec" bind:value={recovery} autocomplete="off" /></div>
      <button type="button" onclick={saveKey}>Save the household key…</button>
    </section>
  {:else if tab === 'peers'}
    <section class="card" aria-labelledby="cm-pair-h">
      <h2 id="cm-pair-h">Pair with a household, in person</h2>
      <ol>
        <li>They save their card on a stick (Households › This household › Save our card) and hand it over. <button type="button" onclick={chooseCard}>Open their card…</button> {#if cardPath}<span class="hint">Card chosen.</span>{/if}</li>
        <li>
          They read their six words aloud. Type them here.
          <div class="field"><label for="cm-words">Their six words</label><input id="cm-words" bind:value={words} autocomplete="off" /></div>
        </li>
        <li>You do the same for them: they open your card and type your six words.</li>
      </ol>
      <ApprovalBox id="cm-pair-ok" deciders={v.deciders} problem={v.decidersProblem} bind:agreed={pairAgreed} />
      <button type="button" class="primary" onclick={pair}>Pair</button>
    </section>

    {#if v.peers.length === 0}
      <p>No households paired yet.</p>
    {/if}
    {#each v.peers as p (p.id)}
      <PeerCard {p} {v} {outside} mode="village" onchanged={reload} {say} {fail} startOpen={p.id === justPaired} />
    {/each}
  {:else if tab === 'courier'}
    <section class="card" aria-labelledby="cm-cour-h">
      <h2 id="cm-cour-h">Courier stick</h2>
      <p>
        One USB stick or SD card carries news between households: a sealed package for each one. Only the household a package is for can open it, and any change on
        the way is caught.
      </p>
      <ol class="steps">
        <li><strong>Plug in the stick.</strong></li>
        <li>
          <strong>Choose the stick itself</strong> (for example "E:"), not a folder on this computer.
          <div class="row">
            <button type="button" onclick={chooseStick}>Choose the stick…</button>
            {#if stick}<span>Using <strong class="mono">{stick}</strong></span>{/if}
          </div>
        </li>
        <li>
          <strong>Exchange.</strong> This takes what is waiting for you, then leaves a package for each household you share with.
          <div class="row">
            <button type="button" class="primary" disabled={!stick || busy} onclick={exchange}>Exchange with this stick</button>
          </div>
        </li>
        <li><strong>Pass it on.</strong> Eject the stick in Windows, then take it to the next household or leave it at the meeting place.</li>
      </ol>

      {#if got || sent}
        <section class="result" aria-labelledby="cm-res-h" aria-live="polite">
          <h3 id="cm-res-h">What happened</h3>
          {#if got}
            <p>
              <strong>Received:</strong>
              {got.accepted.length ? end(`from ${got.accepted.join(', ')}`) : 'nothing for this household.'}
              {got.forOthers ? (got.forOthers === 1 ? '1 package between other households stays on the stick.' : `${got.forOthers} packages between other households stay on the stick.`) : ''}
            </p>
            {#if got.waiting.length}<p>Your package for {got.waiting.join(' and ')} is still waiting on the stick for them.</p>{/if}
            {#if got.cleared}<p class="hint">{got.cleared === 1 ? 'An old copy you already had was' : `${got.cleared} old copies you already had were`} cleared off the stick.</p>{/if}
            {#if got.refused.length}
              <p class="warn">Refused, and left on the stick:</p>
              <ul>{#each got.refused as r (r.file)}<li><span class="mono">{r.file}</span>: {r.reason}</li>{/each}</ul>
            {/if}
          {/if}
          {#if sent}
            <p><strong>Left for:</strong> {sent.written.length ? end(sent.written.join(', ')) : 'no one.'}</p>
            {#if sent.nothingShared.length}<p class="hint">Nothing is turned on yet for {sent.nothingShared.join(', ')}: choose what to share under Households › Paired households.</p>{/if}
          {/if}
          {#if sent?.written.length}
            <p><strong>Next:</strong> eject the stick and take it to {sent.written.length === 1 ? sent.written[0] : 'the next household'}.</p>
          {/if}
        </section>
      {/if}

      <details>
        <summary>Only receive, only send, or a single file</summary>
        <div class="row">
          <button type="button" disabled={!stick || busy} onclick={() => receive()}>Only receive from the stick</button>
          <button type="button" disabled={!stick || busy} onclick={() => send()}>Only send to the stick</button>
          <button type="button" onclick={openPackage}>Open a single package file…</button>
        </div>
        <p class="hint">On the stick, the packages sit in a folder called "{v.courierFolder}". Each file is named for the household it is going to.</p>
      </details>
    </section>
  {:else if tab === 'ledger'}
    <section class="card" aria-labelledby="cm-led-h">
      <h2 id="cm-led-h">Aid ledger</h2>
      <p class="hint">Help given and received between households. Both sides see each entry; only the household that wrote one can change it. There are no balances: it is a record of neighborliness, not a debt.</p>
      {#if live.length === 0}
        <p>Pair with a household first.</p>
      {:else}
        <fieldset>
          <legend>Add an entry</legend>
          <div class="field">
            <label for="cm-a-peer">Household</label>
            <select id="cm-a-peer" bind:value={aid.peerId}><option value="">Choose…</option>{#each live as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
          </div>
          <div class="field">
            <label for="cm-a-dir">We</label>
            <select id="cm-a-dir" bind:value={aid.direction}><option value="given">gave</option><option value="received">received</option></select>
          </div>
          <div class="field">
            <label for="cm-a-kind">Kind</label>
            <select id="cm-a-kind" bind:value={aid.kind}>{#each v.aidKinds as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
          </div>
          <div class="field"><label for="cm-a-what">What</label><input id="cm-a-what" bind:value={aid.what} /></div>
          <div class="field"><label for="cm-a-for">For whom (optional)</label><input id="cm-a-for" bind:value={aid.forWhom} /></div>
          <div class="field"><label for="cm-a-on">Date</label><input id="cm-a-on" type="date" bind:value={aid.onDate} /></div>
          {#if aid.kind === 'loan'}<div class="field"><label for="cm-a-due">To be returned by</label><input id="cm-a-due" type="date" bind:value={aid.returnDue} /></div>{/if}
          <button type="button" class="primary" onclick={addAid}>Add to the ledger</button>
        </fieldset>
      {/if}
      {#if ledger.length}
        <table class="data">
          <caption class="sr-only">Aid ledger entries</caption>
          <thead><tr><th scope="col">Date</th><th scope="col">Household</th><th scope="col">What</th><th scope="col">Kind</th><th scope="col"></th></tr></thead>
          <tbody>
            {#each ledger as r (r.id)}
              <tr>
                <th scope="row">{r.onDate}</th>
                <td>{r.peer}</td>
                <td>{r.direction === 'given' ? 'We gave' : 'We received'}: {r.quantity && r.quantity !== 1 ? `${r.quantity} × ` : ''}{r.what}{r.forWhom ? ` (for ${r.forWhom})` : ''}{r.returnDue ? `; return by ${r.returnDue}` : ''}{r.returnedOn ? `; returned ${r.returnedOn}` : ''}{r.arrivedOn ? `; arrived ${r.arrivedOn}` : ''}{#if r.overdue}<span class="warn"> overdue</span>{/if}</td>
                <td>{kindLabel(r.kind)}{r.fromGift ? ' (from Giving)' : ''}{r.ours ? '' : `; written by ${r.peer}`}</td>
                <td>
                  {#if r.ours && r.kind === 'loan' && !r.returnedOn}<button type="button" class="small" onclick={() => returned(r)}>Returned</button>{/if}
                  {#if !r.ours && r.direction === 'received' && (r.kind === 'gift' || r.kind === 'loan') && !r.arrivedOn}<button type="button" class="small" onclick={() => arrived(r)}>Arrived<span class="sr-only">: {r.what}</span></button>{/if}
                  {#if r.ours}<button type="button" class="small" onclick={() => removeAid(r)}>Remove<span class="sr-only">: {r.what}</span></button>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="hint">No entries yet.</p>
      {/if}
    </section>
  {/if}
{/if}

<style>
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin: 0 0 1rem;
  }
  .tabs.inner {
    margin-top: -0.4rem;
    padding-left: 0.75rem;
    border-left: 3px solid var(--divider);
  }
  .tabs button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
    border-color: var(--accent);
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 2rem;
    font-size: 1.6rem;
    font-weight: 700;
    letter-spacing: 0.02em;
    margin: 0.4rem 0 0.6rem;
  }
  .steps li {
    margin: 0.5rem 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    margin-top: 0.35rem;
  }
  .result {
    border-left: 4px solid var(--accent);
    padding: 0.2rem 0 0.2rem 0.75rem;
    margin: 0.75rem 0;
  }
  .mono {
    font-family: ui-monospace, Consolas, monospace;
  }
  .check {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    margin: 0.2rem 0;
  }
  .warn {
    color: var(--accent-strong);
    font-weight: 700;
  }
  .okmsg {
    font-weight: 700;
  }
</style>
