<!--
  The planning fields every product carries, as plain questions in order of need
  (author, 2026-12-05): is it critical, how much is used in a week, how many to
  keep; then folded "When to buy more" with a live sentence, and folded "About
  this item". The principle each field serves (spec: "Principles review") is a
  small tag beside it. All are optional. Nothing stored changed.

  `core` = false leaves out the three questions: on an existing product they are
  in the Planning card above (PlanningCard), which passes its live values in
  `live` so the sentence follows what is typed there.
-->
<script lang="ts">
  import type { ProductInput } from '../api';
  import { containerWord, plural } from '../entry';
  import { PRINCIPLE, numOrNull, reorderSentence, type ReorderInputs } from '../planning';

  let {
    p = $bindable(),
    idPrefix = 'plan',
    core = true,
    live = null,
    measured = null,
  }: {
    p: ProductInput;
    idPrefix?: string;
    core?: boolean;
    /** From the product page's Planning card: what is typed there now. */
    live?: (Pick<ReorderInputs, 'perWeek' | 'perPack' | 'critical' | 'hold'> & { container: string }) | null;
    /** Measured use per week, which takes over from the estimate. */
    measured?: number | null;
  } = $props();

  const num = (v: string) => (v === '' ? null : Number(v));
  const id = (k: string) => `${idPrefix}-${k}`;
  const container = $derived(live?.container ?? containerWord(p.unit));

  const sentence = $derived(
    reorderSentence(
      {
        perWeek: measured ?? live?.perWeek ?? numOrNull(p.burnRateEstimate),
        perPack: live?.perPack ?? null,
        leadDays: numOrNull(p.leadTimeDays),
        safety: numOrNull(p.safetyStock),
        minOnHand: numOrNull(p.minOnHand),
        critical: live?.critical ?? p.critical ?? false,
        hold: live ? live.hold : numOrNull(p.redundancyTarget),
      },
      container,
    ),
  );
</script>

