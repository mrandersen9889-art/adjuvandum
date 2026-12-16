<!--
  What Lifelines and Pathways each measure, and how they differ (author, 2026-12-03: "I remain
  a little confused what the difference is"). Shown at the top of Readiness › Lifelines and
  › Pathways in full, and on the Dashboard's two cards in one line.

  Lifelines: how LONG the household's own stock keeps each of FEMA's seven Community
  Lifelines going (spec: "Test Run and the dashboard group needs by FEMA's seven Community
  Lifelines"). Pathways: how MANY independent ways each need is met (spec, Systems Thinking:
  "every independent way it is met (stored, produced, skill, community, grid)").
-->
<script lang="ts">
  let { kind, short = false }: { kind: 'lifelines' | 'pathways'; short?: boolean } = $props();
</script>

{#if short}
  <p class="hint">
    {#if kind === 'lifelines'}
      How <strong>long</strong> what you have lasts, for each of FEMA's seven lifelines.
    {:else}
      How <strong>many</strong> separate ways each need is met: stock, what you produce, skills, community, the grid.
    {/if}
  </p>
{:else}
  <div class="note" role="note" aria-label={kind === 'lifelines' ? 'What lifelines measure' : 'What pathways measure'}>
    {#if kind === 'lifelines'}
      <p>
        <strong>Lifelines measure how long.</strong> FEMA's seven Community Lifelines are the services every community
        needs to keep running: safety and security; food, water and shelter; health and medical; energy;
        communications; transportation; and hazardous materials. Each card below shows how many days the household's
        own stock keeps that lifeline going, set by the critical item that runs out first.
      </p>
    {:else}
      <p>
        <strong>Pathways measure how many ways.</strong> A pathway is one independent way of meeting a need: stock on
        hand, something you produce (a well, a garden), a skill someone holds, the community (a neighbor, the parish),
        or the grid. A need met only one way fails the moment that way fails, however much of it you hold. Each card
        below scores a need by how many independent pathways it has.
      </p>
    {/if}
    <p class="diff">
      <strong>The difference:</strong> 30 days of bottled water is a long lifeline but a single pathway. Add a rain barrel
      (produced) and a neighbor with a well (community), and water has three pathways, even if the days stay the same. Lifelines ask
      <em>how much</em>; pathways ask <em>how many ways</em>. Both matter.
    </p>
  </div>
{/if}

<style>
  .note {
    border-left: 0.3rem solid var(--accent);
    padding: 0.1rem 0 0.1rem 0.8rem;
    margin-bottom: 1.25rem;
  }
  .note p {
    margin: 0.3rem 0;
  }
</style>
