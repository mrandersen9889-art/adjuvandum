<!--
  Practice logs (spec: Reference library, "Teaching"). Log a hands-on session
  against a guide's practice checklist; a household member at "Can teach"
  signs it off, and the learner moves up one skill level. Nobody signs off
  their own practice, and every checklist step must be done first.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, errorText, eventStamp, today, type GuideRow, type Person, type PracticeRow } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { guides, startGuideId = null }: { guides: GuideRow[]; startGuideId?: string | null } = $props();

  const LEVELS = ['Novice', 'Practiced', 'Proficient', 'Can teach'];
  let logs = $state<PracticeRow[]>([]);
  let people = $state<Person[]>([]);
  let error = $state('');

  async function load() {
    try {
      [logs, people] = await Promise.all([api.practiceLogs(), api.household()]);
    } catch (e) {
      error = errorText(e);
    }
  }
  load();

  // ----- new session -----
  let personId = $state('');
  let guideId = $state<string>(untrack(() => startGuideId) ?? '');
  let skill = $state('');
  let on = $state(today());
  let minutes = $state<number | null>(null);
  let done = $state<string[]>([]);
  let notes = $state('');
  let checklist = $state<string[]>([]);
  let formErr = $state<string[]>([]);

  const teaching = $derived(guides.filter((g) => g.skillName));
  $effect(() => {
    const id = guideId;
    done = [];
    if (!id) return void (checklist = []);
    const row = guides.find((g) => g.id === id);
    if (row?.skillName) skill = row.skillName;
    api.guide(id).then((g) => (checklist = g.practiceChecklist)).catch(() => (checklist = []));
  });

  async function logIt() {
    formErr = [];
    if (!personId) formErr.push('Choose who practiced.');
    if (!skill.trim()) formErr.push('Name the skill.');
    if (formErr.length) return;
    try {
      await api.logPractice({ personId, skill, guideId: guideId || null, practicedOn: on, minutes, stepsDone: done, notes: notes || null });
      announce('Practice logged.');
      notes = '';
      done = [];
      minutes = null;
      await load();
    } catch (e) {
      formErr = [errorText(e)];
    }
  }

  // ----- sign-off -----
  let signer = $state<Record<string, string>>({});
  let signErr = $state<Record<string, string>>({});
  async function signOff(r: PracticeRow) {
    signErr[r.id] = '';
    const by = signer[r.id];
    if (!by) return void (signErr[r.id] = 'Choose who is signing off.');
    try {
      const level = await api.signOffPractice(r.id, by);
      announce(`${r.person} is now ${LEVELS[level - 1]} in ${r.skill}.`);
      await load();
    } catch (e) {
      signErr[r.id] = errorText(e);
    }
  }
</script>

<section aria-labelledby="pr-new-h">
  <h2 id="pr-new-h">Log a practice session</h2>
  <div class="grid">
    <div class="field">
      <label for="pr-who">Who practiced</label>
      <select id="pr-who" bind:value={personId}>
        <option value="">Choose…</option>
        {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </div>
    <div class="field">
      <label for="pr-guide">Guide (optional)</label>
      <select id="pr-guide" bind:value={guideId}>
        <option value="">No guide</option>
        {#each teaching as g (g.id)}<option value={g.id}>{g.title}</option>{/each}
      </select>
    </div>
    <div class="field"><label for="pr-skill">Skill</label><input id="pr-skill" type="text" bind:value={skill} /></div>
    <div class="field"><label for="pr-on">Date</label><input id="pr-on" type="date" bind:value={on} /></div>
    <div class="field"><label for="pr-min">Minutes</label><input id="pr-min" type="number" min="0" bind:value={minutes} /></div>
  </div>
  {#if checklist.length}
    <fieldset>
      <legend>Practice checklist: what was done</legend>
      {#each checklist as step (step)}
        <label class="check"><input type="checkbox" value={step} bind:group={done} /> {step}</label>
      {/each}
    </fieldset>
  {/if}
  <div class="field"><label for="pr-notes">Notes</label><textarea id="pr-notes" rows="2" bind:value={notes}></textarea></div>
  {#if formErr.length}<ul class="error-list" role="alert">{#each formErr as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
  <button type="button" class="primary" onclick={logIt}>Log practice</button>
</section>

<section aria-labelledby="pr-log-h">
  <h2 id="pr-log-h">Practice log</h2>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if logs.length === 0}
    <p class="hint">No practice logged yet.</p>
  {:else}
    <ul class="logs">
      {#each logs as r (r.id)}
        <li>
          <p>
            <strong>{r.person}</strong>, {r.skill}, {eventStamp(r.practicedOn, r.recordedAt)}{r.minutes != null ? ` · ${r.minutes} min` : ''}{r.guide ? ` · ${r.guide}` : ''}
            {#if r.checklist.length}<span class="hint"> · {r.stepsDone.length} of {r.checklist.length} steps</span>{/if}
          </p>
          {#if r.notes}<p class="hint">{r.notes}</p>{/if}
          {#if r.signedOffBy}
            <p class="cue good">Signed off by {r.signedOffBy} on {r.signedOffAt}: {r.levelBefore ? LEVELS[r.levelBefore - 1] : 'Level not set'} → {LEVELS[(r.levelAfter ?? 1) - 1]}</p>
          {:else}
            <div class="row">
              <label for="so-{r.id}">Signed off by</label>
              <select id="so-{r.id}" bind:value={signer[r.id]}>
                <option value="">Choose…</option>
                {#each people.filter((p) => p.id !== r.personId) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
              </select>
              <button type="button" onclick={() => signOff(r)}>Sign off<span class="sr-only">: {r.person}, {r.skill}</span></button>
            </div>
            {#if signErr[r.id]}<p class="error" role="alert">{signErr[r.id]}</p>{/if}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(13rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.25rem;
  }
  textarea {
    width: 100%;
    max-width: 40rem;
  }
  .logs {
    list-style: none;
    padding: 0;
  }
  .logs li {
    border-bottom: 1px solid var(--divider);
    padding: 0.5rem 0;
  }
  .logs p {
    margin: 0.2rem 0;
  }
  .error-list {
    list-style: none;
    padding: 0;
  }
</style>
