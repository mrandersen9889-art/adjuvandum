<!--
  What they bring (2026-11-23): the survival roles a person's careers, skills
  and interests point to, across six settings from an inconvenience to
  starting over; the transferable skills to add (suggested, never added on
  their own); and their specialties to share with 1 to 3 others ("more hands,
  lighten the load": redundancy, not replacement).

  A household member takes a role up here (the Welcome and Orientation report
  flags a setting with no role, from age 6). Ages 4 and 5 get chores as
  encouragement. A contact's roles show what they could help with.

  Create Goal: new ground, strategic and finite. Create Task: keeping up what
  is within reach, tactical and recurring.
-->
<script lang="ts">
  import { api, errorText, today, type Bring, type RoleBook, type RoleFit, type Specialty } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { openGoals, openReport } from '../stores/nav.svelte';

  let { personId, personName, onchanged }: { personId: string; personName: string; onchanged?: () => void } = $props();

  let b = $state<Bring | null>(null);
  let book = $state<RoleBook | null>(null);
  let goalIds = $state<Record<string, string>>({});
  let taskNames = $state<string[]>([]);
  let err = $state('');
  let msg = $state('');
  export async function load() {
    try {
      const [x, bk, gs, ts] = await Promise.all([api.whatTheyBring(personId), api.roleBook(), api.goals(), api.tasks()]);
      b = x;
      book = bk;
      goalIds = Object.fromEntries(gs.filter((g) => g.status === 'active').map((g) => [g.title.toLowerCase(), g.id]));
      taskNames = ts.map((t) => t.name.toLowerCase());
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const suggested = $derived(b ? b.roles.filter((r) => r.taken || r.score >= 0.3) : []);
  const start = $derived(b && suggested.length < 2 ? b.roles.filter((r) => ['runner', 'caregiver', 'cook', 'water', 'grower'].includes(r.key) && !r.taken) : []);
  const shown = $derived([...suggested, ...start.filter((r) => !suggested.includes(r))]);
  const words = (letters: string) => letters.split('').map((l) => book?.interests.find(([x]) => x === l)?.[1].split(':')[0] ?? l).join(', ');
  const rungName = (n: number) => book?.rungs.find((r) => r.n === n)?.name ?? '';
  const roleName = (k: string) => b?.roles.find((r) => r.key === k)?.name ?? k;
  const in90 = () => {
    const d = new Date(`${today()}T12:00:00`);
    d.setDate(d.getDate() + 90);
    return today(d);
  };

  async function act(f: () => Promise<unknown>, done: string) {
    err = msg = '';
    try {
      await f();
      msg = done;
      announce(done);
      await load();
      onchanged?.();
    } catch (e) {
      err = errorText(e);
    }
  }
  const take = (r: RoleFit, on: boolean) =>
    act(() => api.takeRole(personId, r.key, on), on ? `${personName} has taken up the role of ${r.name.toLowerCase()}.` : `${personName} has set down the role of ${r.name.toLowerCase()}.`);
  const addSkill = (name: string, role: string) =>
    act(
      () => api.savePersonSkill({ personId, skill: name, level: 2, notes: `Suggested by their work, for the role of ${role.toLowerCase()}. Update the level once known.` }),
      `${name} added for ${personName} at Practiced.`,
    );
  async function createGoal(title: string, r: RoleFit | null, extra: { measure?: string; targetAmount?: number; targetUnit?: string; why?: string } = {}) {
    await act(async () => {
      const families = r?.families.length ? r.families.slice(0, 3) : await api.suggestFamilies(title).catch(() => []);
      await api.saveGoal(null, {
        title, kind: extra.measure ? 'skill' : 'other', maslowTier: 3, targetDate: in90(), resources: [], families, personIds: [personId],
        notes: r ? `For the role of ${r.name.toLowerCase()}.` : null, why: extra.why ?? null,
        measure: extra.measure ?? null, targetAmount: extra.targetAmount ?? null, targetUnit: extra.targetUnit ?? null,
      });
    }, `Goal created: ${title}, due in 90 days.`);
  }
  const createTask = (r: RoleFit) => {
    const t = r.tasks[0];
    return act(
      () => api.saveTask(null, { name: t.name, kind: t.kind, everyDays: t.everyDays, nextDue: today(), lines: [], families: r.families.slice(0, 3), notes: `${personName}, for the role of ${r.name.toLowerCase()}.` }),
      `Task created: ${t.name}.`,
    );
  };
  const shareTitle = (s: Specialty) => `Share ${s.skill.toLowerCase()}: give ${s.want} other${s.want === 1 ? '' : 's'} a working knowledge`;
  const sid = $derived(`wb-${personId}`);
</script>

<section class="wb" aria-labelledby={`${sid}-h`}>
  <h3 id={`${sid}-h`}>What {personName} brings</h3>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if !b || !book}
    <p role="status">Loading…</p>
  {:else if b.stage === 'none'}
    <p class="hint">{personName}{b.age != null ? ` is ${b.age}:` : ':'} too young for a role, loved and kept safe. Chores begin at 4, helper roles at 6.</p>
  {:else if b.stage === 'chores'}
    <p>Chores to encourage, as groundwork for growing up (never a flag):</p>
    <ul>{#each b.chores as c (c)}<li>{c}</li>{/each}</ul>
  {:else}
    <p class="hint">
      Usefulness empowers; idleness through despair and fear cripples. {b.member ? 'Take up a role for each setting, from an inconvenience to starting over.' : 'What they could help with, from their work and skills.'}
      {#if b.interests}Interests: <strong>{words(b.interests)}</strong> ({b.interestsFrom === 'pick' ? 'their own pick' : 'from their careers'}; change them under Career and work).{:else}No interests yet: choose them under Career and work.{/if}
      {#if b.stage === 'helper'}Helper roles for ages 6 to 13.{/if}
    </p>

    <h4>Roles</h4>
    <ul class="roles">
      {#each shown as r (r.key)}
        <li>
          <div class="rhead">
            <strong>{r.name}</strong>
            {#if r.taken}<span class="tag">Taken up</span>{/if}
            <span class="hint">{r.rungs.map(rungName).join(', ')}</span>
          </div>
          <details>
            <summary>About this role{r.why.length ? `: ${r.why[0]}` : ''}</summary>
            <p>{r.what}</p>
            {#if r.why.length > 1}<p class="hint">{r.why.slice(1).join(' · ')}</p>{/if}
          </details>
          {#if b.member}
            <div class="acts">
              {#if r.taken}<button type="button" onclick={() => take(r, false)} aria-label={`Set down the role of ${r.name} for ${personName}`}>Set down</button>
              {:else}<button type="button" onclick={() => take(r, true)} aria-label={`Take up the role of ${r.name} for ${personName}`}>Take up</button>{/if}
              {#if r.goals[0]}
                {#if goalIds[r.goals[0].toLowerCase()]}
                  <button type="button" class="linkish" onclick={() => openGoals(goalIds[r.goals[0].toLowerCase()])}>Open the goal</button>
                {:else}
                  <button type="button" onclick={() => createGoal(r.goals[0], r)} aria-label={`Create Goal: ${r.goals[0]}`}>Create Goal</button>
                {/if}
              {/if}
              {#if r.tasks[0] && !taskNames.includes(r.tasks[0].name.toLowerCase())}
                <button type="button" onclick={() => createTask(r)} aria-label={`Create Task: ${r.tasks[0].name}`}>Create Task</button>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>

    {#if b.member}
      <table class="data rungs">
        <caption>Roles by setting</caption>
        <thead><tr><th scope="col">Setting</th><th scope="col">Roles</th></tr></thead>
        <tbody>
          {#each b.byRung as [n, keys] (n)}
            <tr><th scope="row">{rungName(n)}</th><td>{keys.length ? keys.map(roleName).join(', ') : '—'}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if b.skills.length}
      <h4>Skills their work transfers</h4>
      <ul>
        {#each b.skills as s (s.name)}
          <li>{s.name} <span class="hint">({s.family}; for the role of {s.role.toLowerCase()})</span> <button type="button" onclick={() => addSkill(s.name, s.role)} aria-label={`Add ${s.name} for ${personName}`}>Add</button></li>
        {/each}
      </ul>
    {/if}

    {#if b.member && b.specialties.length}
      <h4>Share your specialty</h4>
      <p class="hint">A working knowledge (Practiced) for {b.shareWant} other{b.shareWant === 1 ? '' : 's'} in the household, extended family or close friends: redundancy, not replacement. More hands lighten the load.</p>
      <ul>
        {#each b.specialties as s (s.skill)}
          <li>
            {s.skill}: known by {s.others.length ? s.others.join(', ') : 'no one else'} ({s.others.length} of {s.want})
            {#if s.others.length < s.want}
              {#if goalIds[shareTitle(s).toLowerCase()]}
                <button type="button" class="linkish" onclick={() => openGoals(goalIds[shareTitle(s).toLowerCase()])}>Open the goal</button>
              {:else}
                <button type="button" onclick={() => createGoal(shareTitle(s), null, { measure: s.measure, targetAmount: s.want, targetUnit: 'people', why: 'More hands lighten the load.' })} aria-label={`Create Goal: ${shareTitle(s)}`}>Create Goal</button>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <p class="hint">
      A goal is new ground, strategic and finite; a task keeps up what is within reach, tactical and recurring.
      <button type="button" class="linkish" onclick={() => openReport('orientation')}>Welcome and Orientation report</button>
    </p>
  {/if}
  {#if msg}<p class="okmsg" role="status">{msg}</p>{/if}
</section>

<style>
  .roles {
    list-style: none;
    padding: 0;
  }
  .roles > li {
    border-top: 1px solid var(--divider);
    padding: 0.4rem 0;
  }
  .rhead {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.8rem;
    align-items: baseline;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 0.3rem;
  }
  .rungs {
    margin: 0.6rem 0;
  }
  h4 {
    margin: 0.8rem 0 0.3rem;
  }
</style>
