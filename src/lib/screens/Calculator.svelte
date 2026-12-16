<!--
  Library › Calculator (author, 2026-12-14 audit X1.2; answers 4-6). One screen, three cards, no floating window
  (a second window would be a second way to do one thing):
    Calculator        ─► type a sum or press the keys; degrees or radians; the last answers
    Convert           ─► what kind, the amount, from, to; every unit labeled Metric, US or Imperial (British)
    Kitchen measures  ─► amount, from, to; and the food, when a cup or spoon becomes a weight (USDA household measures)
  The arithmetic is in src/lib/calculator.ts.
-->
<script lang="ts">
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';
  import { evaluate, show, convert, KINDS, SYSTEMS, KITCHEN_FOODS, KITCHEN_UNITS, kitchen, needsFood, type Angle } from '../calculator';

  // ----- the calculator
  let expr = $state('');
  let angle = $state<Angle>('deg');
  let ans = $state(0);
  let answer = $state<string | null>(null);
  let calcErr = $state('');
  let tape = $state<{ expr: string; out: string }[]>([]);
  let input: HTMLInputElement | undefined = $state();
  function equals() {
    calcErr = '';
    try {
      const v = evaluate(expr, angle, ans);
      ans = v;
      answer = show(v);
      tape = [{ expr, out: answer }, ...tape].slice(0, 6);
      announce(`Equals ${answer}`);
    } catch (e) {
      calcErr = e instanceof Error ? e.message : String(e);
    }
  }
  function put(s: string) {
    const el = input;
    const at = el?.selectionStart ?? expr.length;
    const end = el?.selectionEnd ?? at;
    expr = expr.slice(0, at) + s + expr.slice(end);
    queueMicrotask(() => {
      el?.focus();
      el?.setSelectionRange(at + s.length, at + s.length);
    });
  }
  function back() {
    expr = expr.slice(0, -1);
    input?.focus();
  }
  function clear() {
    expr = '';
    answer = null;
    calcErr = '';
    input?.focus();
  }
  /** The keys, a row at a time: what each shows, what it types, and what a screen reader says. */
  const KEYS: [string, string, string][][] = [
    [['sin', 'sin(', 'sine'], ['cos', 'cos(', 'cosine'], ['tan', 'tan(', 'tangent'], ['√', '√(', 'square root'], ['xʸ', '^', 'to the power of'], ['(', '(', 'open bracket'], [')', ')', 'close bracket']],
    [['log', 'log(', 'log base 10'], ['ln', 'ln(', 'natural log'], ['π', 'π', 'pi'], ['e', 'e', 'e'], ['%', '%', 'percent'], ['!', '!', 'factorial'], ['ans', 'ans', 'the last answer']],
    [['7', '7', '7'], ['8', '8', '8'], ['9', '9', '9'], ['÷', '÷', 'divided by'], ['4', '4', '4'], ['5', '5', '5'], ['6', '6', '6']],
    [['×', '×', 'times'], ['1', '1', '1'], ['2', '2', '2'], ['3', '3', '3'], ['−', '−', 'minus'], ['0', '0', '0'], ['.', '.', 'point']],
  ];

  // ----- the converter
  let kindId = $state('length');
  const kind = $derived(KINDS.find((k) => k.id === kindId)!);
  let amount = $state<number | null>(1);
  let from = $state('mi');
  let to = $state('km');
  $effect(() => {
    // A new kind: start from its first two units in different systems.
    const k = KINDS.find((x) => x.id === kindId)!;
    if (!k.units.some((u) => u.id === from)) from = k.units[0].id;
    if (!k.units.some((u) => u.id === to)) to = k.units.find((u) => u.system !== k.units[0].system)?.id ?? k.units[1].id;
  });
  const converted = $derived.by(() => {
    if (amount == null || !Number.isFinite(Number(amount))) return null;
    try {
      return show(convert(Number(amount), from, to, kind));
    } catch {
      return null;
    }
  });
  const unitName = (id: string) => kind.units.find((u) => u.id === id)?.name ?? id;
  const unitSystem = (id: string) => kind.units.find((u) => u.id === id)?.system ?? '';
  function swap() {
    [from, to] = [to, from];
  }

  // ----- kitchen measures
  let kAmount = $state<number | null>(1);
  let kFrom = $state('cup');
  let kTo = $state('g');
  let kFood = $state('Flour, all-purpose');
  const food = $derived(KITCHEN_FOODS.find((f) => f.name === kFood) ?? null);
  const withFood = $derived(needsFood(kFrom, kTo));
  const kOut = $derived.by(() => {
    if (kAmount == null || !Number.isFinite(Number(kAmount))) return null;
    try {
      return show(kitchen(Number(kAmount), kFrom, kTo, withFood ? food : null));
    } catch {
      return null;
    }
  });
  const kName = (id: string) => KITCHEN_UNITS.find((u) => u.id === id)?.name ?? id;
  const kSystem = (id: string) => KITCHEN_UNITS.find((u) => u.id === id)?.system ?? '';
  const KGROUPS: [string, (u: (typeof KITCHEN_UNITS)[number]) => boolean][] = [
    ['Spoons and cups, US', (u) => u.by === 'volume' && u.system === 'US'],
    ['Spoons and cups, metric', (u) => u.by === 'volume' && u.system === 'Metric'],
    ['Imperial (British)', (u) => u.by === 'volume' && u.system === 'Imperial (British)'],
    ['Weight', (u) => u.by === 'weight'],
  ];
