<!--
  Settings › Thresholds (batch A): the lines the app draws that the household
  may change. Each shows its default and why; the full list, fixed ones
  included, is the "Judgments and thresholds" report.
-->
<script lang="ts">
  import { api, errorText, type Threshold } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let list = $state<Threshold[]>([]);
  let draft = $state<Record<string, string>>({});
  let msg = $state('');
  let err = $state('');
  const fill = (l: Threshold[]) => {
    list = l;
    draft = Object.fromEntries(l.map((t) => [t.key, String(t.value)]));
  };
  api.thresholds().then(fill).catch((e) => (err = errorText(e)));

  async function save(t: Threshold, reset = false) {
    msg = err = '';
    try {
      const v = reset ? null : Number(draft[t.key]);
      if (v !== null && !Number.isFinite(v)) throw `${t.name}: enter a number.`;
      fill(await api.setThreshold(t.key, v));
      msg = reset ? `${t.name}: back to ${t.default} ${t.unit}.` : `${t.name}: ${v} ${t.unit}.`;
      announce(msg);
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

<section class="card" aria-labelledby="thr-h">
  <h2 id="thr-h">Thresholds</h2>
  <p class="hint">The lines the app draws when it says "too few backups" or "too many in charge". Change them to fit your household; every value, and where it comes from, is in the <button type="button" class="linkish" onclick={() => go('reports')}>Judgments and thresholds report</button>.</p>
  {#each list.filter((t) => t.editable) as t (t.key)}
    <div class="thr">
      <label for={`thr-${t.key}`}>{t.name} ({t.unit})</label>
      <div class="row">
        <input id={`thr-${t.key}`} type="number" min={t.min} max={t.max} step="any" bind:value={draft[t.key]} aria-describedby={`thr-${t.key}-h`} />
        <button type="button" onclick={() => save(t)} aria-label={`Save ${t.name}`}>Save</button>
        {#if t.value !== t.default}<button type="button" onclick={() => save(t, true)} aria-label={`Back to the default for ${t.name}`}>Back to {t.default}</button>{/if}
      </div>
      <span class="hint" id={`thr-${t.key}-h`}>Default {t.default}; from {t.min} to {t.max}. {t.why}</span>
    </div>
  {/each}
  {#if msg}<p class="success" role="status">{msg}</p>{/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

<style>
  .thr {
    margin: 0.7rem 0;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .thr input {
    width: 7rem;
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
