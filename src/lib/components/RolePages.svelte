<!--
  Library › Skills and roles (author, 2026-11-30): a short page for each survival role, like a job
  description, with its ladder from a beginner's step to teaching others. Kept compact: each role is
  closed until opened. Built in src-tauri/src/careers/pages.rs from roles.json and role-paths.json.
-->
<script lang="ts">
  import { api, errorText, type RolePage } from '../api';
  import SkillNote from './SkillNote.svelte';

  let { onopen }: { onopen: (id: string, title: string) => void } = $props();

  let pages = $state<RolePage[]>([]);
  let err = $state('');
  let find = $state('');
  api.rolePages().then((p) => (pages = p)).catch((e) => (err = errorText(e)));

  const PHYSICAL: Record<string, string> = { none: 'Not physical', light: 'Light work', normal: 'Ordinary physical work', strong: 'Heavy physical work' };
  const shown = $derived.by(() => {
    const q = find.trim().toLowerCase();
    if (!q) return pages;
    return pages.filter((p) => [p.name, p.what, ...p.families, ...p.steps.flatMap((s) => [s.title, ...s.skills.map((k) => k.name)])].some((t) => t.toLowerCase().includes(q)));
  });
</script>

<section class="card" aria-labelledby="rp-h">
  <h2 id="rp-h">Skills and roles</h2>
  <p class="hint">
    Each role climbs four steps, one for each skill level: <strong>Novice → Practiced → Proficient → Can teach</strong>. A person reaches a step when
    they hold its skills at that level (Household › Skills). Open a role to see what is expected at each step.
  </p>
  <label class="find"><span>Find a role or skill</span><input type="search" bind:value={find} /></label>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#each shown as r (r.key)}
    <details class="role">
      <summary>
        <strong>{r.name}</strong>
        <span class="hint">{r.steps.map((s) => s.title).join(' → ')}</span>
        {#if r.takenBy.length}<span class="tag">{r.takenBy.map((t) => t.name).join(', ')}</span>{/if}
      </summary>
      <p>{r.what}</p>
      <p class="hint">From age {r.minAge} · {PHYSICAL[r.physical] ?? r.physical} · Needed in: {r.settings.join(', ')}</p>
      <ol class="ladder" aria-label={`${r.name}: the ladder`}>
        {#each r.steps as s (s.level)}
          <li>
            <h3>{s.level}. {s.title} <span class="lvl">{s.levelName}</span></h3>
            <p>{s.expected}</p>
            <p class="skills">
              {#each s.skills as k, i (k.name)}{i ? ' · ' : ''}<SkillNote name={k.name} open={onopen} />{#if k.holders.length}<span class="hint"> ({k.holders.join(', ')})</span>{/if}{/each}
            </p>
            {#if s.reachedBy.length}<p class="reached">Reached: {s.reachedBy.join(', ')}</p>{/if}
          </li>
        {/each}
      </ol>
      {#if r.takenBy.length}
        <p>
          {#each r.takenBy as t, i (t.name)}{i ? '; ' : ''}<strong>{t.name}</strong>: {t.step ?? 'not yet on the first step'}{t.next ? `, next ${t.next}` : ', the top step'}{/each}.
        </p>
      {/if}
      <p class="hint">Starter goals: {r.goals.join('; ')}.{r.tasks.length ? ` Routine: ${r.tasks.join('; ')}.` : ''}</p>
      {#if r.reading.length}
        <p class="hint">
          Read:
          {#each r.reading as b, i (b.id)}{i ? ', ' : ' '}<button type="button" class="linkish" onclick={() => onopen(b.id, b.title)}>{b.title}</button>{/each}
        </p>
      {/if}
    </details>
  {/each}
  {#if pages.length && shown.length === 0}<p>No role matches “{find}”.</p>{/if}
</section>

<style>
  .find {
    display: flex;
    flex-direction: column;
    max-width: 22rem;
    margin: 0.3rem 0 0.6rem;
  }
  .role {
    border-top: 1px solid var(--divider);
    padding: 0.4rem 0;
  }
  .role summary {
    cursor: pointer;
  }
  .role summary .hint {
    display: block;
    margin-left: 1.1rem;
  }
  .ladder {
    list-style: none;
    padding: 0;
    margin: 0.4rem 0;
  }
  .ladder li {
    border-left: 3px solid var(--divider);
    padding: 0.1rem 0 0.3rem 0.7rem;
    margin-bottom: 0.4rem;
  }
  .ladder h3 {
    font-size: 1rem;
    margin: 0;
  }
  .lvl {
    font-size: 0.75rem;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-left: 0.4rem;
  }
  .ladder p {
    margin: 0.1rem 0;
  }
  .reached {
    font-weight: 600;
  }
  .tag {
    font-size: 0.75rem;
    font-weight: 700;
    color: var(--accent);
    margin-left: 0.5rem;
  }
</style>
