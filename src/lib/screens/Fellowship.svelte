<!--
  Fellowship (Phase 9; the author's name for the close circle, 2026-11-25): the few
  households of the village who plan together, a "most valuable player" standing.
  They also see who knows which skill, and our town. Each is asked twice a year
  "still close?". Moving a household up needs trust reconfirmed in person; the rest
  (help both ways, practice together) is advice. Its own screen, beside the Village,
  so each stays clear.
-->
<script lang="ts">
  import VillageTabs from '../components/VillageTabs.svelte';
  import { api, errorText, type CommunityView, type Contact } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';
  import ApprovalBox from '../components/ApprovalBox.svelte';
  import PeerCard from '../components/PeerCard.svelte';

  let v = $state<CommunityView | null>(null);
  let contacts = $state<Contact[]>([]);
  let loadErr = $state('');
  let msg = $state('');
  let err = $state('');
  async function reload() {
    try {
      v = await api.community();
      contacts = await api.contacts().catch(() => []);
    } catch (e) {
      loadErr = errorText(e);
    }
  }
  reload();
  const outside = $derived(contacts.filter((c) => !c.household && c.contactKind !== 'organization'));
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
  const live = $derived((v?.peers ?? []).filter((p) => !p.revokedOn));
  const fellows = $derived(live.filter((p) => p.level === 'cooperation'));
  const village = $derived(live.filter((p) => p.level === 'community'));

  let inviting = $state<string | null>(null);
  let agreed = $state<string[]>([]);
  async function invite(id: string, name: string) {
    try {
      await api.communitySetLevel(id, 'cooperation', agreed);
      agreed = [];
      inviting = null;
      say(end(`${name} is now in our fellowship`));
      await reload();
    } catch (e) {
      fail(e);
    }
  }
</script>

<h1 id="screen-title" tabindex="-1">Fellowship</h1>
<VillageTabs />
<p class="hint">
  The households of your village you would stand beside: close friends who plan together. They also see who in your household knows which skill, and your
  town. Practice within your own family first, and then with each family of your fellowship.
  <a href="#vg" onclick={(e) => { e.preventDefault(); go('villageguide'); }}>How the Village works</a>
</p>

{#if loadErr}<p class="error" role="alert">{loadErr}</p>{/if}
{#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
{#if err}<p class="error" role="alert">{err}</p>{/if}

{#if !v}
  <p role="status">Loading…</p>
{:else if !v.me}
  <section class="card">
    <p>Set up your household on the Village screen first, and meet a household there.</p>
    <button type="button" class="primary" onclick={() => go('community')}>Go to Village</button>
  </section>
{:else}
  {#if fellows.length === 0}
    <section class="card">
      <h2>No one in your fellowship yet</h2>
      <p>Choose from your village below. You meet a household first in the Village (1, Meet a new household).</p>
    </section>
  {/if}
  {#each fellows as p (p.id)}
    <PeerCard {p} {v} {outside} mode="fellowship" onchanged={reload} {say} {fail} />
  {/each}

  <section class="card" aria-labelledby="fw-inv-h">
    <h2 id="fw-inv-h">Invite from the village</h2>
    {#if village.length === 0}
      <p class="hint">Everyone you have met is already in your fellowship, or you have not met anyone yet.</p>
      {#if (v.peers ?? []).some((p) => p.revokedOn)}
        <p class="hint">A household you stopped sharing with must be met again first (Village › 1 Meet a new household).</p>
      {/if}
    {:else}
      <p class="hint">Only trust reconfirmed in person within the year is required. The rest is advice.</p>
      <ul class="plain">
        {#each village as p (p.id)}
          <li>
            <strong>{p.name}</strong>
            {#if inviting === p.id}
              <ul>{#each p.advice.notes as n, i (i)}<li>{n}</li>{/each}</ul>
              <ApprovalBox id={`fw-ok-${p.id}`} deciders={v.deciders} problem={v.decidersProblem} bind:agreed />
              <button type="button" class="primary" onclick={() => invite(p.id, p.name)}>Bring {p.name} into our fellowship</button>
              <button type="button" onclick={() => (inviting = null)}>Not now</button>
            {:else}
              <span class="hint">{p.advice.ready ? 'All the advice is met.' : 'Some advice not yet met.'}</span>
              <button type="button" onclick={() => { inviting = p.id; agreed = []; }}>Consider {p.name}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain > li {
    margin: 0.6rem 0;
  }
  .okmsg {
    font-weight: 700;
  }
</style>
