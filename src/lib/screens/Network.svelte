<!--
  Network (Assessment; Phase 8). The household's ties read as a network
  (docs/integration-ecology-network.md): what would break if one person or
  link were lost, who the bridges are, how far each tie has been tested, the
  balance of bonding, bridging and linking ties, who takes charge, the stages
  of an emergency, and repair and drill times. Each gap can become a goal
  ("Create Goal"), due in 90 days like the Hunker-Down Test's actions.
-->
<script lang="ts">
  import { api, errorText, stamp, today, type Finding, type NetworkView } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, openGoals } from '../stores/nav.svelte';
  import Cue from '../components/Cue.svelte';
  import TrendChart from '../components/TrendChart.svelte';

  let v = $state<NetworkView | null>(null);
  let loadError = $state('');
  let goalTitles = $state<string[]>([]);
  async function load() {
    try {
      const [n, g] = await Promise.all([api.networkAssessment(), api.goals()]);
      v = n;
      goalTitles = g.map((x) => x.title.toLowerCase());
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  const in90 = () => {
    const d = new Date(`${today()}T12:00:00`);
    d.setDate(d.getDate() + 90);
    return today(d);
  };
  let msg = $state('');
  let newGoal = $state('');
  async function planThis(f: Finding) {
    msg = '';
    newGoal = '';
    try {
      const families = await api.suggestFamilies(f.action).catch(() => []);
      newGoal = await api.saveGoal(null, { title: f.action, kind: f.goalKind, maslowTier: 2, targetDate: in90(), resources: [], families, notes: f.text, antiVision: `If nothing changes: ${f.text}` });
      goalTitles = [...goalTitles, f.action.toLowerCase()];
      msg = `Goal added: ${f.action}, due in 90 days.`;
      announce(msg);
    } catch (e) {
      msg = errorText(e);
    }
  }
  const planned = (f: Finding) => goalTitles.includes(f.action.toLowerCase());
  const KIND: Record<string, string> = {
    skill: 'Skill', pathway: 'Pathway', dependency: 'Dependency', role: 'Duty', hero: 'Duties', route: 'Route', succession: 'Succession', contact: 'Ties',
  };
  const days = (n: number | null) => (n == null ? '—' : `${n} day${n === 1 ? '' : 's'}`);
  const mins = (n: number | null) => (n == null ? '—' : `${n} min`);
</script>

<h1 id="screen-title" tabindex="-1">Network</h1>
<p class="hint">A household's resilience is a property of its network, not only of its stockpile. Each finding leads to an action; "Create Goal" makes it a goal due in 90 days. <button type="button" class="linkish" onclick={() => go('socialmap')}>Open the Social Map</button></p>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if !v}
  <p role="status">Loading…</p>
{:else}
  {#if msg}<p class="okmsg" role="status">{msg}{#if newGoal && msg.startsWith('Goal added')}{' '}<button type="button" class="linkish" onclick={() => openGoals(newGoal)}>Open the goal</button>{/if}</p>{/if}

  <section class="card" aria-labelledby="nw-spf-h">
    <h2 id="nw-spf-h">1. Single points of failure</h2>
    <p class="hint">Things that stop if one person, one pathway, one route or one link is lost. Two is one, and one is none.</p>
    {#if v.singlePoints.length === 0}
      <p><Cue status="ok" label="NONE FOUND" /> No single points of failure in what is recorded.</p>
    {:else}
      <ul class="findings">
        {#each v.singlePoints as f, i (i)}
          <li>
            <span class="kind">{KIND[f.kind] ?? f.kind}</span>
            <span>{f.text}</span>
            {#if planned(f)}<span class="hint">Planned as a goal.</span>
            {:else}<button type="button" onclick={() => planThis(f)} aria-label={`Create Goal: ${f.action}`}>Create Goal</button>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card" aria-labelledby="nw-br-h">
    <h2 id="nw-br-h">2. Your bridges</h2>
    <p class="hint">The contacts who connect the household to the most help: skills it lacks, tools and resources, ties to agencies, people they know, and whether they would show up.</p>
    {#if v.bridges.length === 0}
      <p class="hint">No outside contacts with skills, tools or links yet. Add them on <button type="button" class="linkish" onclick={() => go('relationships')}>Relationships</button>.</p>
    {:else}
      <ol class="bridges">
        {#each v.bridges as b (b.id)}<li><strong>{b.name}</strong> <span class="hint">{b.circle}</span><div>{b.why.join(' · ')}</div></li>{/each}
      </ol>
      {#if v.withoutTop}
        <div class="stress" role="group" aria-labelledby="nw-wt-h">
          <h3 id="nw-wt-h">If your top {v.withoutTop.removed.length} are unavailable</h3>
          <p>{v.withoutTop.summary}</p>
        </div>
      {/if}
    {/if}
  </section>

  <section class="card" aria-labelledby="nw-tq-h">
    <h2 id="nw-tq-h">3. Tie quality</h2>
    <p class="hint">Your judgment ("Would they show up?") beside the evidence: help actually given and received, and how recently. Ties needing attention come first.</p>
    {#if v.ties.length === 0}<p class="hint">No outside contacts yet.</p>{:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Each tie: trust, help given and received, last exchange, and what it suggests</caption>
        <thead><tr><th scope="col">Contact</th><th scope="col">Would they show up?</th><th scope="col" class="num">Given</th><th scope="col" class="num">Received</th><th scope="col">Last exchange</th><th scope="col">Note</th></tr></thead>
        <tbody>
          {#each v.ties as t (t.id)}
            <tr>
              <th scope="row">{t.name} <span class="hint">{t.circle}</span></th>
              <td>{t.trustLabel}</td><td class="num">{t.given}</td><td class="num">{t.received}</td><td>{t.lastExchange ?? '—'}</td>
              <td>{#if t.flag}<Cue status="low" label="CHECK" /> {/if}{t.note}</td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
  </section>

  <section class="card" aria-labelledby="nw-bal-h">
    <h2 id="nw-bal-h">4. Bonding, bridging and linking</h2>
    <p class="hint">Bonding: close family and friends, who carry a family through the first days. Bridging: neighbors, friends and parish outside the family. Linking: emergency services, government, utilities, medical and relief groups, which matter most for the long recovery (Aldrich, 2012).</p>
    <dl class="bal">
      <div><dt>Bonding</dt><dd>{v.balance.bonding.length}{v.balance.bonding.length ? `: ${v.balance.bonding.join(', ')}` : ''}</dd></div>
      <div><dt>Bridging</dt><dd>{v.balance.bridging.length}{v.balance.bridging.length ? `: ${v.balance.bridging.join(', ')}` : ''}</dd></div>
      <div><dt>Linking</dt><dd>{v.balance.linking.length}{v.balance.linking.length ? `: ${v.balance.linking.join(', ')}` : ''}</dd></div>
      <div><dt>Outside-to-inside balance</dt><dd>{v.balance.eiIndex == null ? '—' : v.balance.eiIndex.toFixed(2)} <span class="hint">(−1 all close ties, +1 all outside ties)</span></dd></div>
    </dl>
    {#each v.balance.warnings as w (w)}<p><Cue status="low" label="NOTE" /> {w}</p>{/each}
  </section>

  <section class="card" aria-labelledby="nw-su-h">
    <h2 id="nw-su-h">5. Who takes charge</h2>
    {#if v.succession.order.length}<ol>{#each v.succession.order as n, i (n)}<li>{n}{i === 0 ? ' (in charge)' : ''}</li>{/each}</ol>{/if}
    {#if v.succession.warning}<p><Cue status="low" label="GAP" /> {v.succession.warning}</p>{/if}
    <button type="button" onclick={() => go('plans')}>Set the order on Emergency Plans</button>
  </section>

  <section class="card" aria-labelledby="nw-arc-h">
    <h2 id="nw-arc-h">6. The stages of an emergency</h2>
    <ol class="stages">
      {#each v.stages as s (s.key)}
        <li class:now={s.key === v.currentStage}><strong>{s.label}</strong>{s.key === v.currentStage ? ' (now)' : ''}: {s.what}</li>
      {/each}
    </ol>
    {#if v.arcs.length}
      <h3>Emergencies so far</h3>
      <ul class="arcs">
        {#each v.arcs as a, i (i)}
          <li>
            <strong>{a.title}</strong>, {a.startedOn}{a.endedOn ? ` to ${a.endedOn}` : ' (in progress)'}
            <div class="hint">{a.stages.map(([l, at]) => `${l} ${stamp(at)}`).join(' → ')}</div>
            {#if a.tiesHeld + a.tiesBroke + a.tiesNew > 0}<div>Ties: {a.tiesHeld} held, {a.tiesBroke} broke, {a.tiesNew} new.</div>{/if}
            {#if a.whatChanges}<div>What changes: {a.whatChanges}</div>{/if}
          </li>
        {/each}
      </ul>
    {:else}<p class="hint">No emergencies recorded yet. Emergency mode records each stage as you move through it.</p>{/if}
    <h3>Recovery trajectory</h3>
    {#if v.trajectory}
      <p>{v.trajectory.title}: {v.trajectory.summary}</p>
      <TrendChart trend={v.trajectory.trend} id="nw-traj" />
    {:else}
      <p class="hint">During an emergency, a snapshot is kept each day: how deep readiness drops and how fast it comes back is drawn here.</p>
    {/if}
  </section>

  <section class="card" aria-labelledby="nw-rt-h">
    <h2 id="nw-rt-h">7. Repair and response times</h2>
    <h3>Repairs</h3>
    {#if v.repairs.length === 0}<p class="hint">No repairs logged. Mark an item "Needs repair" from its Take window.</p>{:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Repairs per item: how many, open, mean time to repair, mean time between failures</caption>
        <thead><tr><th scope="col">Item</th><th scope="col" class="num">Repairs</th><th scope="col" class="num">Open</th><th scope="col" class="num">Mean time to repair</th><th scope="col" class="num">Mean time between failures</th></tr></thead>
        <tbody>
          {#each v.repairs as r (r.product)}<tr><th scope="row">{r.product}</th><td class="num">{r.repairs}</td><td class="num">{r.open}</td><td class="num">{days(r.meanDaysToFix)}</td><td class="num">{days(r.meanDaysBetween)}</td></tr>{/each}
        </tbody>
      </table></div>
    {/if}
    <h3>Drills</h3>
    {#if v.drills.length === 0}<p class="hint">No drills logged yet.</p>{:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Drill times: how many, first, last and best, and the trend</caption>
        <thead><tr><th scope="col">Drill</th><th scope="col" class="num">Times</th><th scope="col" class="num">First</th><th scope="col" class="num">Last</th><th scope="col" class="num">Best</th><th scope="col">Trend</th></tr></thead>
        <tbody>
          {#each v.drills as d (d.drill)}<tr><th scope="row">{d.drill}</th><td class="num">{d.times}</td><td class="num">{mins(d.firstMinutes)}</td><td class="num">{mins(d.lastMinutes)}</td><td class="num">{mins(d.bestMinutes)}</td><td>{d.trend}</td></tr>{/each}
        </tbody>
      </table></div>
    {/if}
  </section>
{/if}

<style>
  .findings {
    list-style: none;
    padding: 0;
  }
  .findings li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: baseline;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .kind {
    font-weight: 700;
    min-width: 6.5rem;
  }
  .bridges li {
    margin: 0.3rem 0;
  }
  .stress {
    margin-top: 0.75rem;
    padding: 0.6rem 0.9rem;
    border: 2px solid var(--accent);
    border-radius: 0.3rem;
  }
  .stress h3 {
    margin-top: 0;
  }
  .bal div {
    display: flex;
    flex-wrap: wrap;
    gap: 0 0.6rem;
    margin: 0.2rem 0;
  }
  .bal dt {
    font-weight: 700;
    min-width: min(12rem, 100%);
  }
  .bal dd {
    margin: 0;
  }
  .stages li {
    margin: 0.2rem 0;
  }
  .stages li.now {
    font-weight: 700;
  }
  .arcs {
    padding-left: 1.2rem;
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
  .okmsg {
    font-weight: 700;
  }
  @media (forced-colors: active) {
    .stress {
      border-color: CanvasText;
    }
  }
</style>
