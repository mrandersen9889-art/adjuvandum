<!--
  Shows text as QR codes for the other laptop's camera (Phase 9, a backup to
  Bluetooth). One code for a card; a short loop for a package. The loop turns by
  itself, except in Emergency mode or when the system asks for reduced motion
  (no animation there): then Next and Previous turn it.
-->
<script lang="ts">
  import { frames, svg, type QrKind } from '../qr';
  import { emergency } from '../stores/emergency.svelte';

  let { text, kind, label }: { text: string; kind: QrKind; label: string } = $props();

  const list = $derived(frames(text, kind));
  let i = $state(0);
  let pic = $state('');
  let playing = $state(true);
  const still = $derived(
    emergency.open || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches),
  );

  $effect(() => {
    const f = list[Math.min(i, list.length - 1)];
    svg(f).then((s) => (pic = s));
  });
  // Turn the loop about twice a second, only while shown (no timer otherwise).
  $effect(() => {
    if (list.length < 2 || still || !playing) return;
    const t = setInterval(() => (i = (i + 1) % list.length), 600);
    return () => clearInterval(t);
  });
</script>

<div class="qr">
  <!-- The SVG is drawn here from our own text by the bundled qrcode library. -->
  <div class="pic" role="img" aria-label={`${label}: code ${i + 1} of ${list.length}`}>{@html pic}</div>
  <p class="cap">
    {label}{list.length > 1 ? ` · code ${i + 1} of ${list.length}` : ''}
  </p>
  {#if list.length > 1}
    <div class="row">
      <button type="button" onclick={() => (i = (i - 1 + list.length) % list.length)}>Previous</button>
      {#if !still}<button type="button" onclick={() => (playing = !playing)}>{playing ? 'Pause' : 'Play'}</button>{/if}
      <button type="button" onclick={() => (i = (i + 1) % list.length)}>Next</button>
    </div>
    <p class="hint">Hold this screen toward their camera. The codes can be read in any order.</p>
  {/if}
</div>

<style>
  .qr {
    margin: 0.5rem 0;
  }
  .pic {
    width: min(22rem, 90vw);
    background: #fff;
    padding: 0.5rem;
    border-radius: 0.3rem;
  }
  .pic :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  .row {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }
</style>
