<!--
  Inventory › Meals (author, 2026-12-05): "derive the nutritional data of that meal based on the portion
  sizes that came together"; saved meals; any portion size. The figures come from
  src-tauri/src/inventory/meals.rs, with the same label and USDA values as Readiness.

  Three steps, as Fuel & Heating (author, 2026-12-13: "drawing from food supplies first, then the burner to assess
  time used to cook, and then completing the meal prep process with information on the energy expended and nutrition
  facts presented to help demonstrate to the family how much of their nutritional quota was filled by the meal"):
  1. Food        ─► foods from stock, each with its own portion (½ cup, 1 serving, 40 g)
  2. Burner      ─► a stove from Fuel & Heating and the minutes on the flame ─► the fuel it takes and its heat
  3. The meal    ─► nutrition of one plate, each person's share of their day, the cooking fuel;
                    who ate (a whole plate or part of one), guests ─► the food leaves stock
  Saved meals    ─► reuse a plate; how many plates the stock can make
  The day        ─► each person's calories against their need and the decided 2/3 floor; modify or undo a meal
                    (Modify reopens it in the three steps; saving swaps old for new in one step)
-->
<script lang="ts">
  import { api, errorText, today, type LoggedMeal, type MealPart, type MealPlate, type MealsView, type SavedMeal } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { openStoves } from '../stores/nav.svelte';

  let { onchanged }: { onchanged: () => void } = $props();

  let date = $state(today());
  let v = $state<MealsView | null>(null);
  let err = $state('');
  async function load() {
    try {
      v = await api.mealsView(date);
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const n1 = (x: number) => (Math.round(x * 10) / 10).toString();
  const pct = (x: number) => `${Math.round(x * 100)}%`;
  const UNIT_WORDS: Record<string, string> = { serving: 'servings', g: 'grams', oz: 'ounces (weight)', cup: 'cups', tbsp: 'tablespoons', tsp: 'teaspoons', 'fl oz': 'fluid ounces' };
  const unitWord = (u: string, container: string) => (u === 'container' ? `${container} (whole container)` : (UNIT_WORDS[u] ?? u));
  const nameOf = (id: string) => v?.foods.find((f) => f.productId === id)?.name ?? 'A food no longer on record';
  const slotWord = (s: string) => v?.slots.find(([k]) => k === s)?.[1] ?? s;

  // ----- the plate being built -----
  let editing = $state<string | null>(null);
  let name = $state('');
  let notes = $state('');
  let forIds = $state<string[]>([]);
  let parts = $state<MealPart[]>([]);
  let pick = $state({ productId: '', amount: 1, unit: 'serving' });
  const pickFood = $derived(v?.foods.find((f) => f.productId === pick.productId));
  const ready = $derived(v?.foods.filter((f) => !f.missing) ?? []);
  const notReady = $derived(v?.foods.filter((f) => f.missing) ?? []);
  $effect(() => {
    // A new food: start with one serving.
    if (pickFood && !pickFood.units.includes(pick.unit)) pick.unit = 'serving';
  });
  function addPart() {
    if (!pick.productId || !(pick.amount > 0)) return;
    parts = [...parts, { ...pick }];
    announce(`Added ${pick.amount} ${unitWord(pick.unit, pickFood?.container ?? '')} of ${nameOf(pick.productId)}.`);
    pick = { productId: '', amount: 1, unit: 'serving' };
  }
  function clearPlate() {
    editing = null;
    modifying = null;
    name = '';
    notes = '';
    forIds = [];
    parts = [];
    plate = null;
  }
  function usePlate(m: SavedMeal, thenEat = false) {
    editing = m.id;
    name = m.name;
    notes = m.notes ?? '';
    forIds = [...m.personIds];
    parts = m.parts.map((p) => ({ ...p }));
    modifying = null;
    queueMicrotask(() => document.getElementById(thenEat ? 'ml-eat' : 'ml-build')?.focus());
  }

  // ----- Modify this meal (author, 2026-12-14): a logged meal reopens in the three steps as it was; saving it in
  // step 3 swaps the old for the new in one step (the old food goes back, the new comes out). -----
  let modifying = $state<LoggedMeal | null>(null);
  /** Who ate the meal being modified, with their shares; used once by the "who ate" effect below. */
  let pendingWho: Record<string, number> | null = null;
  async function modifyLogged(id: string) {
    err = '';
    try {
      const m = await api.mealLogged(id);
      editing = null;
      name = m.name;
      notes = '';
      pendingWho = Object.fromEntries(m.plates.map((p) => [p.personId, p.share]));
      forIds = m.plates.map((p) => p.personId);
      parts = m.parts.map((p) => ({ ...p }));
      eat.on = m.eatenOn;
      eat.slot = m.slot;
      eat.guests = m.guests;
      // The log's notes end with the cooking sentence written when it was logged; the cooking comes back as step 2.
      eat.notes = (m.cooking ? (m.notes ?? '').replace(/\s*Cooked [\d.]+ minutes on .*$/, '') : (m.notes ?? '')).trim();
      cooking = !!m.cooking;
      if (m.cooking) cook = { burner: m.cooking.burnerId, minutes: m.cooking.minutes, takeFuel: !!m.cooking.fuelProductId, fuelId: m.cooking.fuelProductId ?? '' };
      modifying = m;
      announce(`Changing ${slotWord(m.slot)}: ${m.name}. Save it in step 3.`);
      queueMicrotask(() => document.getElementById('ml-build')?.focus());
    } catch (e) {
      err = errorText(e);
    }
  }

  let plate = $state<MealPlate | null>(null);
  let plateErr = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const ps = parts.map((p) => ({ ...p }));
    const ids = [...forIds];
    clearTimeout(timer);
    if (!ps.length) {
      plate = null;
      plateErr = '';
      return;
    }
    timer = setTimeout(async () => {
      try {
        plate = await api.mealPreview(ps, ids);
        plateErr = '';
      } catch (e) {
        plateErr = errorText(e);
      }
    }, 120);
  });
  const HEAD = ['calories', 'protein_g', 'total_fat_g', 'carbs_g', 'fiber_g'];
  const headline = $derived(plate?.nutrients.filter((n) => HEAD.includes(n.key) || n.key === 'total_sugars_g') ?? []);
  const micros = $derived(plate?.nutrients.filter((n) => !HEAD.includes(n.key) && n.key !== 'total_sugars_g') ?? []);
  const shareOf = (shares: [string, number][], k: string) => shares.find(([key]) => key === k)?.[1];

  async function run(f: () => Promise<unknown>, done: string) {
    err = '';
    try {
      await f();
      announce(done);
      await load();
      onchanged();
      return true;
    } catch (e) {
      err = errorText(e);
      return false;
    }
  }
  async function saveMeal() {
    const input = { name, notes: notes || null, personIds: $state.snapshot(forIds), parts: $state.snapshot(parts) };
    await run(async () => (editing = await api.mealSave(editing, input)), `Meal saved: ${name}.`);
  }

  // ----- 2. Burner: the stove and the minutes on the flame (author, 2026-12-13) -----
  // Cooking is a choice, never forced (author, 2026-12-14: "granola or dry type of food might not involve the
  // consumption of fuel and utilization of the burner at all ... make it an option to click on"). When cooked, the
  // fuel can be taken out of stock with the meal, as part of a container; undoing the meal puts it back.
  let burners = $state<{ id: string; name: string; fuelType: string | null; stored: boolean }[]>([]);
  let fuels = $state<{ productId: string; name: string; fuelType: string | null; containers: number }[]>([]);
  function loadBurners() {
    api.stovesView()
      .then((x) => {
        burners = x.stoves.filter((b) => b.purpose === 'cook').map((b) => ({ id: b.id, name: b.name, fuelType: b.fuelType, stored: b.stored }));
        fuels = x.fuel.map((f) => ({ productId: f.productId, name: f.name, fuelType: f.fuelType, containers: f.containers }));
        if (!burners.some((b) => b.id === cook.burner)) cook.burner = burners.find((b) => !b.stored)?.id ?? burners[0]?.id ?? '';
      })
      .catch(() => {});
  }
  loadBurners();
  let cooking = $state(false);
  let cook = $state({ burner: '', minutes: null as number | null, takeFuel: true, fuelId: '' });
  const fuelsFor = $derived(fuels.filter((f) => f.fuelType && f.fuelType === burners.find((b) => b.id === cook.burner)?.fuelType && f.containers > 0));
  $effect(() => {
    if (!fuelsFor.some((f) => f.productId === cook.fuelId)) cook.fuelId = fuelsFor[0]?.productId ?? '';
  });
  let cooked = $state<Awaited<ReturnType<typeof api.cookFuel>> | null>(null);
  let cookErr = $state('');
  $effect(() => {
    const { burner, minutes } = cook;
    cooked = null;
    cookErr = '';
    if (!cooking || !burner || !(Number(minutes) > 0)) return;
    api.cookFuel(burner, Number(minutes)).then((x) => (cooked = x)).catch((e) => (cookErr = errorText(e)));
  });
  const fuelWords = (x: { amount: number | null; unit: string | null; fuelType: string | null; btu: number | null }) =>
    x.amount == null ? '' : x.amount === 0 ? 'no fuel' : `about ${n2(x.amount)} ${x.unit ?? ''} of ${(x.fuelType ?? 'fuel').toLowerCase()}${x.btu ? ` (about ${Math.round(x.btu).toLocaleString('en-US')} Btu of heat)` : ''}`;
  const n2 = (x: number) => (x < 10 ? (Math.round(x * 100) / 100).toString() : Math.round(x).toString());
  /** The cooking, said once, for the log's notes. */
  const cookingNote = $derived(cooking && cooked?.amount != null ? `Cooked ${cook.minutes} minutes on ${cooked.burner}: ${fuelWords(cooked)}.` : '');
  /** The fuel that leaves stock with the meal, when the box is ticked. */
  const fuelOut = $derived(cooking && cook.takeFuel && cook.fuelId && (cooked?.amount ?? 0) > 0 ? { burnerId: cook.burner, minutes: Number(cook.minutes), productId: cook.fuelId } : null);

  // ----- eating it -----
  let logged = $state<{ id: string; text: string } | null>(null);
  let eat = $state({ on: today(), slot: 'supper', who: {} as Record<string, number>, guests: 0, notes: '' });
  $effect(() => {
    // Who ate starts as the people the plate is for, each a whole plate.
    if (!v) return;
    const ids = forIds.length ? forIds : v.people.map(([id]) => id);
    if (pendingWho) {
      eat.who = pendingWho;
      pendingWho = null;
      return;
    }
    eat.who = Object.fromEntries(ids.map((id) => [id, 1]));
  });
  /** Ticked as eating: the tick decides, not the number, so typing 0.5 (which passes through 0) or emptying the box
      keeps it open. Unticked removes the person. */
  const ate = (id: string) => id in eat.who;
  const plates = $derived(Object.values(eat.who).reduce((a, b) => a + (b || 0), 0) + (eat.guests || 0));
  const allergic = $derived(plate?.people.filter((p) => p.cannotEat.length && eat.who[p.personId]) ?? []);
  async function eatIt() {
    logged = null;
    let newId = '';
    const was = modifying;
    const input = {
      mealId: was ? was.mealId : editing, name: name.trim() || 'A meal', parts: $state.snapshot(parts), eatenOn: eat.on, slot: eat.slot,
      plates: Object.entries(eat.who).filter(([, s]) => s > 0).map(([personId, share]) => ({ personId, share })),
      guests: eat.guests || 0, notes: [eat.notes, cookingNote].filter(Boolean).join(' ') || null, fuel: fuelOut,
      cooked: cooking && !fuelOut && cook.burner && Number(cook.minutes) > 0 ? { burnerId: cook.burner, minutes: Number(cook.minutes) } : null,
    };
    const text = was
      ? `Changed: ${input.name}, ${n1(plates)} plates. The old meal's food went back to stock and this one's came out.`
      : `Logged: ${input.name}, ${n1(plates)} plates. The food${fuelOut ? ' and the cooking fuel are' : ' is'} taken from stock.`;
    const ok = await run(async () => (newId = was ? await api.mealModify(was.id, input) : await api.mealLog(input)), text);
    if (ok) {
      logged = { id: newId, text };
      modifying = null;
      date = eat.on;
      await load();
      eat.notes = '';
      loadBurners();
    }
  }
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if v}
  <section class="card" aria-labelledby="ml-build-h">
    <h2 id="ml-build-h">1. Food: build a plate from stock</h2>
    {#if modifying}
      <p class="modifying" role="status">
        Changing the {slotWord(modifying.slot).toLowerCase()} logged on {modifying.eatenOn}: <strong>{modifying.name}</strong>. Change anything in steps 1 to 3, then
        press <strong>Save the changed meal</strong> at the end of step 3. Its food goes back to stock and the changed meal's comes out, in one step.
        <button type="button" onclick={clearPlate}>Leave it as it was</button>
      </p>
    {/if}
    <p class="hint">
      One plate: the foods from stock that go on it, each with its own portion. Half a cup of beans from a can whose label says 1 cup is half a serving, so a
      5-serving can gives 10 portions. The nutrition below is worked out from these portions, with the label first and the USDA reference for anything the label leaves out.
    </p>
    <div class="grid">
      <label class="field"><span>Name of the meal</span><input id="ml-build" bind:value={name} placeholder="Beans and rice" /></label>
      <fieldset class="field">
        <legend>Made for</legend>
        <label class="check whole"><input type="checkbox" checked={v.people.length > 0 && forIds.length === v.people.length} onchange={(e) => (forIds = e.currentTarget.checked ? v!.people.map(([id]) => id) : [])} /> Whole family</label>
        {#each v.people as [id, who] (id)}
          <label class="check"><input type="checkbox" bind:group={forIds} value={id} /> {who}</label>
        {/each}
      </fieldset>
    </div>

    {#if parts.length}
      <table>
        <caption class="sr-only">Foods on one plate</caption>
        <thead><tr><th scope="col">Food</th><th scope="col">Portion</th><th scope="col">Label serving</th><th scope="col">Servings</th><th scope="col">Portions per container</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
        <tbody>
          {#each parts as p, i (i)}
            {@const line = plate?.parts[i]}
            {@const food = v.foods.find((f) => f.productId === p.productId)}
            <tr>
              <td>{nameOf(p.productId)}</td>
              <td class="portion">
                <input type="number" min="0" step="any" bind:value={p.amount} aria-label={`Amount of ${nameOf(p.productId)}`} />
                <select bind:value={p.unit} aria-label={`Unit for ${nameOf(p.productId)}`}>
                  {#each food?.units ?? [p.unit] as u (u)}<option value={u}>{unitWord(u, food?.container ?? 'container')}</option>{/each}
                </select>
              </td>
              <td>{food?.labelServing ?? '—'}</td>
              <td>{line ? n1(line.servings) : '…'}</td>
              <td>{line?.portionsPerContainer != null ? `${n1(line.portionsPerContainer)} a ${line.container}` : '—'}</td>
              <td><button type="button" class="linkish" onclick={() => (parts = parts.filter((_, j) => j !== i))} aria-label={`Take ${nameOf(p.productId)} off the plate`}>Remove</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p>The plate is empty. Add a food from stock below, or use a saved meal.</p>
    {/if}

    <form class="row add" onsubmit={(e) => { e.preventDefault(); addPart(); }} aria-label="Add a food to the plate">
      <label class="field">
        <span>Food from stock</span>
        <select bind:value={pick.productId}>
          <option value="">Choose…</option>
          {#each ready as f (f.productId)}<option value={f.productId}>{f.name} ({n1(f.onHand)} {f.container} on hand)</option>{/each}
        </select>
      </label>
      <label class="field"><span>How much on one plate</span><input type="number" min="0" step="any" bind:value={pick.amount} /></label>
      <label class="field">
        <span>Measured in</span>
        <select bind:value={pick.unit}>
          {#each pickFood?.units ?? ['serving'] as u (u)}<option value={u}>{unitWord(u, pickFood?.container ?? 'container')}</option>{/each}
        </select>
      </label>
      <button type="submit" disabled={!pick.productId}>Add to the plate</button>
    </form>
    {#if pickFood}<p class="hint">{pickFood.name}: the label's serving is {pickFood.labelServing}{pickFood.servingsPerContainer ? `, ${n1(pickFood.servingsPerContainer)} servings a ${pickFood.container}` : ''}. Cups and spoons appear when the product's Serving size, household measure is filled in (e.g. 1/2 cup).</p>{/if}
    {#if notReady.length}<p class="hint">Not ready for meals yet (no servings per container on the product page): {notReady.map((f) => f.name).join(', ')}.</p>{/if}
    {#if plateErr}<p class="error" role="alert">{plateErr}</p>{/if}

    <label class="field"><span>Notes</span><input bind:value={notes} placeholder="Soak the beans overnight" /></label>
    <div class="row">
      <button type="button" class="primary" onclick={saveMeal} disabled={!parts.length || !name.trim()}>{editing ? 'Save changes to this meal' : 'Save this meal'}</button>
      <button type="button" onclick={clearPlate} disabled={!parts.length && !name}>Start a new plate</button>
    </div>
  </section>


  {#if parts.length}
    <section class="card" aria-labelledby="ml-cook-h">
      <h2 id="ml-cook-h">2. Burner: cook it, if it is cooked</h2>
      <label class="check cooked"><input type="checkbox" bind:checked={cooking} /> Cooked on a burner</label>
      {#if !cooking}
        <p class="hint">Not ticked: no burner and no fuel (granola, dry or cold food). Tick it if the meal is cooked.</p>
      {:else if burners.length}
        <p class="hint">The stove from Fuel & Heating and the minutes on the flame. The app knows the stove's rate; nobody measures fuel.</p>
        <div class="grid">
          <label class="field">
            <span>Stove</span>
            <select bind:value={cook.burner}>
              {#each burners as b (b.id)}<option value={b.id}>{b.name}{b.fuelType ? ` (${b.fuelType.toLowerCase()})` : ''}{b.stored ? ', stored' : ''}</option>{/each}
            </select>
          </label>
          <label class="field"><span>Minutes on the flame</span><input type="number" min="0" max="1440" step="any" bind:value={cook.minutes} /></label>
        </div>
        {#if cookErr}<p class="error" role="alert">{cookErr}</p>{/if}
        {#if cooked}
          <p role="status">{cooked.amount == null ? cooked.how : `Cooking takes ${fuelWords(cooked)}.`}</p>
          {#if cooked.amount != null}<p class="hint">Rate: {cooked.how}</p>{/if}
        {/if}
        {#if (cooked?.amount ?? 0) > 0}
          {#if fuelsFor.length}
            <div class="row">
              <label class="check"><input type="checkbox" bind:checked={cook.takeFuel} /> Take this fuel out of stock when the meal is logged</label>
              {#if cook.takeFuel && fuelsFor.length > 1}
                <label class="field inline">
                  <span>From</span>
                  <select bind:value={cook.fuelId}>{#each fuelsFor as f (f.productId)}<option value={f.productId}>{f.name} ({n1(f.containers)} on hand)</option>{/each}</select>
                </label>
              {:else if cook.takeFuel}
                <span class="hint">From {fuelsFor[0].name} ({n1(fuelsFor[0].containers)} on hand).</span>
              {/if}
            </div>
            <p class="hint">It comes out as part of a container. Undo the meal and it goes back.</p>
          {:else}
            <p class="hint">No {(cooked?.fuelType ?? 'fuel').toLowerCase()} in stock to take it from. <button type="button" class="linkish" onclick={() => openStoves()}>Add fuel on Fuel & Heating ›</button></p>
          {/if}
        {/if}
      {:else}
        <p>No stove yet. <button type="button" class="linkish" onclick={() => openStoves('add')}>Add one on Fuel & Heating ›</button></p>
      {/if}
    </section>
  {/if}
  {#if parts.length}
    <section class="card" aria-labelledby="ml-meal-h">
      <h2 id="ml-meal-h">3. The meal: what it gives, and who ate it</h2>
      {#if plate}
        <h3>One plate</h3>
        <table class="nutr">
          <caption class="sr-only">Nutrition of one plate</caption>
          <tbody>
            {#each headline as n (n.key)}
              <tr><th scope="row">{n.name}</th><td>{n1(n.amount)} {n.unit}{#if !n.complete} <span class="hint">(at least: no figure for {n.missing.join(', ')})</span>{/if}</td></tr>
            {/each}
          </tbody>
        </table>
        {#if micros.length}
          <details>
            <summary>Vitamins and minerals on the plate</summary>
            <table class="nutr">
              <caption class="sr-only">Vitamins and minerals on one plate</caption>
              <tbody>
                {#each micros as n (n.key)}<tr><th scope="row">{n.name}</th><td>{n1(n.amount)} {n.unit}{#if !n.complete} <span class="hint">(at least)</span>{/if}</td></tr>{/each}
              </tbody>
            </table>
          </details>
        {/if}
        {#if plate.people.length}
          <h3>Each person's share of their day</h3>
          <table>
            <caption class="sr-only">Share of each person's daily need one plate gives</caption>
            <thead><tr><th scope="col">Person</th><th scope="col">Calories</th><th scope="col">Protein</th><th scope="col">Fat</th><th scope="col">Carbohydrate</th><th scope="col">Fiber</th></tr></thead>
            <tbody>
              {#each plate.people as p (p.personId)}
                <tr>
                  <th scope="row">{p.name}{#if p.cannotEat.length} <strong class="warn-text">allergy: {p.cannotEat.join(', ')}</strong>{/if}</th>
                  {#if p.noNeeds}
                    <td colspan="5" class="hint">Profile not complete enough for daily needs</td>
                  {:else}
                    {#each HEAD as k (k)}{@const s = shareOf(p.shares, k)}<td>{s != null ? pct(s) : '—'}</td>{/each}
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="hint">Three plates like this a day give each person three times these shares. Under reduced rations, a day's meals should still reach 2/3 of each person's calories (decided); The day, below, checks what was eaten.</p>
        {/if}
        {#if plate.waterFloz > 0}<p class="hint">Water to prepare one plate: {n1(plate.waterFloz)} fl oz.</p>{/if}
        {#if plate.platesFromStock != null}<p>Stock makes <strong>{Math.floor(plate.platesFromStock + 1e-9)} plates</strong> like this.</p>{/if}
      {/if}

      {#if cookingNote}<p><strong>Energy used to cook it:</strong> {cookingNote.replace(/^Cooked /, '').replace(/\.$/, '')}.</p>{/if}
      <h3 id="ml-eat-h">Who ate it</h3>
      <p class="hint">Logging the meal takes the food out of stock, oldest first, as Take from stock does. If it was logged wrong, Modify this meal or Undo this meal under The day puts it right.</p>
      <form class="grid" onsubmit={(e) => { e.preventDefault(); eatIt(); }}>
        <label class="field"><span>Eaten on</span><input id="ml-eat" type="date" bind:value={eat.on} required /></label>
        <label class="field">
          <span>Meal</span>
          <select bind:value={eat.slot}>{#each v.slots as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
        </label>
        <fieldset class="field">
          <legend>Who ate, and how much of a plate</legend>
          <label class="check whole"><input type="checkbox" checked={v.people.every(([id]) => ate(id))} onchange={(e) => { const on = e.currentTarget.checked; eat.who = on ? Object.fromEntries(v!.people.map(([id]) => [id, eat.who[id] || 1])) : {}; }} /> Whole family</label>
          {#each v.people as [id, who] (id)}
            <div class="row who">
              <label class="check"><input type="checkbox" checked={ate(id)} onchange={(e) => { if (e.currentTarget.checked) eat.who[id] = 1; else delete eat.who[id]; }} /> {who}</label>
              {#if ate(id)}<label class="field small"><span>Plates for {who}</span><input type="number" min="0" step="any" bind:value={eat.who[id]} /></label>{/if}
            </div>
          {/each}
        </fieldset>
        <label class="field"><span>Plates for guests</span><input type="number" min="0" step="any" bind:value={eat.guests} /></label>
        <label class="field"><span>Notes</span><input bind:value={eat.notes} /></label>
        {#each allergic as a (a.personId)}<p class="warn" role="alert">{a.name} is allergic to {a.cannotEat.join(', ')}.</p>{/each}
        <p class="hint total">{n1(plates)} plates come out of stock.</p>
        <button type="submit" class="primary" disabled={!(plates > 0)}>{modifying ? 'Save the changed meal' : 'Take from stock and log it'}</button>
      </form>
      {#if logged}
        <p class="success" role="status">{logged.text} It is under The day, below. <button type="button" onclick={async () => { const l = logged!; logged = null; await run(() => api.mealUndo(l.id), 'Undone. The food is back in stock.'); loadBurners(); }}>Undo this meal</button></p>
      {/if}
    </section>
  {/if}

  <section class="card" aria-labelledby="ml-saved-h">
    <h2 id="ml-saved-h">Saved meals</h2>
    {#if v.saved.length === 0}
      <p>No saved meals yet. Build a plate above and save it.</p>
    {:else}
      <ul class="saved">
        {#each v.saved as m (m.id)}
          <li>
            <strong>{m.name}</strong>
            <span class="hint">
              {m.parts.map((p) => nameOf(p.productId)).join(', ')}
              {#if m.kcal != null} · {Math.round(m.kcal)} kcal a plate{/if}
              {#if m.platesFromStock != null} · stock makes {Math.floor(m.platesFromStock + 1e-9)}{/if}
              {#if m.personIds.length} · for {m.personIds.map((id) => v?.people.find(([p]) => p === id)?.[1]).filter(Boolean).join(', ')}{/if}
            </span>
            {#if m.problem}<span class="warn-text"> {m.problem}</span>{/if}
            <button type="button" onclick={() => usePlate(m)} aria-label={`Open ${m.name}`}>Open</button>
            <button type="button" onclick={() => usePlate(m, true)} aria-label={`Eat ${m.name}`} disabled={!!m.problem}>Eat it</button>
            <button type="button" class="linkish" onclick={() => run(async () => { await api.mealDelete(m.id); if (editing === m.id) editing = null; }, `Removed: ${m.name}.`)} aria-label={`Remove ${m.name}`}>Remove</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card" aria-labelledby="ml-day-h">
    <h2 id="ml-day-h">The day</h2>
    <label class="field"><span>Day</span><input type="date" bind:value={date} onchange={load} /></label>
    {#if v.day.meals.length === 0}
      <p>No meals logged on this day.</p>
    {:else}
      <ul class="saved">
        {#each v.day.meals as m (m.id)}
          <li>
            <strong>{slotWord(m.slot)}:</strong> {m.name}
            <span class="hint">{n1(m.plates)} plates{m.who.length ? `, ${m.who.join(', ')}` : ''}{m.guests ? ` and ${n1(m.guests)} for guests` : ''}{m.kcalPerPlate != null ? ` · ${Math.round(m.kcalPerPlate)} kcal a plate` : ''}</span>
            <button type="button" onclick={() => modifyLogged(m.id)} aria-label={`Modify ${slotWord(m.slot)}: ${m.name}`}>Modify this meal</button>
            <button type="button" onclick={async () => { if (modifying?.id === m.id) clearPlate(); await run(() => api.mealUndo(m.id), `Undone: ${m.name}. The food is back in stock.`); loadBurners(); }} aria-label={`Undo ${slotWord(m.slot)}: ${m.name}`}>Undo this meal</button>
          </li>
        {/each}
      </ul>
      <table>
        <caption class="sr-only">What each person ate on this day</caption>
        <thead><tr><th scope="col">Person</th><th scope="col">Calories</th><th scope="col">Share of need</th><th scope="col">Protein</th></tr></thead>
        <tbody>
          {#each v.day.people.filter((p) => p.meals > 0) as p (p.personId)}
            <tr class:under={p.underFloor}>
              <th scope="row">{p.name}</th>
              <td>{Math.round(p.kcal)}{p.needKcal != null ? ` of ${Math.round(p.needKcal)}` : ''} kcal</td>
              <td>{p.share != null ? pct(p.share) : '—'}{#if p.underFloor} <strong>under 2/3</strong>{/if}</td>
              <td>{n1(p.proteinG)}{p.needProteinG != null ? ` of ${n1(p.needProteinG)}` : ''} g</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if v.day.people.some((p) => p.underFloor)}
        <p class="warn" role="status">
          {v.day.people.filter((p) => p.underFloor).map((p) => p.name).join(', ')}
          {v.day.people.filter((p) => p.underFloor).length === 1 ? 'is' : 'are'} under 2/3 of the day's calories{date === today() ? ' so far' : ''}. Reduced rations are 2/3 of need (decided); below that, strength and health fall away.
        </p>
      {/if}
      <p class="hint">Only meals logged here are counted. Readiness keeps counting days of food at full need and at 2/3.</p>
    {/if}
  </section>
{/if}

<style>
  .portion {
    display: flex;
    gap: 0.4rem;
  }
  .portion input {
    width: 5.5rem;
  }
  .add {
    align-items: flex-end;
    flex-wrap: wrap;
    margin-top: 0.75rem;
  }
  .nutr th {
    text-align: left;
    font-weight: normal;
    padding-right: 1.5rem;
  }
  .saved {
    list-style: none;
    padding: 0;
  }
  .saved li {
    margin: 0.4rem 0;
  }
  .who {
    align-items: center;
    gap: 1rem;
  }
  .small input {
    width: 5rem;
  }
  .warn-text {
    color: var(--warn, inherit);
  }
  .whole {
    font-weight: bold;
  }
  .cooked {
    font-weight: bold;
    display: block;
    margin: 0.5rem 0;
  }
  tr.under td {
    font-weight: bold;
  }
  .modifying {
    border-left: 4px solid var(--accent, currentColor);
    padding: 0.5rem 0.75rem;
  }
</style>
