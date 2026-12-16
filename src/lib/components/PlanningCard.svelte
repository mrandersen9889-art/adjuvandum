<!--
  The planning numbers readiness depends on, shown on every product rather
  than tucked inside Edit details: is it critical, how fast is it used, and
  (for non-food items) how many units sit in each container.

  Use per week is counted in the inner unit when one is set (14 pills a week,
  not 0.23 bottles), so it reads the way a label or a habit does. The backend
  converts to containers for days, reorder points and stock targets.

  `focus` lets the dashboard open a product with the right field ready.
-->
<script lang="ts">
  import { api, errorText, type ProductDetail, type ProductFocus } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { untrack } from 'svelte';
  import { containerWord, fmt, plural } from '../entry';
  import { PRINCIPLE, numOrNull } from '../planning';

  type Live = { perWeek: number | null; perPack: number | null; critical: boolean; hold: number | null; container: string };
  /**
   * embedded: shown inside the one Edit form, with no save of its own; the form calls changes().
   * live: what is typed here now, for the "When to buy more" sentence below it.
   */
  let { d, focus = null, onsaved = () => {}, embedded = false, live = $bindable(null) }: { d: ProductDetail; focus?: ProductFocus | null; onsaved?: () => void; embedded?: boolean; live?: Live | null } = $props();

  /** Food counts by servings (Nutrition), so inner units are for everything else. */
  const isFood = $derived(d.fields.some((f) => f.key === 'calories'));
  const strNum = (v: unknown) => (v === null || v === undefined || v === '' ? '' : String(v));

  // The form starts from the saved values; ProductView re-creates this card
  // after each save, so a fresh start picks up what was saved.
  const start = () => ({
    critical: d.critical,
    rate: strNum(d.burnRateEstimate),
    perPack: strNum(d.attributes.units_per_package),
    unitName: strNum(d.attributes.unit_name),
    hold: strNum(d.redundancyTarget),
  });
  const init = start();
  let critical = $state(init.critical);
  let rate = $state(init.rate);
  let perPack = $state(init.perPack);
  let unitName = $state(init.unitName);
  let hold = $state(init.hold);
  let err = $state('');
  let saved = $state('');

  /** The container's name, editable here (it is the product's unit). */
  let unit = $state(untrack(() => (containerWord(d.unit) === 'container' ? '' : (d.unit ?? ''))));
  const container = $derived(containerWord(unit));
  const inner = $derived(Number(perPack) > 0 ? unitName.trim() || 'unit' : null);
  /** What "use per week" is counted in. */
  const rateUnit = $derived(inner ?? container);
  const cap = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
  const dirty = $derived(
    (unit.trim() || null) !== (containerWord(d.unit) === 'container' ? null : d.unit) ||
    critical !== d.critical ||
      strNum(rate) !== strNum(d.burnRateEstimate) ||
      strNum(perPack) !== strNum(d.attributes.units_per_package) ||
      unitName !== strNum(d.attributes.unit_name) ||
      strNum(hold) !== strNum(d.redundancyTarget),
  );

  $effect(() => {
    live = { perWeek: numOrNull(rate), perPack: isFood ? null : numOrNull(perPack), critical, hold: numOrNull(hold), container };
  });

  $effect(() => {
    if (!focus) return;
    const el = document.getElementById(focus === 'critical' ? 'pc-critical' : 'pc-rate');
    queueMicrotask(() => {
      el?.scrollIntoView({ block: 'center' });
      el?.focus();
    });
  });

  /**
   * The planning values as changes to the product (for the one Edit form): the fields to
   * set, and the packaging attributes to merge. An error message if a number is wrong.
   */
  export function changes(): { error: string } | { fields: { unit: string | null; critical: boolean; burnRateEstimate: number | null; redundancyTarget: number | null }; attrs: (a: Record<string, unknown>) => Record<string, unknown> } {
    const n = (v: unknown) => (strNum(v).trim() === '' ? null : Number(v));
    for (const [v, what] of [[rate, 'Use per week'], [perPack, 'How many in each container'], [hold, 'Minimum to keep']] as const) {
      const x = n(v);
      if (x !== null && !(Number.isFinite(x) && x >= 0)) return { error: `${what} must be a number, zero or more.` };
    }
    return {
      fields: { unit: isFood ? d.unit : unit.trim() || d.unit, critical, burnRateEstimate: n(rate), redundancyTarget: n(hold) },
      attrs: (a) => {
        const out = { ...a };
        if (!isFood) {
          if (n(perPack)) out.units_per_package = n(perPack);
          else delete out.units_per_package;
          if (unitName.trim()) out.unit_name = unitName.trim();
          else delete out.unit_name;
        }
        return out;
      },
    };
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    saved = '';
    const n = (v: unknown) => (strNum(v).trim() === '' ? null : Number(v));
    for (const [v, what] of [[rate, 'Use per week'], [perPack, 'How many in each container'], [hold, 'Minimum to keep']] as const) {
      const x = n(v);
      if (x !== null && !(Number.isFinite(x) && x >= 0)) {
        err = `${what} must be a number, zero or more.`;
        return;
      }
    }
    const attributes: Record<string, unknown> = { ...d.attributes };
    if (!isFood) {
      if (n(perPack)) attributes.units_per_package = n(perPack);
      else delete attributes.units_per_package;
      if (unitName.trim()) attributes.unit_name = unitName.trim();
      else delete attributes.unit_name;
    }
    try {
      await api.updateProduct(d.id, {
        catalogItemId: d.catalogItemId, name: d.name, brand: d.brand, categoryId: d.categoryId, subcategoryId: d.subcategoryId,
        unit: isFood ? d.unit : unit.trim() || d.unit,
        condition: d.condition, notes: d.notes, minOnHand: d.minOnHand, burnRateEstimate: n(rate), leadTimeDays: d.leadTimeDays,
        renewable: d.renewable, critical, redundancyTarget: n(hold), safetyStock: d.safetyStock, usesCount: d.usesCount,
        planTag: d.planTag, heldFor: d.heldFor, incomplete: d.incomplete, attributes,
      });
      saved = 'Planning saved.';
      announce(saved);
      onsaved();
    } catch (x) {
      err = errorText(x);
    }
  }
