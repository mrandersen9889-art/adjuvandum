<!--
  Hazard triggers (batch H, P2; complexity/mod.rs): for each local hazard, what
  to watch, the line at which the household acts, what it does before the hazard
  reaches it, and optionally the plan it opens. Starters come with "what to watch"
  filled in; the line and the action are the household's own. A trigger tied to a
  plan is shown beside that plan in Emergency mode, and in the Tipping points report.
-->
<script lang="ts">
  import { api, errorText, type HazardTrigger, type Plan, type TriggerInput } from '../api';
  import { announce } from '../stores/announce.svelte';
  import Cue from './Cue.svelte';

  let { plans }: { plans: Plan[] } = $props();
  let list = $state<HazardTrigger[]>([]);
  let err = $state('');
  async function load() {
    try {
      list = await api.hazardTriggers();
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  let editing = $state<string | null>(null);
  let form = $state<TriggerInput>({ hazard: '', watch: null, line: null, action: null, planId: null });
  function open(t: HazardTrigger | null) {
    err = '';
    editing = t ? t.id : 'new';
    form = t ? { hazard: t.hazard, watch: t.watch, line: t.line, action: t.action, planId: t.planId } : { hazard: '', watch: null, line: null, action: null, planId: null };
    queueMicrotask(() => document.getElementById(t ? 'tg-line' : 'tg-hazard')?.focus());
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    try {
      const blank = (s: string | null) => (s && s.trim() ? s : null);
      await api.saveHazardTrigger(editing === 'new' ? null : editing, { ...form, watch: blank(form.watch), line: blank(form.line), action: blank(form.action) });
      announce(`Trigger saved: ${form.hazard}.`);
      editing = null;
      await load();
    } catch (x) {
      err = errorText(x);
    }
  }
  async function remove(t: HazardTrigger) {
    await api.deleteHazardTrigger(t.id);
    announce(`Trigger removed: ${t.hazard}.`);
    if (editing === t.id) editing = null;
    await load();
  }
</script>

<section class="card" aria-labelledby="tg-h">
  <h2 id="tg-h">Triggers: when to act before it hits</h2>
  <p class="hint">
    For each hazard near home: what to watch, the line at which you act, and what you do before it reaches you. Decided
    calmly now, so no one has to judge it under pressure. Set the line and the action for each one that applies.
  </p>
  <ul class="items">
    {#each list as t (t.id)}
      <li>
        <div class="head">
          <strong>{t.hazard}</strong>
          {#if t.set}<Cue status="ok" label="SET" />{:else}<Cue status="low" label="LINE NOT SET" />{/if}
          {#if t.plan}<span class="hint">· opens the {t.plan} plan</span>{/if}
        </div>
        <dl class="facts">
          <dt>Watch</dt><dd>{t.watch ?? '—'}</dd>
          <dt>The line</dt><dd>{t.line ?? '—'}</dd>
          <dt>Before it hits</dt><dd>{t.action ?? '—'}</dd>
        </dl>
        <div class="row">
          <button type="button" aria-label={`Edit trigger: ${t.hazard}`} onclick={() => open(t)}>Edit</button>
          <button type="button" aria-label={`Remove trigger: ${t.hazard}`} onclick={() => remove(t)}>Remove</button>
        </div>
        {#if editing === t.id}{@render editor()}{/if}
      </li>
    {/each}
  </ul>
  {#if editing === 'new'}{@render editor()}{:else}<button type="button" onclick={() => open(null)}>Add a trigger</button>{/if}
  {#if err && editing === null}<p class="error" role="alert">{err}</p>{/if}
</section>

{#snippet editor()}
  <form class="sub" onsubmit={save} aria-label={editing === 'new' ? 'A new trigger' : `Edit trigger: ${form.hazard}`}>
    <div class="grid">
      <div class="field"><label for="tg-hazard">Hazard</label><input id="tg-hazard" type="text" bind:value={form.hazard} placeholder="Ice storm" /></div>
      <div class="field"><label for="tg-watch">What to watch</label><input id="tg-watch" type="text" bind:value={form.watch} placeholder="A gauge, a forecast figure, an alert" /></div>
      <div class="field"><label for="tg-line">The line</label><input id="tg-line" type="text" bind:value={form.line} placeholder="The reading at which we act" /></div>
      <div class="field"><label for="tg-action">What we do before it hits</label><input id="tg-action" type="text" bind:value={form.action} /></div>
      <div class="field">
        <label for="tg-plan">Plan it opens</label>
        <select id="tg-plan" bind:value={form.planId}>
          <option value={null}>None</option>
          {#each plans as p (p.id)}<option value={p.id}>{p.title}</option>{/each}
        </select>
      </div>
    </div>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    <div class="row"><button type="submit" class="primary">Save the trigger</button><button type="button" onclick={() => (editing = null)}>Cancel</button></div>
  </form>
{/snippet}

<style>
  .facts {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.2rem 1rem;
    margin: 0.3rem 0;
  }
  .facts dt {
    font-weight: 700;
  }
  .facts dd {
    margin: 0;
  }
</style>
