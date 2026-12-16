<!--
  Renders a category template's fields (data from data/reference/category-templates.json),
  grouped by section. Sections the template marks collapsed (the micronutrients)
  start closed, per the spec: "open it only to enter label values".
  Values are kept in `values`, keyed by field key.
-->
<script lang="ts">
  import type { FieldDef } from '../api';

  let {
    fields,
    values = $bindable(),
    idPrefix = 'f',
    estimates = {},
  }: { fields: FieldDef[]; values: Record<string, unknown>; idPrefix?: string; estimates?: Record<string, number> } = $props();

  /** An estimate shows only while the field is empty: a label value always wins. */
  function est(key: string): string | null {
    const v = estimates[key];
    if (v === undefined || (values[key] !== undefined && values[key] !== '')) return null;
    return Math.abs(v) >= 10 ? String(Math.round(v)) : String(Math.round(v * 100) / 100);
  }

  const sections = $derived.by(() => {
    const out: { name: string; collapsed: boolean; fields: FieldDef[] }[] = [];
    for (const f of fields) {
      const name = f.section ?? 'Details';
      let s = out.find((x) => x.name === name);
      if (!s) out.push((s = { name, collapsed: f.collapsed, fields: [] }));
      s.fields.push(f);
    }
    return out;
  });

  /**
   * The Nutrition Facts section is laid out like the printed label: one line
   * per nutrient, top to bottom, sub-items indented as the label indents them.
   */
  const LABEL_SECTION = 'Nutrition Facts';
  const INDENT: Record<string, number> = {
    saturated_fat_g: 1, trans_fat_g: 1, poly_fat_g: 1, mono_fat_g: 1, fiber_g: 1, total_sugars_g: 1, added_sugars_g: 2,
  };
  /** The label draws a heavy rule after these lines. */
  const RULE_AFTER = new Set(['serving_size_g', 'calories', 'protein_g']);
  /**
   * The two serving-size fields (author, 2026-12-05): separate names, one hint
   * under both, because both usually come from the label's first line.
   */
  const SERVING = new Set(['serving_size_measure', 'serving_size_g']);
  const servingId = $derived(`${idPrefix}-serving-both`);
  const lastServing = $derived([...fields].reverse().find((f) => SERVING.has(f.key))?.key);

  function setNum(key: string, raw: string) {
    values[key] = raw === '' ? undefined : Number(raw);
  }
  function setText(key: string, raw: string) {
    values[key] = raw === '' ? undefined : raw;
  }
</script>

{#snippet fieldInput(f: FieldDef)}
  {@const id = `${idPrefix}-${f.key}`}
  {@const e = est(f.key)}
  {@const hintId = [f.help ? `${id}-hint` : '', SERVING.has(f.key) ? servingId : '', e ? `${id}-est` : ''].filter(Boolean).join(' ') || undefined}
  <div class="field" class:rule={RULE_AFTER.has(f.key)} style:--indent={INDENT[f.key] ?? 0}>
    {#if f.kind === 'yesno'}
      <label class="check">
        <input type="checkbox" {id} checked={values[f.key] === true} aria-describedby={hintId}
          onchange={(e) => (values[f.key] = e.currentTarget.checked)} />
        {f.label}
      </label>
    {:else}
      <label for={id}>{f.label}{#if f.unit}<span class="unit"> ({f.unit})</span>{/if}</label>
      {#if f.kind === 'choice'}
        <select {id} aria-describedby={hintId} value={(values[f.key] as string) ?? ''} onchange={(e) => setText(f.key, e.currentTarget.value)}>
          <option value="">Not set</option>
          {#each f.options ?? [] as o (o)}<option value={o}>{o}</option>{/each}
        </select>
      {:else if f.kind === 'number' || f.kind === 'integer' || f.kind === 'rating'}
        <input {id} type="number" min="0" step={f.kind === 'number' ? 'any' : '1'} aria-describedby={hintId} class:estimated={e !== null}
          placeholder={e ? `≈ ${e} estimate` : undefined}
          value={(values[f.key] as number | undefined) ?? ''} oninput={(e) => setNum(f.key, e.currentTarget.value)} />
      {:else if f.kind === 'date'}
        <input {id} type="date" aria-describedby={hintId} value={(values[f.key] as string) ?? ''} oninput={(e) => setText(f.key, e.currentTarget.value)} />
      {:else}
        <input {id} type="text" aria-describedby={hintId} value={(values[f.key] as string) ?? ''} oninput={(e) => setText(f.key, e.currentTarget.value)} />
      {/if}
    {/if}
    {#if f.help}<span class="hint" id={`${id}-hint`}>{f.help}</span>{/if}
    {#if e}<span class="hint est" id={`${id}-est`}>USDA estimate: about {e}{f.unit ? ` ${f.unit}` : ''}</span>{/if}
    {#if f.key === lastServing}
      <span class="hint" id={servingId}>Both come from the label's first line: Serving size 1/2 cup (130g).</span>
    {/if}
  </div>
{/snippet}

{#each sections as s (s.name)}
  {#if s.collapsed}
    {@const n = s.fields.filter((f) => est(f.key) !== null).length}
    <details class="section">
      <summary>{s.name}{#if n}<span class="unit"> ({n} USDA estimate{n === 1 ? '' : 's'} inside)</span>{/if}</summary>
      <div class="grid">{#each s.fields as f (f.key)}{@render fieldInput(f)}{/each}</div>
    </details>
  {:else}
    <fieldset class="section">
      <legend>{s.name}</legend>
      {#if s.name === LABEL_SECTION}
        <p class="hint">
          In the same order as the label, top to bottom.{#if s.fields.some((f) => est(f.key) !== null)}
            Grey boxes are USDA estimates; a figure you type from the label replaces one and shows plain.{/if}
        </p>
      {/if}
      <div class={s.name === LABEL_SECTION ? 'facts' : 'grid'}>{#each s.fields as f (f.key)}{@render fieldInput(f)}{/each}</div>
    </fieldset>
  {/if}
{/each}

<style>
  .section {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 1rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .field {
    margin-bottom: 0.75rem;
  }
  /* Label-style: name on the left, value on the right, one line each. */
  .facts {
    max-width: 30rem;
  }
  .facts .field {
    display: grid;
    grid-template-columns: 1fr 9rem;
    align-items: center;
    column-gap: 0.75rem;
    margin: 0;
    padding: 0.3rem 0 0.3rem calc(var(--indent) * 1.25rem);
    border-bottom: 1px solid var(--divider);
  }
  .facts .field.rule {
    border-bottom: 4px solid var(--text-muted);
  }
  .facts .field :global(input) {
    width: 100%;
  }
  .facts .field > :global(.hint) {
    grid-column: 1 / -1;
  }
  /* A USDA estimate: grey fill (author, 2026-12-05). Never color alone: the
     placeholder and the hint both say "estimate", which forced colors keep. */
  .estimated {
    background: var(--estimate-fill);
    --danger: var(--danger-on-estimate);
  }
  .estimated::placeholder {
    color: var(--text-muted);
    opacity: 1;
  }
  .unit {
    font-weight: 400;
    color: var(--text-muted);
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
</style>
