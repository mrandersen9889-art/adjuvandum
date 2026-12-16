<!--
  Requests (Phase 9 stage 2; intake E15, A3): post a need or an offer to chosen households,
  see who can fill it, answer "We can help", and, for a household that speaks for a group,
  pass a request along with the poster's signature kept.

  Everything travels in the next Swap news (stick, folder or QR): nothing is sent at once.
  The match shows on both sides: the poster sees who said they can help, and who has it
  extra; the helper sees its answer went out.
-->
<script lang="ts">
  import { api, errorText, type CommunityView, type IncomingRequest, type MyRequest, type RequestBoard } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ApprovalBox from './ApprovalBox.svelte';

  let { v, onchanged }: { v: CommunityView; onchanged?: () => void } = $props();

  let board = $state<RequestBoard | null>(null);
  let msg = $state('');
  let err = $state('');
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
  async function load() {
    try {
      board = await api.communityRequests();
    } catch (e) {
      fail(e);
    }
  }
  load();

  const live = $derived(v.peers.filter((p) => !p.revokedOn));
  let form = $state({ kind: 'need' as 'need' | 'offer', lifeline: '', what: '', note: '', urgent: false, openDays: 14, relayOk: false, to: [] as string[] });
  let agreed = $state<string[]>([]);
  function toggleTo(id: string, on: boolean) {
    form.to = on ? [...new Set([...form.to, id])] : form.to.filter((x) => x !== id);
  }
  async function post() {
    try {
      await api.communityPostRequest(
        { kind: form.kind, lifeline: form.lifeline || null, what: form.what, note: form.note || null, urgent: form.urgent, openDays: form.openDays, relayOk: form.relayOk, to: form.to },
        agreed,
      );
      const n = form.to.length;
      form = { ...form, what: '', note: '', urgent: false, relayOk: false, to: [] };
      agreed = [];
      say(`Posted. It goes to ${n === 1 ? 'that household' : `those ${n} households`} with your next Swap news.`);
      await load();
      onchanged?.();
    } catch (e) {
      fail(e);
    }
  }
  async function close(r: MyRequest) {
    try {
      await api.communityCloseRequest(r.notice.id);
      say('Closed. The others see it closed after your next Swap news.');
      await load();
    } catch (e) {
      fail(e);
    }
  }
  async function remove(r: MyRequest) {
    try {
      await api.communityRemoveRequest(r.notice.id);
      say('Removed.');
      await load();
    } catch (e) {
      fail(e);
    }
  }
  let notes = $state<Record<string, string>>({});
  async function answer(i: IncomingRequest, withdrawn = false) {
    try {
      await api.communityAnswerRequest(i.notice.id, notes[i.notice.id] || null, withdrawn);
      say(withdrawn ? 'Answer taken back.' : `Answered. ${i.notice.originName} sees it after your next Swap news.`);
      await load();
      onchanged?.();
    } catch (e) {
      fail(e);
    }
  }
  async function relay(i: IncomingRequest, on: boolean) {
    try {
      await api.communityRelayRequest(i.notice.id, on);
      say(on ? `Passing it along for ${board?.speaksFor}, with ${i.notice.originName}'s signature kept.` : 'No longer passed along.');
      await load();
    } catch (e) {
      fail(e);
    }
  }
  const trustWord = (t: string) => (t === 'confirmed' ? 'trust confirmed' : t === 'unsure' ? 'unsure: reconfirm in person' : 'not paired with you');
  const strengthWord = (s: number) => (s >= 4 ? 'Said so' : s === 3 ? 'Posted a match' : s === 2 ? 'Likely' : 'Possible');
</script>

