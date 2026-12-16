<!--
  The Take and Add windows (process map, flows B and C; user decisions
  2026-11-20). Opened from an Inventory row or the item's page:
    Take: how many, why, when, from which place (default: where it was added; the
          earliest-expiring lot there first) → Record or Cancel. Why, for food: Snack (logged
          on Meals for the person), Fed to pets, Spoiled, Past its date, Lost, Stolen, Count
          correction; for anything else: Used, Spoiled, Past its date, Broken, Lost, Stolen,
          Count correction, or Needs repair. Giving goes through Giving (Give it ›), meals
          through Meals, trades through the Table (agreed 2026-12-10; audit E1, E2).
    Add:  how many, dates, where → Record or Cancel.
  A modal: focus moves in on open, Tab stays inside, Escape cancels, and focus
  returns to the button that opened it.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, errorText, today, type Category, type Gates, type LocationRow, type ProductDetail } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { openGiving, openMeals } from '../stores/nav.svelte';
  import { newAck, stockProblems } from '../safety';
  import { newLot, lotProblems, lotInput, splitsInput, fmt, plural, containerWord } from '../entry';
  import LotFields from './LotFields.svelte';
  import SafetyGates from './SafetyGates.svelte';

  let {
    productId,
    mode,
    categories,
    locations,
    onclose,
  }: { productId: string; mode: 'take' | 'add'; categories: Category[]; locations: LocationRow[]; onclose: (changed: boolean, message?: string) => void } = $props();

  let d = $state<ProductDetail | null>(null);
  let err = $state('');
  let errs = $state<string[]>([]);
  let box: HTMLDivElement | undefined = $state();
  const opener = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;

  onMount(() => {
    api.productDetail(productId)
      .then(async (x) => {
        d = x;
        if (mode === 'add') gates = await api.safetyGates({ productId }).catch(() => null);
        await tick();
        box?.querySelector<HTMLElement>('input, select')?.focus();
      })
      .catch((e) => (err = errorText(e)));
  });

  function close(changed: boolean, message?: string) {
    onclose(changed, message);
    queueMicrotask(() => opener?.focus());
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      close(false);
    } else if (e.key === 'Tab' && box) {
      const f = [...box.querySelectorAll<HTMLElement>('button, input, select, textarea')].filter((x) => !x.hasAttribute('disabled'));
      if (!f.length) return;
      const first = f[0];
      const last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  const name = $derived(d ? `${d.brand ? `${d.brand} ` : ''}${d.name}` : '');
  const code = $derived(categories.find((c) => c.id === d?.categoryId)?.code ?? 0);
  /** Food, water and medicine can't be repaired. */
  const repairable = $derived(code !== 1 && code !== 2);
  const containers = $derived(plural(containerWord(d?.unit)));

  // ----- take (agreed 2026-12-10, audit E1 and E2, 2026-12-11)
  // Every take says where it came from (default: the place the item was added; the earliest-expiring lot there goes
  // first) and why. Food goes down only by Meals (a snack here is logged as one), Giving, Spoiled, Lost, Stolen,
  // Pet food, Traded at the Table and Count correction; non-food keeps Used. Giving goes through Giving.
  let qty = $state<number | null>(null);
  let on = $state(today());
  /** Food: kept apart from water and filters, as Readiness counts it. */
  const isFood = $derived(code === 1 && !['Water', 'Filters'].includes(d?.subcategory ?? ''));
  const REASONS_FOOD: [string, string][] = [
    ['meal', 'Made a meal (Record opens Meals)'],
    ['snack', 'Snack (counts toward the person’s day)'],
    ['pet_food', 'Fed to pets'],
    ['spoiled', 'Spoiled'],
    ['expired', 'Past its date'],
    ['lost', 'Lost'],
    ['stolen', 'Stolen'],
    ['count_correction', 'Count correction (the records were wrong)'],
  ];
  const REASONS_OTHER: [string, string][] = [
    ['used', 'Used'],
    ['spoiled', 'Spoiled'],
    ['expired', 'Past its date'],
    ['broken', 'Broken (beyond repair)'],
    ['lost', 'Lost'],
    ['stolen', 'Stolen'],
    ['count_correction', 'Count correction (the records were wrong)'],
  ];
  const reasons = $derived(isFood ? REASONS_FOOD : REASONS_OTHER);
  let reasonPick = $state('');
  // No reason chosen until the household chooses one (hand-test 2026-12-11: Snack as the default hid the place).
  const reason = $derived(reasonPick);
  /** The places holding stock: "" is stock with no place set. */
  const places = $derived.by(() => {
    const m = new Map<string, { id: string; name: string; onHand: number }>();
    for (const l of d?.lots ?? []) {
      if (l.onHand <= 0) continue;
      const id = l.locationId ?? '';
      const p = m.get(id) ?? { id, name: l.location ?? 'No place set', onHand: 0 };
      p.onHand += l.onHand;
      m.set(id, p);
    }
    return [...m.values()];
  });
  /** Where the item was added: the place of its first lot still holding stock. */
  const added = $derived(
    [...(d?.lots ?? [])].filter((l) => l.onHand > 0).sort((a, b) => a.acquiredOn.localeCompare(b.acquiredOn) || (a.recordedAt ?? '').localeCompare(b.recordedAt ?? ''))[0]?.locationId ?? '',
  );
  let placePick = $state<string | null>(null);
  const place = $derived(placePick ?? added);
  const placeHas = $derived(places.find((p) => p.id === place)?.onHand ?? 0);
  /** Every other place in the household, in case it was moved there (hand-test 2026-12-13). */
  const otherPlaces = $derived(locations.filter((l) => !places.some((p) => p.id === l.id)));
  /** The chosen place holds none on record: the stock was moved there, so the record moves it first. */
  const movedHere = $derived(place !== '' && !places.some((p) => p.id === place));
  const placeName = (id: string) => places.find((p) => p.id === id)?.name ?? locations.find((l) => l.id === id)?.path ?? 'no place set';
  const onHandAll = $derived(places.reduce((a, p) => a + p.onHand, 0));
  /** Lots to move from: the place it was added first, then the one that expires first. */
  function lotsToMove() {
    return [...(d?.lots ?? [])]
      .filter((l) => l.onHand > 0)
      .sort(
        (a, b) =>
          Number((b.locationId ?? '') === added) - Number((a.locationId ?? '') === added) ||
          (a.expiresOn ?? '9999').localeCompare(b.expiresOn ?? '9999') ||
          a.acquiredOn.localeCompare(b.acquiredOn),
      );
  }
  // Snack: who ate it, logged as a meal so it counts toward the day.
  let people = $state<{ id: string; name: string }[]>([]);
  let eater = $state('');
  let peopleAsked = false;
  $effect(() => {
    if (reason !== 'snack' || peopleAsked) return;
    peopleAsked = true;
    api.household().then((h) => {
      people = h.map((p) => ({ id: p.id, name: p.name }));
      if (people.length === 1) eater = people[0].id;
    }).catch(() => {});
  });
  let wrong = $state('');
  const innerName = $derived(d?.flow.unitsPerPackage ? (d.flow.unitName ?? 'unit') : null);
  let countIn = $state<'inner' | 'container' | null>(null);
  const takeIn = $derived(countIn ?? (innerName ? 'inner' : 'container'));
  const free = $derived((d?.flow.onHand ?? 0) - (d?.needsRepair ?? 0));

  async function take(e: Event) {
    e.preventDefault();
    if (!d) return;
    err = '';
    const per = takeIn === 'inner' && d.flow.unitsPerPackage ? d.flow.unitsPerPackage : 1;
    if (reason === 'meal') {
      toMeals();
      return;
    }
    const want = Number(qty);
    if (!(want > 0)) {
      err = 'How many? Enter a number more than zero.';
      return;
    }
    const have = (reason === 'repair' ? free : movedHere ? onHandAll : placeHas) * per;
    if (want > have + 1e-9) {
      const where = reason === 'repair' || movedHere ? '' : ` at ${placeName(place)}`;
      err = per > 1
        ? `Only ${fmt(have)} ${plural(innerName ?? 'unit')} (${fmt(have / per)} ${containers})${where}.`
        : `Only ${fmt(have)} ${containers}${where}.${innerName ? ` To take ${plural(innerName)}, choose “${plural(innerName)}” under Counted in.` : ''}`;
      return;
    }
    if (!reason) {
      err = 'Why? Choose a reason.';
      return;
    }
    try {
      if (reason === 'repair') {
        await api.setAsideForRepair(productId, want / per, wrong || null);
        const m = `${fmt(want)} set aside for repair. Still owned, not counted as ready.`;
        announce(m);
        close(true, m);
        return;
      }
      if (reason === 'snack') {
        if (!eater) {
          err = 'Who ate it? Choose the person, so it counts toward their day.';
          return;
        }
        await api.mealLog({ mealId: null, name: `Snack: ${name}`, parts: [{ productId, amount: want / per, unit: 'container' }], eatenOn: on, slot: 'snack', plates: [{ personId: eater, share: 1 }], guests: 0 });
        const m = `Snack logged for ${people.find((p) => p.id === eater)?.name ?? 'them'}: ${fmt(want)} ${per > 1 ? plural(innerName ?? 'unit') : containers}. It counts toward their day on Meals.`;
        announce(m);
        close(true, m);
        return;
      }
      const why = reason === 'pet_food' ? 'used' : reason;
      let movedNote = '';
      if (movedHere) {
        // Move what is taken to the chosen place on the record first, so the take comes out of that place.
        let left = want / per;
        const from = new Set<string>();
        for (const l of lotsToMove()) {
          if (left <= 1e-9) break;
          const q = Math.min(left, l.onHand);
          await api.moveLot(l.id, place, q);
          from.add(l.location ?? 'no place set');
          left -= q;
        }
        movedNote = ` (moved on the record from ${[...from].join(', ')} first)`;
      }
      await api.takeStock(productId, want / per, why, on, place, reason === 'pet_food' ? 'pet_food' : null, null);
      const verb = { used: 'Used', pet_food: 'Fed to pets', spoiled: 'Spoiled', expired: 'Past its date', broken: 'Broken', lost: 'Lost', stolen: 'Stolen', count_correction: 'Count corrected' }[reason] ?? 'Took';
      const m = `${verb}: ${fmt(want)} ${per > 1 ? plural(innerName ?? 'unit') : containers} from ${placeName(place)}${movedNote}.`;
      announce(m);
      close(true, m);
    } catch (e2) {
      err = errorText(e2);
    }
  }
  function giveIt() {
    close(false);
    openGiving(productId, name);
  }
  function toMeals() {
    close(false);
    openMeals();
  }

  // ----- add
  let lot = $state(newLot());
  let gates = $state<Gates | null>(null);
  let ack = $state(newAck());
  async function add(e: Event) {
    e.preventDefault();
    errs = [...lotProblems(lot), ...stockProblems(gates, ack)];
    if (errs.length) return;
    try {
      await api.addLots(productId, { ...lotInput(lot), safety: gates ? $state.snapshot(ack) : null }, splitsInput(lot));
      const m = `Added ${lot.quantity} ${d?.unit ?? ''} of ${name}.`;
      announce(m);
      close(true, m);
    } catch (e2) {
      errs = [errorText(e2)];
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="scrim">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="sd-h" bind:this={box}>
    <h2 id="sd-h">{mode === 'take' ? 'Take' : 'Add'}{name ? `: ${name}` : ''}</h2>
    {#if !d}
      {#if err}<p class="error" role="alert">{err}</p>{:else}<p role="status">Loading…</p>{/if}
      <div class="row"><button type="button" onclick={() => close(false)}>Cancel</button></div>
    {:else if mode === 'take'}
      <p class="hint">
        On hand: {fmt(d.flow.onHand)} {containers}{innerName && d.flow.unitsPerPackage ? ` (${fmt(d.flow.onHand * d.flow.unitsPerPackage)} ${plural(innerName)})` : ''}{d.needsRepair ? `, ${fmt(d.needsRepair)} set aside for repair` : ''}.
      </p>
      <form onsubmit={take}>
        <div class="grid">
          <div class="field">
            <label for="sd-qty">How many ({takeIn === 'inner' && innerName ? plural(innerName) : containers})</label>
            <input id="sd-qty" type="number" min="0" step="any" bind:value={qty} />
          </div>
          {#if innerName}
            <div class="field">
              <label for="sd-in">Counted in</label>
              <select id="sd-in" value={takeIn} onchange={(e) => (countIn = (e.currentTarget as HTMLSelectElement).value as 'inner' | 'container')}>
                <option value="inner">{plural(innerName)}</option>
                <option value="container">whole {containers}</option>
              </select>
            </div>
          {/if}
          <div class="field">
            <label for="sd-why">Why</label>
            <select id="sd-why" value={reason} onchange={(e) => (reasonPick = e.currentTarget.value)}>
              <option value="" disabled>Choose why…</option>
              {#each reasons as [k, l] (k)}<option value={k}>{l}</option>{/each}
              {#if repairable}<option value="repair">Needs repair (keep it, set it aside)</option>{/if}
            </select>
          </div>
          {#if reason === 'meal'}
            <p class="hint">Record opens Meals. Log the meal there: it takes the food out of stock and counts toward each person's day.</p>
          {:else if reason === 'repair'}
            <div class="field"><label for="sd-wrong">What's wrong (optional)</label><input id="sd-wrong" type="text" bind:value={wrong} /></div>
          {:else}
            {#if reason === 'snack'}
              <div class="field">
                <label for="sd-eater">Who ate it</label>
                <select id="sd-eater" bind:value={eater}>
                  <option value="">Choose…</option>
                  {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
                </select>
              </div>
              <p class="hint">A snack comes out as a meal does: the one that expires first, from any place.</p>
            {:else}
              <div class="field">
                <label for="sd-place">From which place</label>
                <select id="sd-place" value={place} onchange={(e) => (placePick = e.currentTarget.value)} aria-describedby="sd-place-h">
                  {#each places as p (p.id)}<option value={p.id}>{p.name} ({fmt(p.onHand)} on hand){p.id === added ? ' · where it was added' : ''}</option>{/each}
                  {#if otherPlaces.length}
                    <optgroup label="Moved? Every other place">
                      {#each otherPlaces as l (l.id)}<option value={l.id}>{l.path}</option>{/each}
                    </optgroup>
                  {/if}
                </select>
                <span class="hint" id="sd-place-h">{movedHere ? `None is on record at ${placeName(place)}: Record moves it there on the record first, then takes it.` : 'The one that expires first there goes first.'}</span>
              </div>
            {/if}
            <div class="field"><label for="sd-on">Date</label><input id="sd-on" type="date" bind:value={on} /></div>
          {/if}
        </div>
        {#if reason === 'repair'}<p class="hint">It stays on hand but isn't counted as ready until you mark it fixed on its page. {fmt(free)} can be set aside.</p>{/if}
        <p class="hint other-ways">
          {#if isFood}Eaten in a meal? <button type="button" class="linkish" onclick={toMeals}>Meals ›</button> ·{/if}
          Giving it to someone? <button type="button" class="linkish" onclick={giveIt}>Give it ›</button> (Giving keeps the 3-month floor and the record of gifts) ·
          Traded? Trades are recorded at the Table, in Village and Barter.
        </p>
        {#if err}<p class="error" role="alert">{err}</p>{/if}
        <div class="row"><button type="submit" class="primary">Record</button><button type="button" onclick={() => close(false)}>Cancel</button></div>
      </form>
    {:else}
      <form onsubmit={add}>
        {#if gates}<SafetyGates {gates} bind:ack idPrefix="sd-gate" />{/if}
        <LotFields bind:lot {locations} unit={d.unit ?? 'each'} idPrefix="sd" />
        {#if errs.length}<ul class="plain" role="alert">{#each errs as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
        <div class="row"><button type="submit" class="primary">Record</button><button type="button" onclick={() => close(false)}>Cancel</button></div>
      </form>
    {/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 6vh 1rem 1rem;
    z-index: 30;
    overflow-y: auto;
  }
  .dialog {
    background: var(--surface);
    color: var(--text);
    border: 2px solid var(--border);
    border-radius: 0.4rem;
    padding: 1rem 1.25rem 1.25rem;
    width: min(44rem, 100%);
  }
  .dialog h2 {
    margin-top: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .other-ways {
    margin-top: 0.5rem;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  @media (forced-colors: active) {
    .dialog {
      border-color: CanvasText;
    }
  }
</style>