{#snippet tag(k: string)}
  <span class="tag" id={id(`${k}-tag`)}>{PRINCIPLE[k]}</span>
{/snippet}

<div class="planning">
  {#if core}
    <fieldset class="questions">
      <legend>Planning (all optional)</legend>
      <div class="field">
        <div class="label-row">
          <label class="check"><input id={id('crit')} type="checkbox" checked={p.critical ?? false} onchange={(e) => (p.critical = e.currentTarget.checked)}
            aria-describedby={`${id('crit-h')} ${id('critical-tag')}`} /> Is this critical?</label>
          {@render tag('critical')}
        </div>
        <span class="hint" id={id('crit-h')}>Something the household can't do without. Critical items are counted in days, and want a spare kept in a second place.</span>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('burn')}>How much do you use in a week? ({plural(container)})</label>
          {@render tag('rate')}
        </div>
        <input id={id('burn')} type="number" min="0" step="any" value={p.burnRateEstimate ?? ''} oninput={(e) => (p.burnRateEstimate = num(e.currentTarget.value))}
          aria-describedby={`${id('burn-h')} ${id('rate-tag')}`} />
        <span class="hint" id={id('burn-h')}>Your best estimate; once 2 weeks of use are recorded, the measured rate takes over. Counting pills or cells? Set what's inside on the product page afterward.</span>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('redund')}>How many {plural(container)} do you want to keep?</label>
          {@render tag('hold')}
        </div>
        <input id={id('redund')} type="number" min="1" step="1" value={p.redundancyTarget ?? ''} oninput={(e) => (p.redundancyTarget = num(e.currentTarget.value))}
          aria-describedby={`${id('redund-h')} ${id('hold-tag')}`} />
        <span class="hint" id={id('redund-h')}>The fewest you never want to drop below. Blank means 2 (one in use plus a spare) for a critical item.</span>
      </div>
    </fieldset>
  {/if}

  <details class="fold">
    <summary>When to buy more</summary>
    <p class="live" id={id('when')} role="status">{sentence}</p>
    <div class="grid">
      <div class="field">
        <div class="label-row">
          <label for={id('lead')}>How many days to get more?</label>
          {@render tag('lead')}
        </div>
        <input id={id('lead')} type="number" min="0" step="any" value={p.leadTimeDays ?? ''} oninput={(e) => (p.leadTimeDays = num(e.currentTarget.value))}
          aria-describedby={`${id('lead-h')} ${id('lead-tag')}`} />
        <span class="hint" id={id('lead-h')}>Lead time: from deciding to buy (or plant, or learn) to having it.</span>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('safety')}>How many extra as a margin?</label>
          {@render tag('safety')}
        </div>
        <input id={id('safety')} type="number" min="0" step="any" value={p.safetyStock ?? ''} oninput={(e) => (p.safetyStock = num(e.currentTarget.value))}
          aria-describedby={`${id('safety-h')} ${id('safety-tag')}`} />
        <span class="hint" id={id('safety-h')}>Safety stock: kept beyond what you expect to use while waiting for more.</span>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('min')}>Never fewer than</label>
          {@render tag('min')}
        </div>
        <input id={id('min')} type="number" min="0" step="any" value={p.minOnHand ?? ''} oninput={(e) => (p.minOnHand = num(e.currentTarget.value))}
          aria-describedby={`${id('min-h')} ${id('min-tag')}`} />
        <span class="hint" id={id('min-h')}>Minimum on hand, optional: the point to buy more never goes below it.</span>
      </div>
    </div>
  </details>

  <details class="fold">
    <summary>About this item</summary>
    <div class="grid">
      <div class="field">
        <div class="label-row">
          <label for={id('renew')}>Can it be renewed?</label>
          {@render tag('renew')}
        </div>
        <select id={id('renew')} value={p.renewable ?? 'unknown'} onchange={(e) => (p.renewable = e.currentTarget.value as ProductInput['renewable'])}
          aria-describedby={id('renew-tag')}>
          <option value="unknown">Not set</option>
          <option value="renewable">Renewable (garden, seed, well, skill)</option>
          <option value="non_renewable">Non-renewable (fuel, most medicine)</option>
        </select>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('uses')}>How many different uses?</label>
          {@render tag('uses')}
        </div>
        <input id={id('uses')} type="number" min="1" step="1" value={p.usesCount ?? ''} oninput={(e) => (p.usesCount = num(e.currentTarget.value))}
          aria-describedby={`${id('uses-h')} ${id('uses-tag')}`} />
        <span class="hint" id={id('uses-h')}>Versatile items rank higher for the same cost.</span>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('tag')}>Staple or experiment?</label>
          {@render tag('tag')}
        </div>
        <select id={id('tag')} value={p.planTag ?? ''} onchange={(e) => (p.planTag = (e.currentTarget.value || null) as ProductInput['planTag'])}
          aria-describedby={id('tag-tag')}>
          <option value="">Not set</option>
          <option value="staple">Staple (proven)</option>
          <option value="experiment">Experiment (small, affordable to lose)</option>
        </select>
      </div>
      <div class="field">
        <div class="label-row">
          <label for={id('held')}>Who is it held for?</label>
          {@render tag('held')}
        </div>
        <select id={id('held')} value={p.heldFor ?? 'household'} onchange={(e) => (p.heldFor = e.currentTarget.value as ProductInput['heldFor'])}
          aria-describedby={id('held-tag')}>
          <option value="household">The household</option>
          <option value="giving_reserve">Giving reserve</option>
          <option value="lendable">Lendable to neighbors</option>
        </select>
      </div>
    </div>
  </details>
</div>

<style>
  .planning {
    margin: 0 0 1rem;
  }
  fieldset.questions {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 1rem 0.25rem;
    margin: 0 0 0.75rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .fold {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 0.75rem;
  }
  .fold summary {
    font-weight: 700;
    cursor: pointer;
  }
  .live {
    font-weight: 700;
    margin: 0.5rem 0 0.75rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .field {
    margin-bottom: 0.75rem;
    max-width: 40rem;
  }
  .label-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.6rem;
  }
  /* The principle a field serves: small, beside its label, never the only cue. */
  .tag {
    font-size: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 0.8rem;
    padding: 0 0.5rem;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
    font-weight: 700;
  }
</style>
