<!--
  A person's skills, from their profile: how many, and a link to the Skills screen with that person chosen,
  where each skill is added and leveled (audit P2, author 2026-12-11: "Make sure the Skills hyperlink is clearly
  seen (yellow, bold font style)"). Yellow is backed by the words, never alone; high contrast uses Mark colors.
  The same link opens a person's Medicines (flowchart gap, 2026-12-15): `to="medicines"`.
-->
<script lang="ts">
  import { openMedicines, openSkills } from '../stores/nav.svelte';
  let { personId, name, count, to = 'skills' }: { personId: string | null; name: string; count: number; to?: 'skills' | 'medicines' } = $props();
  const who = $derived(name.trim() || 'this person');
  const label = $derived(to === 'skills' ? 'Skills' : 'Medicines');
  const shown = $derived(to === 'medicines' && count === 0 ? 'none yet' : String(count));
</script>

<p class="skills-line">
  <button type="button" class="skills-link" onclick={() => (to === 'skills' ? openSkills(personId) : openMedicines(personId))} aria-label={`${label}: ${shown} for ${who} on the ${label} screen. Open it.`}>
    {label}: {shown} on the {label} screen ›
  </button>
</p>

<style>
  .skills-line {
    margin: 0.4rem 0;
  }
  .skills-link {
    background: #e6ff00;
    color: #000;
    font-weight: 800;
    border: 2px solid #000;
    border-radius: 4px;
    padding: 0.2rem 0.6rem;
    text-decoration: underline;
    cursor: pointer;
  }
  .skills-link:focus-visible {
    outline: 3px solid #000;
    outline-offset: 2px;
  }
  @media (forced-colors: active) {
    .skills-link {
      background: Mark;
      color: MarkText;
      border-color: MarkText;
      forced-color-adjust: none;
    }
  }
</style>