</script>

<h1 id="screen-title" tabindex="-1">Calculator</h1>
<p>Under <button type="button" class="linkish" onclick={() => go('library')}>Library</button>. Sums, and conversions between measures: metric (as in Europe), US, and British imperial. Nothing here is saved.</p>

<section class="card" aria-labelledby="calc-h">
  <h2 id="calc-h">Calculator</h2>
  <form class="calc" onsubmit={(e) => { e.preventDefault(); equals(); }}>
    <label class="field wide">
      <span>Sum</span>
      <input bind:this={input} bind:value={expr} inputmode="decimal" autocomplete="off" spellcheck="false" placeholder="2 × (3 + 4)" aria-describedby="calc-hint" />
    </label>
    <p class="answer" role="status" aria-live="polite">{#if answer !== null}= <strong>{answer}</strong>{/if}</p>
    {#if calcErr}<p class="error" role="alert">{calcErr}</p>{/if}
    <div class="keys" role="group" aria-label="Calculator keys">
      {#each KEYS as row, r (r)}
        {#each row as [label, typed, said] (label)}
          <button type="button" class:op={!/^[0-9.]$/.test(label)} onclick={() => put(typed)} aria-label={said}>{label}</button>
        {/each}
      {/each}
      <button type="button" onclick={() => put('+')} aria-label="plus" class="op">+</button>
      <button type="button" onclick={back} aria-label="delete the last character">⌫</button>
      <button type="button" onclick={clear} aria-label="clear">C</button>
      <button type="submit" class="primary eq" aria-label="equals">=</button>
    </div>
    <fieldset class="angle">
      <legend>Angles in</legend>
      <label><input type="radio" name="calc-angle" value="deg" bind:group={angle} /> Degrees</label>
      <label><input type="radio" name="calc-angle" value="rad" bind:group={angle} /> Radians</label>
    </fieldset>
  </form>
  <p class="hint" id="calc-hint">Type a sum or press the keys, then Enter or =. Brackets work as on paper; ans is the last answer.</p>
  {#if tape.length}
    <ol class="tape" aria-label="Last answers">
      {#each tape as t, i (i)}<li><button type="button" class="linkish" onclick={() => { expr = t.expr; input?.focus(); }} aria-label={`Use again: ${t.expr}`}>{t.expr}</button> = {t.out}</li>{/each}
    </ol>
  {/if}
</section>

<section class="card" aria-labelledby="conv-h">
  <h2 id="conv-h">Convert</h2>
  <div class="grid">
    <label class="field">
      <span>What</span>
      <select bind:value={kindId}>{#each KINDS as k (k.id)}<option value={k.id}>{k.name}</option>{/each}</select>
    </label>
    <label class="field"><span>Amount</span><input type="number" step="any" bind:value={amount} /></label>
    <label class="field">
      <span>From</span>
      <select bind:value={from}>
        {#each SYSTEMS as sys (sys)}
          {@const us = kind.units.filter((u) => u.system === sys)}
          {#if us.length}<optgroup label={sys}>{#each us as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</optgroup>{/if}
        {/each}
      </select>
    </label>
    <button type="button" class="swap" onclick={swap} aria-label="Swap from and to">⇄</button>
    <label class="field">
      <span>To</span>
      <select bind:value={to}>
        {#each SYSTEMS as sys (sys)}
          {@const us = kind.units.filter((u) => u.system === sys)}
          {#if us.length}<optgroup label={sys}>{#each us as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</optgroup>{/if}
        {/each}
      </select>
    </label>
  </div>
  <p class="answer" role="status" aria-live="polite">
    {#if converted !== null}{show(Number(amount))} {unitName(from)} <span class="sys">({unitSystem(from)})</span> = <strong>{converted}</strong> {unitName(to)} <span class="sys">({unitSystem(to)})</span>{:else}Enter an amount.{/if}
  </p>
  <p class="hint">A US gallon (3.785 L) is smaller than a British imperial gallon (4.546 L); pints and fluid ounces differ the same way. Inches, feet, miles and pounds are the same in both.</p>
</section>

<section class="card" aria-labelledby="kitchen-h">
  <h2 id="kitchen-h">Kitchen measures</h2>
  <div class="grid">
    <label class="field"><span>Amount</span><input type="number" step="any" bind:value={kAmount} /></label>
    <label class="field">
      <span>From</span>
      <select bind:value={kFrom}>
        {#each KGROUPS as [g, f] (g)}<optgroup label={g}>{#each KITCHEN_UNITS.filter(f) as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</optgroup>{/each}
      </select>
    </label>
    <label class="field">
      <span>To</span>
      <select bind:value={kTo}>
        {#each KGROUPS as [g, f] (g)}<optgroup label={g}>{#each KITCHEN_UNITS.filter(f) as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</optgroup>{/each}
      </select>
    </label>
    {#if withFood}
      <label class="field">
        <span>Food</span>
        <select bind:value={kFood}>{#each KITCHEN_FOODS as f (f.name)}<option value={f.name}>{f.name}</option>{/each}</select>
      </label>
    {/if}
  </div>
  <p class="answer" role="status" aria-live="polite">
    {#if kOut !== null}{show(Number(kAmount))} {kName(kFrom)} <span class="sys">({kSystem(kFrom)})</span>{withFood && food ? ` of ${food.name.toLowerCase()}` : ''} = <strong>{kOut}</strong> {kName(kTo)} <span class="sys">({kSystem(kTo)})</span>{:else}Enter an amount.{/if}
  </p>
  <p class="hint">
    A cup or spoon becomes a weight through the food: a cup of flour weighs far less than a cup of honey. The weights are USDA's household
    measures (FoodData Central), cups spooned in and leveled, brown sugar packed.
  </p>
</section>

<style>
  .calc {
    max-width: 34rem;
  }
  .wide input {
    width: 100%;
    font-size: 1.25rem;
    font-variant-numeric: tabular-nums;
  }
  .answer {
    font-size: 1.2rem;
    min-height: 1.6em;
    font-variant-numeric: tabular-nums;
  }
  .keys {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 0.35rem;
    margin: 0.5rem 0;
  }
  .keys button {
    min-height: 2.75rem;
    font-size: 1.05rem;
    padding: 0.2rem;
  }
  .keys .op {
    font-weight: 700;
  }
  .keys .eq {
    grid-column: span 4;
  }
  .angle {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.3rem 0.9rem 0.5rem;
  }
  .angle label {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
    margin-right: 1rem;
    min-height: 2.5rem;
  }
  .tape {
    padding-left: 1.25rem;
    font-variant-numeric: tabular-nums;
  }
  .grid {
    align-items: end;
  }
  .swap {
    align-self: end;
    min-width: 2.75rem;
  }
  .sys {
    font-size: 0.85em;
    color: var(--muted, inherit);
  }
</style>