{#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
{#if err}<p class="error" role="alert">{err}</p>{/if}

<section class="card" aria-labelledby="rq-new-h">
  <h2 id="rq-new-h">Post a need or an offer</h2>
  <p class="hint">Say it in plain words. It goes only to the households you tick, with your next Swap news. Never write where things are kept.</p>
  {#if !live.length}
    <p>Pair with a household first (Start here › Meet a new household).</p>
  {:else}
    <fieldset class="kind">
      <legend>This is</legend>
      <label class="check"><input type="radio" name="rq-kind" value="need" bind:group={form.kind} /> Something we need</label>
      <label class="check"><input type="radio" name="rq-kind" value="offer" bind:group={form.kind} /> Something we can offer</label>
    </fieldset>
    <div class="field">
      <label for="rq-what">{form.kind === 'need' ? 'What we need' : 'What we can offer'}</label>
      <input id="rq-what" bind:value={form.what} placeholder={form.kind === 'need' ? 'Water for 4 people, 3 days' : 'Firewood, two cords'} />
    </div>
    <div class="field">
      <label for="rq-life">Lifeline it touches (for matching)</label>
      <select id="rq-life" bind:value={form.lifeline}>
        <option value="">None of these</option>
        {#each board?.lifelines ?? [] as [id, name] (id)}<option value={id}>{name}</option>{/each}
      </select>
    </div>
    <div class="field"><label for="rq-note">A note (optional)</label><input id="rq-note" bind:value={form.note} placeholder="Can pick up; any time after noon" /></div>
    <div class="row">
      {#if form.kind === 'need'}<label class="check"><input type="checkbox" bind:checked={form.urgent} /> Urgent</label>{/if}
      <div class="field small"><label for="rq-days">Open for (days)</label><input id="rq-days" type="number" min="1" max="90" bind:value={form.openDays} /></div>
    </div>
    <label class="check"><input type="checkbox" bind:checked={form.relayOk} /> A household that speaks for a group (a parish, CERT team or co-op) may pass this along to its village</label>
    <fieldset>
      <legend>Send it to</legend>
      {#each live as p (p.id)}
        <label class="check"><input type="checkbox" checked={form.to.includes(p.id)} onchange={(e) => toggleTo(p.id, e.currentTarget.checked)} /> {p.name}{p.level === 'cooperation' ? ' (fellowship)' : ''}{p.groupName ? `, for ${p.groupName}` : ''}</label>
      {/each}
    </fieldset>
    <ApprovalBox deciders={v.deciders} problem={v.decidersProblem} bind:agreed id="rq-agree" />
    <button type="button" class="primary" onclick={post}>Post it</button>
  {/if}
</section>

<section class="card" aria-labelledby="rq-in-h">
  <h2 id="rq-in-h">From other households</h2>
  {#if !board}
    <p role="status">Loading…</p>
  {:else if !board.incoming.length}
    <p>Nothing has come in. Requests arrive with Swap news.</p>
  {:else}
    <ul class="list">
      {#each board.incoming as i (i.notice.id)}
        <li class:closed={!i.open}>
          <p>
            <strong>{i.notice.kind === 'need' ? 'Needs' : 'Offers'}:</strong> {i.notice.what}
            {#if i.notice.urgent && i.open}<span class="badge urgent">Urgent</span>{/if}
            {#if !i.open}<span class="badge">{i.notice.closed ? 'Closed' : 'Past its date'}</span>{/if}
          </p>
          <p class="hint">
            From {i.notice.originName}{i.notice.via ? `, passed along by ${i.notice.via} (signature checked; ${i.posterPaired ? 'also paired with you' : 'not paired with you'})` : ''}
            · posted {i.notice.postedOn}, open until {i.notice.untilOn}{i.lifelineName ? ` · ${i.lifelineName}` : ''}
          </p>
          {#if i.notice.note}<p>{i.notice.note}</p>{/if}
          {#if i.weCould.length}<p class="match">{i.weCould.join(' ')}</p>{/if}
          {#if i.open}
            {#if i.myAnswer && !i.myAnswer.withdrawn}
              <p class="okmsg">You said you can help{i.myAnswer.note ? `: ${i.myAnswer.note}` : ''}.</p>
              <button type="button" onclick={() => answer(i, true)}>Take it back</button>
            {:else if i.notice.kind === 'need'}
              <div class="field"><label for={`rq-n-${i.notice.id}`}>A note with your answer (optional)</label><input id={`rq-n-${i.notice.id}`} bind:value={notes[i.notice.id]} placeholder="Two cases on the porch tonight" /></div>
              <button type="button" class="primary" onclick={() => answer(i)}>We can help</button>
            {:else}
              <div class="field"><label for={`rq-n-${i.notice.id}`}>A note with your answer (optional)</label><input id={`rq-n-${i.notice.id}`} bind:value={notes[i.notice.id]} /></div>
              <button type="button" class="primary" onclick={() => answer(i)}>We could use this</button>
            {/if}
            {#if i.canRelay}
              <label class="check"><input type="checkbox" checked={i.relayed} onchange={(e) => relay(i, e.currentTarget.checked)} /> Pass it along for {board.speaksFor}</label>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<section class="card" aria-labelledby="rq-mine-h">
  <h2 id="rq-mine-h">Ours</h2>
  {#if board && !board.mine.length}
    <p>None posted.</p>
  {:else if board}
    <ul class="list">
      {#each board.mine as r (r.notice.id)}
        <li class:closed={!r.open}>
          <p>
            <strong>{r.notice.kind === 'need' ? 'We need' : 'We offer'}:</strong> {r.notice.what}
            {#if r.notice.urgent && r.open}<span class="badge urgent">Urgent</span>{/if}
            {#if !r.open}<span class="badge">{r.notice.closed ? `Closed ${r.closedOn ?? ''}` : 'Past its date'}</span>{/if}
          </p>
          <p class="hint">To {r.to.join(', ') || 'no one now'} · posted {r.notice.postedOn}, open until {r.notice.untilOn}{r.lifelineName ? ` · ${r.lifelineName}` : ''}{r.notice.relayOk ? ' · may be passed along' : ''}</p>
          {#if r.matches.length}
            <table>
              <caption class="sr">Who can {r.notice.kind === 'need' ? 'fill it' : 'use it'}</caption>
              <thead><tr><th scope="col">Household</th><th scope="col">How sure</th><th scope="col">Why</th><th scope="col">Trust</th></tr></thead>
              <tbody>
                {#each r.matches as m (m.household)}
                  <tr><td>{m.household}{m.via ? ` (via ${m.via})` : ''}</td><td>{strengthWord(m.strength)}</td><td>{m.reason}</td><td>{trustWord(m.trust)}</td></tr>
                {/each}
              </tbody>
            </table>
          {:else if r.open}
            <p class="hint">No match yet. Answers and what others share arrive with Swap news.</p>
          {/if}
          <div class="row">
            {#if !r.notice.closed}<button type="button" onclick={() => close(r)}>{r.notice.kind === 'need' ? 'It is filled: close it' : 'Close it'}</button>{/if}
            <button type="button" onclick={() => remove(r)}>Remove</button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .list {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .list > li {
    border-top: 1px solid var(--divider);
    padding: 0.6rem 0;
  }
  .list > li.closed {
    opacity: 0.75;
  }
  .badge {
    display: inline-block;
    margin-left: 0.4rem;
    padding: 0 0.4rem;
    border: 1px solid currentColor;
    border-radius: 0.3rem;
    font-size: 0.85em;
  }
  .badge.urgent {
    font-weight: 700;
  }
  .match {
    font-weight: 600;
  }
  .row {
    display: flex;
    gap: 0.75rem;
    flex-wrap: wrap;
    align-items: end;
  }
  .small input {
    width: 6rem;
  }
  .kind {
    border: none;
    padding: 0;
  }
  table {
    border-collapse: collapse;
    margin: 0.4rem 0;
  }
  th,
  td {
    text-align: left;
    padding: 0.2rem 0.6rem 0.2rem 0;
    vertical-align: top;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
