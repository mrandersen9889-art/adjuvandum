<!--
  Tutorial (author, 2026-12-02; written 2026-12-04, last, as planned): a guided walk through the
  app, reached from the sidebar's lower-left corner, the bottom of the About page, and the
  first-launch welcome. Its lesson plan is the Menu map (author, 2026-12-03): the same stops, in
  the same order (mapStops). The tour opens each screen with a bar on top (TourBar); this page
  also gives every lesson in writing, by stage, so it can be read straight through.
-->
<script lang="ts">
  import { go } from '../stores/nav.svelte';
  import { menuMap, mapStops } from '../menuMap';
  import { LESSONS } from '../tutorial';
  import { tour, startTour, startTourAtSignIn } from '../stores/tour.svelte';
  import MenuIcon from '../components/MenuIcon.svelte';
  import SectionWhy from '../components/SectionWhy.svelte';
  import { practice, startPractice, leavePractice } from '../stores/practice.svelte';
  import { errorText } from '../api';
  import { startDrill } from '../stores/drill.svelte';

  async function tryStorm() {
    practiceErr = '';
    try {
      if (!practice.on) await startPractice();
      startDrill();
    } catch (e) {
      practiceErr = errorText(e);
    }
  }

  let practiceErr = $state('');
  async function tryPractice() {
    practiceErr = '';
    try {
      await startPractice();
    } catch (e) {
      practiceErr = errorText(e);
    }
  }

  const stages = menuMap();
  const all = mapStops();
  const indexOf = new Map(all.map((s, i) => [s.id, i]));
  const resume = tour.index > 0 ? all[tour.index] : null;
  const iconOf = (id: string) => (id === 'declare' ? 'emergency' : id);
</script>

<h1 id="screen-title" tabindex="-1">Tutorial</h1>

<section class="card" aria-labelledby="tut-h">
  <h2 id="tut-h"><MenuIcon name="tutorial" size={26} /> A walk through Adjuvandum</h2>
  <p>
    The tour goes through the app the way the sidebar runs and the work flows: <strong>Parameters</strong> (who you are and
    what you have), <strong>Assessment</strong> (how ready you are), <strong>Planning</strong> (what to do about it), then the
    reference shelf and the tools. Acting changes the facts, and the next assessment measures it.
  </p>
  <p>
    It begins at a practice sign-in screen, with a PIN it gives you, that explains signing in: several households on one
    computer, and moving to a new one. Then, at each of its {all.length} stops the tour opens the screen and puts a short lesson above it, with one thing to try.
    Then <strong>Next</strong> points at each part of that screen in turn, outlined, with why it is there, and moves on to
    the next stop after the last part (<strong>Skip</strong> moves on at once). The tour changes nothing in your household’s data, and it never declares
    an emergency or locks the app. Close it at any time; it will continue where you left off.
  </p>
  <div class="row">
    {#if resume}
      <button type="button" class="primary" onclick={() => startTour(tour.index)}>Continue the tour at {resume.title} (stop {tour.index + 1})</button>
      <button type="button" onclick={startTourAtSignIn}>Start again from the beginning</button>
    {:else}
      <button type="button" class="primary" onclick={startTourAtSignIn}>Start the tour</button>
    {/if}
    <button type="button" onclick={() => go('menumap')}>Open the Menu map</button>
  </div>
  <p class="hint">Anywhere in the app: <kbd>Ctrl+K</kbd> searches for a screen or action by name, and <kbd>Alt+←</kbd> goes back.</p>
</section>

<section class="card" aria-labelledby="tut-practice-h">
  <h2 id="tut-practice-h">A practice household (optional)</h2>
  <p>
    To try things without touching your own records: a made-up household of three, with some food, water, a stove and propane.
    Add, change and remove whatever you like. It is kept only in memory: leaving it, locking or closing the app throws it away,
    and your own household is back exactly as it was. Backups, pairing and sharing are off while it is open. You never need it;
    the tour works on your own household too.
  </p>
  <p>
    <strong>A practice storm:</strong> one winter storm, start to finish, with the practice family. Before: find what would
    fail, weigh the risk, make a goal and read the plan. During: declare it, cut rations, call in tiers, and see it pass.
    After: recovery, and ending it with a review of what changes. Each step shows a screen and outlines the part to look at;
    a step that changes something has its own button, and nothing happens until you press it.
  </p>
  {#if practiceErr}<p class="error" role="alert">{practiceErr}</p>{/if}
  <div class="row">
    <button type="button" class="primary" onclick={tryStorm}>Walk through a winter storm</button>
    {#if practice.on}
      <button type="button" onclick={leavePractice}>Leave practice</button>
    {:else}
      <button type="button" onclick={tryPractice}>Open the practice household</button>
    {/if}
  </div>
</section>

{#each stages as st, si (st.stage)}
  <section class="card" aria-labelledby={`tl-${si}`}>
    <h2 id={`tl-${si}`}>{st.stage}</h2>
    {#if st.note}<p class="hint">{st.note}</p>{/if}
    <ol class="lessons">
      {#each st.groups.flatMap((g) => g.stops) as s (s.id)}
        {@const i = indexOf.get(s.id) ?? 0}
        {@const l = LESSONS[s.id as keyof typeof LESSONS]}
        <li value={i + 1}>
          <h3><MenuIcon name={iconOf(s.id)} /> {s.title}</h3>
          <p>{l.text}</p>
          {#if l.tryThis}<p><strong>Try this:</strong> {l.tryThis}</p>{/if}
          <SectionWhy stop={s.id} />
          <button type="button" onclick={() => startTour(i)} aria-label={`Start the tour at ${s.title}`}>Start the tour here</button>
        </li>
      {/each}
    </ol>
  </section>
{/each}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .lessons {
    padding-left: 1.75rem;
    margin: 0;
  }
  .lessons li {
    padding: 0.5rem 0 0.75rem;
    border-bottom: 1px solid var(--divider);
  }
  .lessons li:last-child {
    border-bottom: none;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin: 0 0 0.25rem;
  }
  p {
    margin: 0.25rem 0 0.5rem;
  }
</style>
