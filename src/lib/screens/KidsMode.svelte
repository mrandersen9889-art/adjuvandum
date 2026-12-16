<!--
  Kids' corner (spec: "Kids' view"; Phase 10; author 2026-12-02: one screen for all the
  children, opened from the sidebar, taking over the whole window). Each child under 14
  has a column: their own chores and skills in large tiles with pictures. They can mark
  their chore done and say they practiced; nothing else. No sidebar, no search, no
  settings. A grown-up's PIN leaves it. Weapons, chemicals and medicine never appear
  (the backend leaves them out).
-->
<script lang="ts">
  import { api, errorText, type KidsPage, type Status } from '../api';
  import KidIcon from '../components/KidIcon.svelte';
  import PinField from '../components/PinField.svelte';
  import { announce } from '../stores/announce.svelte';

  let { onleft }: { onleft: (s: Status) => void } = $props();

  let kids = $state<KidsPage[] | null>(null);
  let error = $state('');
  let cheer = $state<{ who: string; text: string } | null>(null);
  /** A burst of stars when a chore is done (rests under reduce motion, battery saver). */
  let burst = $state<{ who: string; n: number } | null>(null);
  const RAYS = Array.from({ length: 12 }, (_, i) => i * 30);
  api.kidsPage().then((p) => (kids = p)).catch((e) => (error = errorText(e)));

  const STARS = [1, 2, 3, 4];

  async function done(k: KidsPage, id: string, name: string) {
    error = '';
    cheer = null;
    try {
      kids = await api.kidsChoreDone(k.personId, id);
      cheer = { who: k.personId, text: `Done: ${name}. Thank you, ${k.name}!` };
      burst = { who: k.personId, n: Date.now() };
      announce(cheer.text);
    } catch (e) {
      error = errorText(e);
    }
  }
  async function practiced(k: KidsPage, skill: string) {
    error = '';
    cheer = null;
    try {
      kids = await api.kidsPracticed(k.personId, skill);
      cheer = { who: k.personId, text: `${k.name} practiced ${skill} today. Keep going!` };
      announce(cheer.text);
    } catch (e) {
      error = errorText(e);
    }
  }

  function when(c: KidsPage['chores'][number]): string {
    if (c.doneToday) return 'Done today';
    if (c.overdue) return 'Late: do it today';
    if (c.due) return 'Today';
    if (c.nextDue) return `Next: ${new Date(c.nextDue + 'T12:00').toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' })}`;
    return 'When it is needed';
  }
  const left = (k: KidsPage) => k.chores.filter((c) => !c.doneToday && (c.due || c.overdue)).length;

  // ----- a grown-up leaves
  let leaving = $state(false);
  let pin = $state('');
  let leaveErr = $state('');
  async function leave(e: SubmitEvent) {
    e.preventDefault();
    leaveErr = '';
    try {
      const s = await api.kidsLeave(pin);
      pin = '';
      onleft(s);
    } catch (err) {
      leaveErr = errorText(err);
      pin = '';
    }
  }
</script>

