<!--
  The fuel planner for one fuel (author, 2026-12-08): what you have, what burns it, the result against the days
  planned for, and what to do. The arithmetic is in src/lib/fuelPlanner.ts; the one-sentence answer stays as the
  summary at the top. Hours tried here are not saved.
-->
<script lang="ts">
  import type { FuelLine, StovesView } from '../api';
  import { planFuel, sayAmount as say } from '../fuelPlanner';

  /** summary: false where the one-line answer already shows above it (Fuel & Heating, 2026-12-11). */
  let { line, v, summary = true }: { line: FuelLine; v: StovesView; summary?: boolean } = $props();

  const USE: Record<string, string> = { cook: 'Cooking', heat: 'Heating', light: 'Lighting' };
  let tried = $state<Record<string, number | null>>({});
  const plan = $derived(planFuel(line, v.fuel, v.stoves, v.devices, v.planDays, tried));
  const id = $derived(`fp-${line.fuelType.replace(/\W+/g, '-')}`);
  const pct = $derived(plan.days == null ? 0 : Math.min(100, Math.round((plan.days / Math.max(plan.planDays, 1)) * 100)));
</script>

<div class="planner" role="group" aria-labelledby={`${id}-h`}>
  <h3 id={`${id}-h`}>{line.fuelType}</h3>
  {#if summary && line.answer}<p class="summary">{line.answer}</p>{/if}

  <h4>1. What you have</h4>
  {#if plan.have.length}
    <ul class="plain">
      {#each plan.have as c (c.name)}
        <li>{say(c.containers)} × {c.name}{#if c.each != null}, {say(c.each)} {c.unit} each{/if}</li>
      {/each}
    </ul>
    {#if line.reserve > 0}
      <p>In all: {say(plan.stock + line.reserve)} {plan.unit}. Kept for leaving:</p>
      <ul class="plain">{#each line.kept as k (k)}<li>{k}</li>{/each}</ul>
      <p>Left for everyday use: <strong>{say(plan.stock)} {plan.unit}</strong>{#if line.noSize.length} <span class="hint">(not counted, no size entered: {line.noSize.join(', ')})</span>{/if}</p>
    {:else}
      <p>In all: <strong>{say(plan.stock)} {plan.unit}</strong>{#if line.noSize.length} <span class="hint">(not counted, no size entered: {line.noSize.join(', ')})</span>{/if}</p>
    {/if}
  {:else}
    <p>None on hand. Add it under Create new entry › Utilities › Fuel, with the fuel in each container.</p>
  {/if}

  <h4>2. What burns it</h4>
  {#if plan.rows.length}
    <table>
      <caption class="sr-only">{line.fuelType}: what burns it, and how much a day</caption>
      <thead><tr><th scope="col">Burner</th><th scope="col">Used for</th><th scope="col">Hours a day</th><th scope="col">A day</th><th scope="col">Share</th></tr></thead>
      <tbody>
        {#each plan.rows as r (r.burner)}
          <tr>
            <td>{r.burner}{#if r.setting} <span class="hint">({r.setting})</span>{/if}</td>
            <td>{USE[r.purpose]}</td>
            <td>
              {#if r.purpose === 'cook'}<span class="hint">2 cooked meals</span>
              {:else if r.hours != null && r.perHour != null}
                <input type="number" min="0" max="24" step="0.5" class="hours" aria-label={`Hours a day for ${r.burner} (try other hours)`}
                  value={r.tried} oninput={(e) => { const x = (e.currentTarget as HTMLInputElement).valueAsNumber; tried[r.burner] = Number.isFinite(x) ? x : null; }} />
              {:else}<span class="hint">not entered</span>{/if}
            </td>
            <td>{#if r.perDay != null}{say(r.perDay)} {plan.unit}{#if !r.counted} <span class="hint">(not added: one stove cooks at a time)</span>{/if}{:else}<span class="hint">{r.why}</span>{/if}</td>
            <td>{r.counted && r.perDay != null ? `${Math.round(r.share * 100)}%` : ''}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if plan.trying}
      <p class="hint" role="status">
        Trying other hours: nothing is saved. To keep them, change the hours on the heater or light (its product page, or Burners).
        <button type="button" class="linkish" onclick={() => (tried = {})}>Back to the hours entered</button>
      </p>
    {/if}
  {:else}
    <p>{line.also.length || line.reserve > 0 ? 'No stove, heater or light burns it.' : 'Nothing burns it yet: add the stove, heater or light that does, below.'}</p>
  {/if}

  {#if line.also.length}
    <p>Also uses {line.fuelType.toLowerCase()}:</p>
    <ul class="plain">{#each line.also as a (a)}<li>{a}</li>{/each}</ul>
  {/if}

  <h4>3. The result</h4>
  {#if plan.days != null}
    <p>
      Everything together takes <strong>{say(plan.perDay)} {plan.unit} a day</strong>, so the fuel lasts <strong>about {say(plan.days)} days</strong>.
      You plan for {plan.planDays} days: {plan.days >= plan.planDays ? `${say(plan.days - plan.planDays)} days to spare.` : `${say(plan.planDays - plan.days)} days short.`}
    </p>
    <div class="bar" aria-hidden="true"><span class:short={plan.days < plan.planDays} style={`width: ${pct}%`}></span></div>
  {:else}
    <p class="hint">No days yet: see what is missing above.</p>
  {/if}

  <h4>4. What to do</h4>
  {#if plan.days == null}
    <p>Fill in what step 2 asks for, then come back.</p>
  {:else if plan.days >= plan.planDays}
    <p>Nothing: this fuel covers the {plan.planDays} days you plan for.</p>
  {:else}
    <p>Any one of these:</p>
    <ul>
      {#each plan.steps as s (s.text)}
        <li>{s.text}: lasts about {say(s.days)} days{s.reaches ? ', enough' : ', still short'}.</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .planner {
    border-top: 1px solid var(--divider);
    padding-top: 0.5rem;
    margin-top: 0.75rem;
  }
  .summary {
    font-weight: 600;
  }
  h4 {
    margin: 0.75rem 0 0.25rem;
  }
  input.hours {
    width: 5em;
  }
  .bar {
    height: 0.75rem;
    border: 1px solid currentColor;
    border-radius: 0.25rem;
    max-width: 24rem;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--ok);
  }
  .bar span.short {
    background: var(--danger);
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
</style>
