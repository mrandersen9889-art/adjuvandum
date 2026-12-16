<!--
  The rules that apply to a burner, each with its sources quoted word for word and their tier
  (Fuel & Heating › Safe combinations, author, 2026-12-10: tiered "like the Health section with the herbals").
-->
<script lang="ts">
  import type { SafetyLine } from '../api';

  let { lines }: { lines: SafetyLine[] } = $props();
  const WORD: Record<SafetyLine['verdict'], string> = { unsafe: 'Unsafe', check: 'Check first', caution: 'Condition', maker_indoor: 'Its maker' };
</script>

{#if lines.length}
  <ul class="lines">
    {#each lines as l (l.rule)}
      <li class={l.verdict}>
        {#if l.say}<span class="what">{WORD[l.verdict]}:</span> {l.say}{/if}
        {#if l.quotes.length}
          <ul class="quotes">
            {#each l.quotes as q, i (i)}
              <li><q>{q.quote}</q> <cite>({q.publisher}; Tier {q.tier})</cite></li>
            {/each}
          </ul>
        {:else}
          <span class="hint">No source on file.</span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .lines {
    list-style: none;
    padding: 0;
    margin: 0.25rem 0;
    font-weight: 400;
  }
  .lines > li {
    margin: 0.3rem 0;
  }
  .unsafe > .what {
    color: var(--danger);
    font-weight: 700;
  }
  .what {
    font-weight: 700;
  }
  .quotes {
    margin: 0.15rem 0 0;
    padding-left: 1.25rem;
    color: var(--text);
  }
  cite {
    font-style: normal;
    font-size: 0.85em;
  }
</style>