</script>

{#snippet fields()}
  <p class="hint">Readiness counts days only for <strong>critical</strong> items with a <strong>use per week</strong>.</p>

  {#if !isFood}
    <fieldset>
      <legend>How it's packaged</legend>
      <div class="grid">
        <div class="field">
          <label for="pc-container">Container</label>
          <input id="pc-container" type="text" bind:value={unit} placeholder="bottle, box, pack…" aria-describedby="pc-container-h" />
          <span class="hint" id="pc-container-h">What you buy and store: a bottle, a box, a pack.</span>
        </div>
        <div class="field">
          <label for="pc-unit">What's inside, one at a time</label>
          <input id="pc-unit" type="text" bind:value={unitName} placeholder="pill, tablet, AA cell…" aria-describedby="pc-unit-h" />
          <span class="hint" id="pc-unit-h">What you actually use: a pill, a tablet, a cell.</span>
        </div>
        <div class="field">
          <label for="pc-pack">How many in each {container}</label>
          <input id="pc-pack" type="number" min="0" step="any" bind:value={perPack} aria-describedby="pc-pack-h" />
          <span class="hint" id="pc-pack-h">For example, 60 pills in a bottle. Leave blank to count whole {plural(container)}.</span>
        </div>
      </div>
    </fieldset>
  {/if}

  <!-- The three plain questions, in the same words and order as Create new entry (author, 2026-12-05). -->
  <div class="field">
    <div class="label-row">
      <label class="check">
        <input id="pc-critical" type="checkbox" bind:checked={critical} aria-describedby="pc-critical-h pc-critical-tag" /> Is this critical?
      </label>
      <span class="tag" id="pc-critical-tag">{PRINCIPLE.critical}</span>
    </div>
    <span class="hint" id="pc-critical-h">Something its lifeline can't do without. Critical items are counted in days, and want a spare kept in a second place.</span>
  </div>
  <div class="field">
    <div class="label-row">
      <label for="pc-rate">How much do you use in a week? ({plural(rateUnit)})</label>
      <span class="tag" id="pc-rate-tag">{PRINCIPLE.rate}</span>
    </div>
    <input id="pc-rate" type="number" min="0" step="any" bind:value={rate} aria-describedby="pc-rate-h pc-rate-tag" />
    <span class="hint" id="pc-rate-h">
      Your best estimate{inner ? `, counted in ${plural(inner)}` : ''}. This sets the days of coverage. Once 2 weeks of “Used” are recorded, the measured rate takes over.
    </span>
    {#if d.flow.burnRate !== null && d.flow.burnRateActual !== null}
      <p class="hint">Measured use: {fmt(d.flow.burnRateActual, 2)} {plural(d.flow.unitName ?? (d.flow.unitsPerPackage ? 'unit' : container))} a week.</p>
    {/if}
  </div>
  <div class="field">
    <div class="label-row">
      <label for="pc-hold">How many {plural(container)} do you want to keep?</label>
      <span class="tag" id="pc-hold-tag">{PRINCIPLE.hold}</span>
    </div>
    <input id="pc-hold" type="number" min="1" step="1" bind:value={hold} aria-describedby="pc-hold-h pc-hold-tag" />
    <span class="hint" id="pc-hold-h">
      Not about days: the fewest whole {plural(container)} you never want to drop below. Below it, the item is flagged “No spare.” Blank means 2 (one in use plus a spare) for critical items.
    </span>
  </div>
{/snippet}

{#if embedded}
  <section class="embedded" aria-labelledby="pc-h">
    <h4 id="pc-h">Planning</h4>
    {@render fields()}
  </section>
{:else}
<form class="card" onsubmit={save} aria-labelledby="pc-h">
  <h3 id="pc-h">Planning</h3>
  {@render fields()}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if saved && !dirty}<p class="success" role="status">{saved}</p>{/if}
  <button type="submit" class:primary={dirty}>Save planning</button>
</form>
{/if}

<style>
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 1rem 0.25rem;
    margin: 0 0 0.75rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .field {
    margin-bottom: 0.75rem;
  }
  .label-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.6rem;
  }
  /* The principle a field serves (same look as PlanningFields). */
  .tag {
    font-size: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 0.8rem;
    padding: 0 0.5rem;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .field {
    max-width: 40rem;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
    font-weight: 700;
  }
</style>