<main class="kids">
  <h1 id="screen-title" tabindex="-1">Kids' corner</h1>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if kids}
    {#if kids.length === 0}
      <p class="empty">No one in the household is under 14 right now.</p>
    {/if}
    <div class="children" style:--cols={Math.min(kids.length, 3)}>
      {#each kids as k (k.personId)}
        <section class="child" aria-labelledby={`kid-${k.personId}`}>
          <h2 id={`kid-${k.personId}`}>{k.name}</h2>
          <p class="sum">{left(k) === 0 ? 'All done for today!' : `${left(k)} ${left(k) === 1 ? 'chore' : 'chores'} for today`}</p>
          {#if cheer && cheer.who === k.personId}<p class="cheer">{cheer.text}</p>{/if}
          {#if burst && burst.who === k.personId}
            {#key burst.n}
              <div class="burst" aria-hidden="true">{#each RAYS as a (a)}<span style:--a={`${a}deg`}><KidIcon name="star" size={20} /></span>{/each}</div>
            {/key}
          {/if}

          <h3>Chores</h3>
          {#if k.chores.length === 0}
            <p class="empty">No chores yet. A grown-up can give you one on the Tasks page.</p>
          {/if}
          <ul class="tiles">
            {#each k.chores as c (c.id)}
              <li class="tile" class:late={c.overdue} class:finished={c.doneToday}>
                <KidIcon name={c.doneToday ? 'done' : c.kind} />
                <p class="what">{c.name}</p>
                <p class="when">{when(c)}</p>
                {#if !c.doneToday}
                  <button type="button" class="primary big" onclick={() => done(k, c.id, c.name)} aria-label={`${k.name}: I did it: ${c.name}`}>I did it!</button>
                {/if}
              </li>
            {/each}
          </ul>

          <h3>Skills</h3>
          {#if k.skills.length === 0}
            <p class="empty">No skills yet. Ask a grown-up which one to learn first.</p>
          {/if}
          <ul class="tiles">
            {#each k.skills as s (s.skill)}
              <li class="tile">
                <KidIcon name="leaf" />
                <p class="what">{s.skill}</p>
                <p class="stars" aria-label={`Level ${s.level} of 4: ${s.levelName}`}>
                  {#each STARS as n (n)}<span class:on={n <= s.level}><KidIcon name="star" size={22} /></span>{/each}
                  <span class="lvl">{s.levelName}</span>
                </p>
                {#if s.start}<p class="try"><strong>Try this:</strong> {s.start}</p>{/if}
                {#if s.practicedToday}
                  <p class="when">Practiced today</p>
                {:else}
                  <button type="button" class="big" onclick={() => practiced(k, s.skill)} aria-label={`${k.name}: I practiced ${s.skill} today`}>I practiced today</button>
                {/if}
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
  {:else if !error}
    <p class="sr-only" role="status">Loading</p>
  {/if}

  <footer>
    {#if !leaving}
      <button type="button" onclick={() => (leaving = true)}><KidIcon name="lock" size={20} /> Grown-ups: leave Kids' corner</button>
    {:else}
      <form onsubmit={leave} aria-label="Leave Kids' corner">
        <PinField id="kids-pin" label="Grown-up's PIN" bind:value={pin} autofocus />
        {#if leaveErr}<p class="error" role="alert">{leaveErr}</p>{/if}
        <div class="row">
          <button type="submit" class="primary">Leave Kids' corner</button>
          <button type="button" onclick={() => ((leaving = false), (pin = ''), (leaveErr = ''))}>Stay</button>
        </div>
      </form>
    {/if}
  </footer>
</main>

<style>
  .kids {
    max-width: 110rem;
    margin: 0 auto;
    padding: 1.5rem 2rem 3rem;
    font-size: 1.25rem;
  }
  h1 {
    font-size: 2.6rem;
  }
  .children {
    display: grid;
    grid-template-columns: repeat(var(--cols, 1), minmax(min(18rem, 100%), 1fr));
    gap: 1.5rem;
    align-items: start;
  }
  @media (max-width: 60rem) {
    .children {
      grid-template-columns: 1fr;
    }
  }
  .child {
    position: relative;
  }
  .burst {
    position: absolute;
    top: 4.5rem;
    left: 50%;
    width: 0;
    height: 0;
    pointer-events: none;
  }
  .burst span {
    position: absolute;
    color: var(--ok);
    opacity: 0;
    animation: kid-ray 1.1s cubic-bezier(0.15, 0.7, 0.3, 1) both;
  }
  .burst span:nth-child(odd) {
    color: var(--accent);
  }
  @keyframes kid-ray {
    0% { opacity: 1; transform: rotate(var(--a)) translateY(0) scale(0.4); }
    70% { opacity: 1; }
    100% { opacity: 0; transform: rotate(var(--a)) translateY(-7rem) scale(1.2); }
  }
  :global(html[data-calm='on']) .burst,
  :global(html[data-emergency='on']) .burst {
    display: none;
  }
  .child {
    background: var(--surface-2);
    border-radius: 1rem;
    padding: 1rem 1.25rem 1.5rem;
    border-top: 0.5rem solid var(--accent);
  }
  .child h2 {
    font-size: 2rem;
    margin: 0.2rem 0 0;
  }
  .sum {
    margin: 0 0 0.5rem;
    font-weight: 700;
    color: var(--text-muted);
  }
  h3 {
    font-size: 1.45rem;
    margin: 1.2rem 0 0.5rem;
  }
  .tiles {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(13rem, 100%), 1fr));
    gap: 0.8rem;
  }
  .tile {
    background: var(--surface);
    border: 2px solid var(--divider);
    border-radius: 0.8rem;
    padding: 1rem;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.4rem;
    color: var(--accent);
  }
  .tile.late {
    border-color: var(--danger);
  }
  .tile.finished {
    color: var(--ok);
  }
  .what {
    font-weight: 700;
    font-size: 1.35rem;
    margin: 0;
    color: var(--text);
  }
  .when,
  .try,
  .lvl {
    margin: 0;
    color: var(--text-muted);
  }
  .try {
    font-size: 1.05rem;
  }
  .stars {
    display: flex;
    align-items: center;
    gap: 0.15rem;
    margin: 0;
  }
  .stars span {
    color: var(--divider);
  }
  .stars span.on {
    color: var(--accent);
  }
  .lvl {
    margin-left: 0.5rem;
  }
  button.big {
    font-size: 1.2rem;
    padding: 0.6rem 1.2rem;
    margin-top: auto;
  }
  .cheer {
    font-size: 1.4rem;
    font-weight: 700;
    color: var(--ok);
  }
  .empty {
    color: var(--text-muted);
  }
  footer {
    margin-top: 3rem;
    font-size: 1rem;
  }
  footer button {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
</style>
