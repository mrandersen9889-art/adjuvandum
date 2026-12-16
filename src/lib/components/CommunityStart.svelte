<!--
  Community, simple mode (docs/phase9-intake.md, 2026-11-25): three big buttons,
  written so a seventh grader can do it.

  - Meet a new household: done together, each at their own computer. One
    instruction per screen. Their card comes off the stick by itself.
  - Swap news: one press. It takes what is waiting, then leaves ours, in the
    Community Sharing folder and on the stick. It does not matter who goes first.
  - Record help: who, what (typed, or chosen from the inventory), when.

  Nearby first (author, 2026-11-27): Meet nearby and Swap news nearby find the other household on
  the same network by themselves (community/nearby.rs); Bluetooth joins them when two laptops can
  test it. The stick and QR codes stay, folded under "Other ways".
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { go } from '../stores/nav.svelte';
  import { api, errorText, noteCall, today, type CommunityView, type FoundCard, type NearbyEvent, type ProductRow, type SwapResult } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from './ApprovalBox.svelte';
  import QrShow from './QrShow.svelte';
  import QrScan from './QrScan.svelte';

  let { v, onchanged, onprepare }: { v: CommunityView; onchanged: () => Promise<void>; onprepare?: () => void } = $props();

  type Flow = null | 'meet' | 'swap' | 'help' | 'table';
  let flow = $state<Flow>(null);
  let err = $state('');
  let busy = $state(false);
  const end = (t: string) => (t.endsWith('.') ? t : `${t}.`);
  const list = (xs: string[]) => (xs.length <= 1 ? (xs[0] ?? '') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);
  const fail = (e: unknown) => (err = errorText(e));

  // The basics: pre-ticked, every box still the household's to change.
  const BASICS = ['coverage', 'offers', 'needs', 'ledger'];

  // ----- meet -----
  type MeetStep = 'start' | 'handover' | 'choose' | 'qr' | 'words' | 'done';
  let step = $state<MeetStep>('start');
  let noStick = $state(false);
  let found = $state<FoundCard[]>([]);
  let card = $state<FoundCard | null>(null);
  let words = $state('');
  let agreed = $state<string[]>([]);
  let cats = $state<string[]>([...BASICS]);
  let pairedName = $state('');
  /** Cards on the stick from households already met: nothing to do but Swap news. */
  let metAlready = $state<string[]>([]);
  function startMeet() {
    if (near === 'swap') nearStop();
    flow = 'meet';
    step = 'start';
    theirWords = [];
    wordsMatch = false;
    err = '';
    words = '';
    agreed = [];
    cats = [...BASICS];
    card = null;
  }
  async function lookForCards() {
    busy = true;
    err = '';
    try {
      const r = await api.communityMeet();
      noStick = !r.stick;
      found = r.cards.filter((c) => !c.paired);
      metAlready = r.cards.filter((c) => c.paired).map((c) => c.name);
      if (noStick && found.length === 0) return;
      if (found.length === 0) step = 'handover';
      else if (found.length === 1) {
        card = found[0];
        step = 'words';
      } else step = 'choose';
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }
  function toggle(k: string, on: boolean) {
    cats = on ? [...new Set([...cats, k])] : cats.filter((x) => x !== k);
  }
  async function finishMeet() {
    if (!card) return;
    busy = true;
    err = '';
    try {
      const p = await api.communityMeetFinish(card.path, words, agreed, cats);
      pairedName = p.name;
      step = 'done';
      announce(end(`You and ${p.name} have met`));
      await onchanged();
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  // ----- nearby: the same network, or Bluetooth between paired computers (community/bluetooth.rs) -----
  let near = $state<'off' | 'swap' | 'meet'>('off');
  let nearSwapped = $state<{ name: string; got: boolean; note: string | null }[]>([]);
  let nearProblem = $state('');
  let nearClosed = $state('');
  let theirWords = $state<string[]>([]);
  /** Meet nearby: the matching number both screens should show. */
  let meetNumber = $state('');
  let wordsMatch = $state(false);
  let unlisten: (() => void) | null = null;
  async function nearStart(mode: 'swap' | 'meet') {
    err = '';
    nearProblem = '';
    nearClosed = '';
    if (mode === 'swap') nearSwapped = [];
    try {
      if (!unlisten) unlisten = await api.onNearby(onNear);
      await api.communityNearbyStart(mode);
      near = mode;
    } catch (e) {
      near = 'off';
      fail(e);
    }
  }
  async function nearStop() {
    near = 'off';
    await api.communityNearbyStop().catch(() => {});
  }
  // Swap twice each time you meet: when you arrive, and before you part (author, 2026-11-27).
  // Counted per household per day, on this computer only.
  const swapKey = () => `adjuvandum.swaps.${today()}`;
  function readSwaps(): Record<string, number> {
    try {
      return JSON.parse(localStorage.getItem(swapKey()) ?? '{}');
    } catch {
      return {};
    }
  }
  let swapsToday = $state<Record<string, number>>(readSwaps());
  function countSwap(name: string) {
    swapsToday = { ...swapsToday, [name]: (swapsToday[name] ?? 0) + 1 };
    try {
      localStorage.setItem(swapKey(), JSON.stringify(swapsToday));
    } catch {
      /* private window: the count lasts this session */
    }
  }
  function onNear(e: NearbyEvent) {
    if (e.kind === 'swapped') {
      if (e.got) countSwap(e.name);
      nearSwapped = [...nearSwapped.filter((x) => x.name !== e.name), { name: e.name, got: e.got, note: e.note }];
      announce(e.got ? end(`You swapped news with ${e.name}`) : `${e.name}: ${e.note ?? ''}`);
      noteCall('communitySwap');
      onchanged();
    } else if (e.kind === 'card') {
      if (e.paired) {
        metAlready = [e.name];
        err = end(`You have already met ${e.name}: use 3, Go to the Table`);
      } else {
        card = { id: e.id, name: e.name, path: e.path, paired: false };
        theirWords = e.words;
        meetNumber = e.number;
        words = e.words.join(' ');
        wordsMatch = false;
        step = 'words';
      }
      nearStop();
    } else if (e.kind === 'problem') {
      nearProblem = e.text;
    } else if (e.kind === 'stopped') {
      if (near !== 'off') nearClosed = e.reason;
      near = 'off';
    }
  }
  onDestroy(() => {
    unlisten?.();
    if (near !== 'off') api.communityNearbyStop().catch(() => {});
  });

  // ----- QR codes (a backup to nearby and the stick) -----
  let myCard = $state('');
  let scanning = $state(false);
  async function meetByQr() {
    err = '';
    try {
      myCard = await api.communityCard();
      step = 'qr';
    } catch (e) {
      fail(e);
    }
  }
  async function gotCard(text: string) {
    scanning = false;
    try {
      const f = await api.communityCardIn(text);
      if (f.paired) {
        metAlready = [f.name];
        err = end(`You have already met ${f.name}: use 3, Go to the Table`);
        return;
      }
      card = f;
      step = 'words';
    } catch (e) {
      fail(e);
    }
  }
  let qrPeer = $state('');
  let qrPackage = $state('');
  let qrScanning = $state(false);
  let qrGot = $state('');
  async function showPackage() {
    err = '';
    qrGot = '';
    try {
      qrPackage = qrPeer ? await api.communityPackageText(qrPeer) : '';
    } catch (e) {
      fail(e);
    }
  }
  async function gotPackage(text: string) {
    qrScanning = false;
    try {
      const from = await api.communityAcceptText(text);
      qrGot = end(`You got news from ${from}`);
      announce(qrGot);
      await onchanged();
    } catch (e) {
      fail(e);
    }
  }

  // ----- the Table (decided 2026-11-28: "Swap news" stops being a button; news crosses at the Table) -----
  async function openTable(id: string) {
    err = '';
    if (near !== 'off') await nearStop();
    try {
      await api.tableOpen(id);
      announce('The Table opened in its own window.');
    } catch (e) {
      fail(e);
    }
  }
  // Several households at one table (author, 2026-11-30 and 2026-12-01).
  let several = $state<string[]>([]);
  async function openSeats(kind: 'fellowship' | 'village') {
    err = '';
    if (near !== 'off') await nearStop();
    try {
      await api.tableOpenSeats(kind, kind === 'fellowship' ? several : []);
      announce(kind === 'village' ? 'The Village meeting opened in its own window.' : 'The Fellowship table opened in its own window.');
    } catch (e) {
      fail(e);
    }
  }
  function goTable() {
    if (live.length === 1) {
      flow = null;
      openTable(live[0].id);
    } else {
      flow = 'table';
    }
  }

  // ----- swap (the stick and QR codes keep the snapshot swap, under Other ways) -----
  let swapped = $state<SwapResult | null>(null);
  let otherOpen = $state(false);
  /** Other ways to swap news: a USB stick, QR codes, or the network without the Table. */
  function swapOther() {
    flow = 'swap';
    swapped = null;
    otherOpen = true;
  }
  /** Swap news with the stick (and the sharing folder): under Other ways. */
  async function swapStick() {
    flow = 'swap';
    busy = true;
    err = '';
    swapped = null;
    try {
      swapped = await api.communitySwap();
      announce(swapped.received.length ? end(`News from ${list(swapped.received)}`) : 'Swap done.');
      await onchanged();
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  // ----- record help -----
  const VERBS: { id: string; label: string; direction: 'given' | 'received'; kind: string }[] = [
    { id: 'gave', label: 'We gave', direction: 'given', kind: 'gift' },
    { id: 'lent', label: 'We lent', direction: 'given', kind: 'loan' },
    { id: 'helped', label: 'We helped them', direction: 'given', kind: 'help' },
    { id: 'received', label: 'We received', direction: 'received', kind: 'gift' },
    { id: 'borrowed', label: 'We borrowed', direction: 'received', kind: 'loan' },
    { id: 'helpedUs', label: 'They helped us', direction: 'received', kind: 'help' },
    { id: 'practiced', label: 'We practiced together', direction: 'given', kind: 'practice' },
  ];
  let verb = $state('gave');
  let who = $state('');
  let what = $state('');
  let productId = $state('');
  let qty = $state(1);
  let due = $state('');
  let on = $state(today());
  let products = $state<ProductRow[]>([]);
  const live = $derived(v.peers.filter((p) => !p.revokedOn));
  // Which households a visit is prepared for, so Prepare visibly leads to the Table (author, 2026-11-30).
  let prepared = $state<{ name: string; n: number; agreed: boolean }[]>([]);
  $effect(() => {
    const ids = live.map((p) => p.id);
    if (!onprepare || ids.length === 0) return;
    Promise.all(ids.map((id) => api.communityVisit(id).catch(() => null))).then((vs) => {
      prepared = vs.filter((x) => x && x.items.length).map((x) => ({ name: x!.peer, n: x!.items.length, agreed: !!x!.agreedBy }));
    });
  });
  const chosen = $derived(VERBS.find((x) => x.id === verb)!);
  const fromInventory = $derived(chosen.direction === 'given' && (chosen.kind === 'gift' || chosen.kind === 'loan'));
  async function startHelp() {
    flow = 'help';
    err = '';
    if (!who && live.length === 1) who = live[0].id;
    products = await api.products(null, null).catch(() => []);
  }
  let recorded = $state('');
  async function saveHelp() {
    err = '';
    try {
      await api.communityAddAid({
        peerId: who,
        direction: chosen.direction,
        kind: chosen.kind,
        what: productId ? '' : what,
        productId: fromInventory && productId ? productId : null,
        quantity: fromInventory && productId ? qty : null,
        onDate: on,
        returnDue: chosen.kind === 'loan' && due ? due : null,
      });
      const name = live.find((p) => p.id === who)?.name ?? '';
      const thing = productId ? (products.find((p) => p.id === productId)?.name ?? '') : what;
      recorded = end(`Saved: ${chosen.label.toLowerCase()} ${thing}${name ? ` (${name})` : ''}`);
      announce(recorded);
      what = '';
      productId = '';
      qty = 1;
      due = '';
      await onchanged();
    } catch (e) {
      fail(e);
    }
  }
</script>

<section class="card start" aria-labelledby="cs-h">
  <h2 id="cs-h">What would you like to do?</h2>
  <p class="hint">
    {live.length
      ? `Already met ${list(live.map((p) => p.name))}? Each time you see them: 2, Prepare for a visit (when you have time), then 3, Go to the Table.`
      : 'Start with 1. You meet each household once, in person; after that it is 2, Prepare, and 3, the Table.'}
    <button type="button" class="linkish" onclick={() => go('villageguide')}>How the Village works</button>
  </p>
  <ol class="big">
    <li>
      <button type="button" class="primary" aria-pressed={flow === 'meet'} onclick={startMeet}>
        <span class="t"><span class="n">1</span> Meet a new household</span><span class="s">Once, together, in person.</span>
      </button>
    </li>
    <li>
      <button type="button" class="primary" disabled={live.length === 0 || !onprepare} onclick={() => onprepare?.()}>
        <span class="t"><span class="n">2</span> Prepare for a visit</span><span class="s">{live.length ? 'Before you go, together: what they may see, and what to bring, ask, talk over and promise. It waits at the top of the Table.' : 'Meet a household first (1).'}</span>
        {#if prepared.length}
          <span class="s ready">Ready for the Table: {prepared.map((x) => `${x.name} (${x.n === 1 ? '1 thing' : `${x.n} things`}${x.agreed ? ', agreed' : ', not yet agreed'})`).join('; ')}.</span>
        {/if}
      </button>
    </li>
    <li>
      <button type="button" class="primary" aria-pressed={flow === 'table'} disabled={busy || live.length === 0} onclick={goTable}>
        <span class="t"><span class="n">3</span> Go to the Table</span><span class="s">{live.length ? 'When you are together: your news crosses, you lay out what to give and ask, agree, and part with the same record.' : 'Meet a household first (1).'}</span>
      </button>
    </li>
    <li>
      <button type="button" class="primary" aria-pressed={flow === 'help'} disabled={live.length === 0} onclick={startHelp}>
        <span class="t"><span class="n">4</span> Record help</span><span class="s">Something given, lent or done. It reaches them the next time you sit at the Table or swap news.</span>
      </button>
    </li>
  </ol>
  <p class="prep">
    <button type="button" class="linkish" disabled={live.length === 0} onclick={swapOther}>Other ways to swap news: a USB stick, or QR codes</button>
  </p>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

{#if flow === 'table'}
  <section class="card flow" aria-labelledby="cs-table-h">
    <h2 id="cs-table-h">Go to the Table</h2>
    <p class="step">With which household? Both of you choose <strong>Go to the Table</strong>, each on your own computer, on the same Wi-Fi or paired by Bluetooth.</p>
    <ul class="choose">
      {#each live as p (p.id)}
        <li><button type="button" class="primary" onclick={() => openTable(p.id)}>{p.name}</button></li>
      {/each}
    </ul>
    {#if live.length > 1}
      <details class="several">
        <summary>Several households at one table</summary>
        <p class="hint">
          Each computer connects to every other. You deal with one household at a time, and each pair keeps its own record and its own
          closing number. Everyone chooses the same way on their own computer.
        </p>
        <fieldset>
          <legend>A Fellowship table: tick up to 8 households (9 with yours)</legend>
          {#each live as p (p.id)}
            <label class="check"><input type="checkbox" checked={several.includes(p.id)} disabled={!several.includes(p.id) && several.length >= 8}
              onchange={(e) => (several = e.currentTarget.checked ? [...several, p.id] : several.filter((x) => x !== p.id))} /> {p.name}</label>
          {/each}
        </fieldset>
        <button type="button" class="primary" disabled={several.length === 0} onclick={() => openSeats('fellowship')}>Sit down together ({several.length + 1} households)</button>
        <p class="hint">Or a <strong>Village meeting</strong>: any household you have paired with may sit down, as many as come. Others at the meeting are counted, and you can meet them there.</p>
        <button type="button" onclick={() => openSeats('village')}>Open a Village meeting</button>
      </details>
    {/if}
  </section>
{:else if flow === 'meet'}
  <section class="card flow" aria-labelledby="cs-meet-h">
    <h2 id="cs-meet-h">Meet a new household</h2>
    {#if step === 'start'}
      <p class="step">Sit together, each at your own computer, on the same Wi-Fi (a phone's hotspot will do).</p>
      <p class="step">Both of you press <strong>Meet nearby</strong>. It does not matter who goes first.</p>
      {#if near === 'meet'}
        <p role="status" class="looking">Looking for the other household…</p>
        <button type="button" onclick={nearStop}>Stop</button>
      {:else}
        <button type="button" class="primary" onclick={() => nearStart('meet')}>Meet nearby</button>
      {/if}
      {#if nearProblem}<p class="warn">{nearProblem}</p>{/if}
      {#if nearClosed}<p class="hint">{nearClosed}</p>{/if}
      <details class="other">
        <summary>Other ways: a USB stick, or QR codes</summary>
        <h3>With a USB stick</h3>
        <p class="step">Plug the stick into this computer, then press <strong>Start</strong>.</p>
        {#if noStick}<p class="warn">No USB stick found. Plug it in and press Start again.</p>{/if}
        <button type="button" disabled={busy} onclick={lookForCards}>Start</button>
        <h3>With QR codes</h3>
        <p class="step">Each computer shows a code and reads the other's with its camera.</p>
        <button type="button" onclick={meetByQr}>Use QR codes</button>
      </details>
    {:else if step === 'qr'}
      <p class="step"><strong>1.</strong> Turn this screen toward their camera, so they can read your code.</p>
      <QrShow text={myCard} kind="c" label={`${v.me?.name ?? 'Our'} card`} />
      <p class="step"><strong>2.</strong> Then read theirs.</p>
      {#if scanning}
        <QrScan kind="c" onresult={gotCard} oncancel={() => (scanning = false)} />
      {:else}
        <button type="button" class="primary" onclick={() => (scanning = true)}>Read their code with the camera</button>
      {/if}
    {:else if step === 'handover'}
      <p class="step">Your card is on the stick.</p>
      <p class="step"><strong>Hand the stick to the other household.</strong> They press <em>Meet a new household</em> and <em>Start</em> too.</p>
      <p class="step">When they hand it back, plug it in here and press <strong>Continue</strong>.</p>
      {#if metAlready.length}<p class="hint">{end(`You have already met ${list(metAlready)}: for them, use 3, Go to the Table`)}</p>{/if}
      <button type="button" class="primary" disabled={busy} onclick={lookForCards}>Continue</button>
      {#if noStick}<p class="warn">No USB stick found. Plug it in and press Continue.</p>{/if}
    {:else if step === 'choose'}
      <p class="step">More than one household's card is on the stick. Which one are you meeting now?</p>
      {#each found as f (f.id)}
        <button type="button" onclick={() => { card = f; step = 'words'; }}>{f.name}</button>
      {/each}
    {:else if step === 'words' && card}
      <p class="step">You are meeting <strong>{card.name}</strong>.</p>
      {#if theirWords.length}
        <h3 id="cs-num-h">1. Check the number on both screens</h3>
        <p class="number" aria-labelledby="cs-num-h">{meetNumber}</p>
        <p class="step">Look at their screen, side by side: it must show this same number.</p>
        <label class="check"><input type="checkbox" bind:checked={wordsMatch} /> Their screen shows this same number</label>
        <details class="why">
          <summary>Why check, and what if it differs?</summary>
          <p>
            Each computer works the number out by itself, from the two cards it actually received. If another computer on the same network slipped its own
            card in between, pretending to be them, your two screens would hold different cards and show different numbers.
          </p>
          <p><strong>If the numbers differ, do not finish.</strong> Press Meet nearby again. If they still differ, meet with the USB stick instead (Other ways), off that network.</p>
          <p>
            A copied card is harmless by itself: it carries no secret key, so whoever copied it can neither open your news nor send news in that
            household's name.
          </p>
          <p>
            The real risk is a lost or stolen computer. Its PIN protects it. If a household's computer is lost or stolen, they should tell you at once:
            revoke the pairing (Households › Paired households), and meet again in person once they have restored their household key.
          </p>
        </details>
      {:else}
        <h3 id="cs-say-h">1. Say these words to them</h3>
        <p class="words" aria-labelledby="cs-say-h">{#each v.me?.fingerprint ?? [] as w, i (i)}<span>{i < 5 ? `${w} ` : w}</span>{/each}</p>
        <h3>2. Type the words they say to you</h3>
        <div class="field"><label for="cs-words">Their six words</label><input id="cs-words" bind:value={words} autocomplete="off" /></div>
        <p class="hint">They read the words from their own screen. If what they say differs from what your computer expects, the card is not theirs and pairing is refused.</p>
      {/if}
      <h3>{theirWords.length ? 2 : 3}. Choose what to share with {card.name}</h3>
      <p class="hint">The basics are ticked for you. Change any you like; you can change them later too. Items, amounts and where things are kept are never shared.</p>
      {#each v.categories.filter(([k]) => k !== 'town') as [k, label] (k)}
        <label class="check"><input type="checkbox" checked={cats.includes(k)} onchange={(e) => toggle(k, e.currentTarget.checked)} /> {label}</label>
      {/each}
      <h3>{theirWords.length ? 3 : 4}. Agree</h3>
      <ApprovalBox id="cs-meet-ok" deciders={v.deciders} problem={v.decidersProblem} bind:agreed />
      <button type="button" class="primary" disabled={busy || (theirWords.length > 0 && !wordsMatch)} onclick={finishMeet}>Finish meeting</button>
    {:else if step === 'done'}
      <p class="step"><strong>{end(`You have met ${pairedName}`)}</strong></p>
      <p class="step">They finish on their computer too.</p>
      <p class="step next"><strong>Now both press 3, Go to the Table.</strong> Your news crosses as soon as you sit down. From now on, each time you meet: go to the Table, and seal and part before you go.</p>
      <button type="button" onclick={() => (flow = null)}>Done</button>
    {/if}
  </section>
{:else if flow === 'swap'}
  <section class="card flow" aria-labelledby="cs-swap-h" aria-live="polite">
    <h2 id="cs-swap-h">Swap news</h2>
    {#if near === 'swap'}
      <p role="status" class="looking">Looking for {list(live.map((p) => p.name))}… Ask them to press <strong>Swap news</strong> too, on the same Wi-Fi. It does not matter who goes first.</p>
      <button type="button" onclick={nearStop}>Stop</button>
    {/if}
    {#each nearSwapped as x (x.name)}
      <p class="step" class:okmsg={x.got}>{x.got ? end(`You swapped news with ${x.name}`) : `${x.name}: ${x.note ?? ''}`}</p>
      {#if x.got && (swapsToday[x.name] ?? 0) === 1}
        <p class="step next">
          <strong>First swap done:</strong> you each have the other's latest news. Look it over together (Requests, and the Village reports), and record any
          help as it happens. <strong>Before you part, both press Swap news again</strong>, so what you gave, lent or agreed today reaches both sides.
        </p>
      {:else if x.got && (swapsToday[x.name] ?? 0) >= 2}
        <p class="step next"><strong>Swap before parting done:</strong> today's help and requests are on both sides. All set until you meet again.</p>
      {/if}
    {/each}
    {#if nearProblem}<p class="warn">{nearProblem}</p>{/if}
    {#if near === 'off' && nearClosed}
      <p class="hint">{nearClosed}</p>
      <button type="button" onclick={() => nearStart('swap')}>Look again</button>
    {/if}
    <details class="other" open={otherOpen}>
      <summary>Other ways: a USB stick, or QR codes</summary>
      <h3>With a USB stick</h3>
      <p class="step">Plug in the stick and press the button. Then hand the stick to the other household.</p>
      <button type="button" disabled={busy} onclick={swapStick}>Swap news with the stick</button>
    {#if busy}
      <p role="status">Swapping…</p>
    {:else if swapped}
      {#if !swapped.stick}
        <p class="warn">No USB stick found.</p>
        <p class="step">Your news is ready in the Community Sharing folder. Plug in the stick and press <strong>Swap news</strong> again.</p>
      {:else}
        <p class="step">{swapped.received.length ? end(`You got news from ${list(swapped.received)}`) : 'No new news was waiting for you.'}</p>
        {#if swapped.left.length}<p class="step">{end(`You left news for ${list(swapped.left)}`)}</p>{/if}
        {#if swapped.left.length}
          <p class="step next"><strong>Next:</strong> eject the stick and hand it to {list(swapped.left)}. When it comes back, press <strong>Swap news</strong> again to get their reply.</p>
        {/if}
      {/if}
      {#if swapped.nothingShared.length}<p class="hint">{end(`You are not sharing anything with ${list(swapped.nothingShared)} yet (Households › Paired households)`)}</p>{/if}
      {#if swapped.refused.length}
        <p class="warn">Not accepted:</p>
        <ul>{#each swapped.refused as r (r.file)}<li>{r.reason}</li>{/each}</ul>
      {/if}
    {/if}
      <h3>With QR codes</h3>
      <div class="qrswap">
      <p class="step">Sit together. Each of you shows your code, and reads the other's with the camera. It does not matter who goes first.</p>
      <div class="field">
        <label for="cs-qr-peer">With which household?</label>
        <select id="cs-qr-peer" bind:value={qrPeer} onchange={showPackage}>
          <option value="">Choose…</option>
          {#each live as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      </div>
      {#if qrPackage}
        <p class="step"><strong>1.</strong> Turn this screen toward their camera.</p>
        <QrShow text={qrPackage} kind="p" label={`News for ${live.find((x) => x.id === qrPeer)?.name ?? ''}`} />
        <p class="step"><strong>2.</strong> Then read their codes.</p>
        {#if qrScanning}
          <QrScan kind="p" onresult={gotPackage} oncancel={() => (qrScanning = false)} />
        {:else}
          <button type="button" class="primary" onclick={() => (qrScanning = true)}>Read their codes with the camera</button>
        {/if}
      {/if}
      {#if qrGot}<p class="okmsg" role="status">{qrGot}</p>{/if}
      </div>
    </details>
  </section>
{:else if flow === 'help'}
  <section class="card flow" aria-labelledby="cs-help-h">
    <h2 id="cs-help-h">Record help</h2>
    <div class="field">
      <label for="cs-who">Which household?</label>
      <select id="cs-who" bind:value={who}><option value="">Choose…</option>{#each live as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
    </div>
    <div class="field">
      <label for="cs-verb">What happened?</label>
      <select id="cs-verb" bind:value={verb}>{#each VERBS as x (x.id)}<option value={x.id}>{x.label}</option>{/each}</select>
    </div>
    {#if fromInventory}
      <div class="field">
        <label for="cs-item">From our inventory (optional)</label>
        <select id="cs-item" bind:value={productId}>
          <option value="">Not from the inventory</option>
          {#each products as p (p.id)}<option value={p.id}>{p.brand ? `${p.brand} ` : ''}{p.name}</option>{/each}
        </select>
      </div>
    {/if}
    {#if productId}
      <div class="field"><label for="cs-qty">How many?</label><input id="cs-qty" type="number" min="0.01" step="any" bind:value={qty} /></div>
      <p class="hint">
        {chosen.kind === 'loan'
          ? 'It comes off your inventory count while it is out, and goes back on when you mark it returned.'
          : 'It comes off your inventory count: it is theirs now.'}
      </p>
    {:else}
      <div class="field"><label for="cs-what">What was it?</label><input id="cs-what" bind:value={what} /></div>
    {/if}
    <div class="field"><label for="cs-on">When?</label><input id="cs-on" type="date" bind:value={on} /></div>
    {#if chosen.kind === 'loan'}
      <div class="field"><label for="cs-due">To come back by</label><input id="cs-due" type="date" bind:value={due} /></div>
    {/if}
    <button type="button" class="primary" disabled={!who} onclick={saveHelp}>Save</button>
    {#if recorded}
      <p class="okmsg" role="status">{recorded}</p>
      <p class="step">Next: when you see them, press <strong>3, Go to the Table</strong> so they get it.</p>
      <button type="button" onclick={goTable}>Go to the Table now</button>
    {/if}
    <p class="hint">They will see it the next time you sit at the Table or swap news. There are no balances: it is a record of neighborliness, not a debt.</p>
  </section>
{/if}

<style>
  .prep {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    flex-wrap: wrap;
    margin-top: 0.75rem;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
  }
  .number {
    font-size: 2.2rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    margin: 0.25rem 0;
  }
  .why {
    margin: 0.5rem 0;
  }
  .other {
    margin-top: 1rem;
    border-top: 1px solid var(--divider);
    padding-top: 0.5rem;
  }
  .other summary {
    cursor: pointer;
  }
  .looking {
    font-weight: 600;
  }
  .big {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(14rem, 100%), 1fr));
    gap: 0.75rem;
  }
  .big li {
    display: flex;
  }
  .big button {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.2rem;
    padding: 1rem 1.1rem;
    text-align: left;
  }
  .big button[aria-pressed='true'] {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }
  .t {
    font-size: 1.25rem;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .n {
    display: inline-grid;
    place-items: center;
    width: 1.8rem;
    height: 1.8rem;
    border-radius: 50%;
    border: 2px solid currentColor;
    font-size: 1.05rem;
  }
  .s {
    font-size: 0.95rem;
    font-weight: 400;
  }
  .s.ready {
    font-weight: 700;
    margin-top: 0.25rem;
  }
  .step {
    font-size: 1.1rem;
    margin: 0.5rem 0;
  }
  .next {
    border-left: 4px solid var(--accent);
    padding-left: 0.6rem;
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 2rem;
    font-size: 1.6rem;
    font-weight: 700;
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
