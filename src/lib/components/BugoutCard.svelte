<!--
  Weight and bug-out for one item (docs/bugout-design.md, round 4; process map, flow D).
    - Weight of one container: solids weighed (oz, lb, g, kg), liquids measured
      (cups, quarts, gallons, mL, L) and converted to weight by their liquid
      (water unless named) or the item's own figure. The conversion shows as you
      type. Food fills its own weight from its label (serving size × servings).
    - Grab when leaving: the item stays where it is and goes on the grab list.
  Embedded (inside the item's one Edit form) it has no saves of its own: the form
  calls commit() when it saves.
-->
<script lang="ts">
  import { api, errorText, type LiquidDef, type Person, type ProductBugout } from '../api';
  import { G_PER_LB, ML_PER_GALLON, VOLUME_UNITS, WEIGHT_UNITS, fromGrams, fromMl, toGrams, toMl, volumeText, weightText, type VolumeUnit, type WeightUnit } from '../units';
  import { containerWord } from '../entry';

  let { productId, unit }: { productId: string; unit: string } = $props();

  let b = $state<ProductBugout | null>(null);
  let liquids = $state<LiquidDef[]>([]);
  let household = $state<Person[]>([]);
  let err = $state('');

  let form = $state('solid' as 'solid' | 'liquid');
  let amount = $state<number | null>(null);
  let wUnit = $state<WeightUnit>('lb');
  let vUnit = $state<VolumeUnit>('gal');
  let liquid = $state('water');
  let ownLbPerGal = $state<number | null>(null);
  let grab = $state(false);
  let grabberId = $state<string | null>(null);

  async function load() {
    try {
      const [pb, v, h] = await Promise.all([api.productBugout(productId), api.bugoutView(), api.household()]);
      b = pb;
      liquids = v.liquids;
      household = h;
      const w = pb.weight;
      if (w.volumeMl != null) {
        form = 'liquid';
        amount = Number(fromMl(w.volumeMl, vUnit).toFixed(3));
        liquid = w.liquid ?? 'water';
        ownLbPerGal = w.densityGMl != null ? Number(((w.densityGMl * ML_PER_GALLON) / G_PER_LB).toFixed(2)) : null;
      } else if (w.weightG != null) {
        form = 'solid';
        amount = Number(fromGrams(w.weightG, wUnit).toFixed(3));
      }
      grab = pb.grab.grab;
      grabberId = pb.grab.grabberId;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const each = $derived(containerWord(unit));
  const n = $derived(amount == null || (amount as unknown) === '' ? null : Number(amount));
  /** What one container weighs, as typed, before saving (shown live). */
  const live = $derived.by(() => {
    if (n == null || !(n >= 0)) return null;
    if (form === 'solid') return toGrams(n, wUnit);
    const own = ownLbPerGal ? (ownLbPerGal * G_PER_LB) / ML_PER_GALLON : null;
    return toMl(n, vUnit) * (own ?? liquids.find((l) => l.key === liquid)?.gPerMl ?? 1);
  });

  /** Save the weight and the grab mark, if they changed. Called by the item's Edit form. */
  export async function commit(): Promise<void> {
    if (!b) return;
    const weight = {
      weightG: form === 'solid' && n != null ? toGrams(n, wUnit) : null,
      volumeMl: form === 'liquid' && n != null ? toMl(n, vUnit) : null,
      liquid: form === 'liquid' ? liquid : null,
      densityGMl: form === 'liquid' && ownLbPerGal ? (ownLbPerGal * G_PER_LB) / ML_PER_GALLON : null,
    };
    const same = (a: number | null, c: number | null) => (a == null && c == null) || (a != null && c != null && Math.abs(a - c) < 1e-6);
    const w = b.weight;
    if (!same(weight.weightG, w.weightG) || !same(weight.volumeMl, w.volumeMl) || (weight.liquid ?? null) !== (w.liquid ?? null) || !same(weight.densityGMl, w.densityGMl)) {
      await api.setProductWeight(productId, weight);
    }
    if (grab !== b.grab.grab || (grab && grabberId !== b.grab.grabberId)) {
      await api.setGrab(productId, { grab, tier: grab ? b.grab.tier : null, grabberId: grab ? grabberId : null });
    }
  }
</script>

<section class="embedded" aria-labelledby="bo-h">
  <h4 id="bo-h">Weight and bug-out</h4>
  {#if b}
    {#if b.fromLabel && n == null}
      <p>Each {each} weighs <strong>{weightText(b.unitWeightG)}</strong>, from its label (serving size × servings). Enter a weight only to override it.</p>
    {/if}
    <fieldset class="kind">
      <legend>Weigh it, or measure it?</legend>
      <label><input type="radio" name="bo-form" value="solid" bind:group={form} /> A solid: weigh it</label>
      <label><input type="radio" name="bo-form" value="liquid" bind:group={form} /> A liquid: measure it</label>
    </fieldset>
    <div class="row line">
      <div class="field">
        <label for="bo-amt">{form === 'solid' ? `Weight of one ${each}` : `Volume of one ${each}`}</label>
        <input id="bo-amt" type="number" min="0" step="any" bind:value={amount} aria-describedby="bo-live" />
      </div>
      {#if form === 'solid'}
        <div class="field"><label for="bo-wu">Unit</label><select id="bo-wu" bind:value={wUnit}>{#each WEIGHT_UNITS as [k, l] (k)}<option value={k}>{l}</option>{/each}</select></div>
      {:else}
        <div class="field"><label for="bo-vu">Unit</label><select id="bo-vu" bind:value={vUnit}>{#each VOLUME_UNITS as [k, l] (k)}<option value={k}>{l}</option>{/each}</select></div>
        <div class="field"><label for="bo-liq">Liquid</label><select id="bo-liq" bind:value={liquid}>{#each liquids as l (l.key)}<option value={l.key}>{l.name}</option>{/each}</select></div>
        <div class="field">
          <label for="bo-own">Its own weight, lb per gallon (optional)</label>
          <input id="bo-own" type="number" min="0" step="any" bind:value={ownLbPerGal} aria-describedby="bo-own-h" />
          <span class="hint" id="bo-own-h">For liquids heavier or lighter than water. Water is 8.34.</span>
        </div>
      {/if}
    </div>
    <p class="live" id="bo-live" aria-live="polite">
      {#if live != null}= <strong>{weightText(live)}</strong> each{#if form === 'liquid' && n != null} ({volumeText(toMl(n, vUnit))}){/if}{:else if !b.fromLabel}No weight yet.{/if}
    </p>

    <fieldset class="kind">
      <legend>Bug-out</legend>
      <label class="check"><input type="checkbox" bind:checked={grab} /> Grab when leaving (it stays where it is until then)</label>
      {#if grab}
        <div class="field">
          <label for="bo-who">Who grabs it</label>
          <select id="bo-who" bind:value={grabberId}>
            <option value={null}>Not chosen</option>
            {#each household as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
          </select>
        </div>
      {/if}
      <p class="hint">Packed in a kit: {b.packed.length ? `${b.packed.map(([k, q]) => `${q} in ${k}`).join('; ')}.` : 'none.'} Kits are packed from <strong>Kits</strong>.</p>
    </fieldset>
  {/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

<style>
  .kind {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 0.9rem 0.6rem;
    margin: 0.5rem 0;
  }
  .kind legend {
    font-weight: 700;
  }
  .kind > label {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
    margin-right: 1.25rem;
    min-height: 2.5rem;
  }
  .line {
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .live {
    min-height: 1.5rem;
  }
</style>
