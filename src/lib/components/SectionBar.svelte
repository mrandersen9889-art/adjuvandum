<!--
  "On this screen": the sections of whatever screen is showing, each a link that opens it
  and jumps there, with Open all and Fold all (author, 2026-11-22 batch H(b); built
  2026-12-03). The sections themselves get their Fold/Open buttons from src/lib/sections.ts.

  It watches the screen for new content (a tab changed, a list loaded) with a
  MutationObserver: Windows-style notification, no timer and no polling. Shown when a
  screen has three sections or more.
-->
<script lang="ts">
  import { findSections, prepareSections, rememberFold, setFolded, type FoundSection } from '../sections';
  import { emergency } from '../stores/emergency.svelte';

  let { root, screen }: { root: HTMLElement | undefined; screen: string } = $props();

  let sections = $state.raw<FoundSection[]>([]);
  let signature = '';

  function scan() {
    if (!root) return;
    const found = findSections(root);
    prepareSections(screen, found, (s, folded) => rememberFold(screen, s.title, folded));
    // The live elements, for the links and buttons: a section can be redrawn under the same name.
    live = found;
    const sig = found.map((s) => `${s.id}|${s.title}`).join('\n');
    if (sig !== signature) {
      signature = sig;
      sections = found;
    }
  }
  let live: FoundSection[] = [];
  const liveOf = (s: FoundSection) => live.find((x) => x.id === s.id) ?? s;

  $effect(() => {
    const el = root;
    void screen;
    if (!el) return;
    signature = '';
    sections = [];
    let queued = false;
    let gone = false;
    const later = typeof requestAnimationFrame === 'function' ? requestAnimationFrame : (f: () => void) => setTimeout(f, 0);
    const obs = new MutationObserver(() => {
      if (queued) return;
      queued = true;
      later(() => {
        queued = false;
        if (!gone) scan();
      });
    });
    obs.observe(el, { childList: true, subtree: true });
    scan();
    return () => {
      gone = true;
      obs.disconnect();
    };
  });

  function jump(e: MouseEvent, shown: FoundSection) {
    const s = liveOf(shown);
    e.preventDefault();
    setFolded(s, false);
    rememberFold(screen, s.title, false);
    s.heading.scrollIntoView?.({ block: 'start', behavior: 'auto' });
    if (!s.heading.hasAttribute('tabindex')) s.heading.setAttribute('tabindex', '-1');
    s.heading.focus();
  }

  function all(folded: boolean) {
    for (const s of live) {
      setFolded(s, folded);
      rememberFold(screen, s.title, folded);
    }
  }
</script>

{#if sections.length >= 3}
  <nav class="secbar" aria-label="Sections on this screen">
    <span class="lead">On this screen:</span>
    <ul>
      {#each sections as s (s.id)}
        <li><a href={`#${s.id}`} aria-label={`Jump to ${s.title}`} onclick={(e) => jump(e, s)}>{s.title}</a></li>
      {/each}
    </ul>
    {#if !emergency.open}
      <span class="all">
        <button type="button" class="link" onclick={() => all(false)}>Open all</button>
        <button type="button" class="link" onclick={() => all(true)}>Fold all</button>
      </span>
    {/if}
  </nav>
{/if}

<style>
  .secbar {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.25rem 0.75rem;
    font-size: 0.9rem;
    border-bottom: 1px solid var(--divider);
    padding-bottom: 0.5rem;
    margin: -0.75rem 0 1rem;
  }
  .lead {
    color: var(--text-muted);
  }
  ul {
    display: contents;
    list-style: none;
  }
  li {
    display: inline;
  }
  .all {
    margin-left: auto;
    display: flex;
    gap: 0.75rem;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
  }
</style>
