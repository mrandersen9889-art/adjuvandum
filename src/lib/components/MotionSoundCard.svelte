<!--
  Settings › Motion and sound (Phase 10). Action sounds on or off and their volume,
  a sample, and whether motion and sound are resting because Windows asked for reduced
  motion or battery saver is on.
-->
<script lang="ts">
  import { prefs, setSound, setVolume } from '../stores/prefs.svelte';
  import { motion } from '../stores/motion.svelte';
  import { play } from '../sound';

  const resting = $derived(motion.reduce ? 'Windows asks for reduced motion' : motion.saver ? 'Windows battery saver is on' : '');
</script>

<section class="card" aria-labelledby="ms-h">
  <h2 id="ms-h">Motion and sound</h2>
  <p class="hint">
    In everyday use, screens move a little and actions make a short sound: a tick when something is saved, two rising
    notes when a task or chore is done, two falling notes when something critical needs attention. Emergency mode is
    always still, with one chime for critical items.
  </p>
  {#if resting}
    <p role="status"><strong>Resting now:</strong> {resting}, so motion and sounds are off until it changes.</p>
  {/if}
  <div class="field">
    <label class="check"><input type="checkbox" checked={prefs.sound} onchange={(e) => setSound(e.currentTarget.checked)} /> Action sounds</label>
  </div>
  <div class="field">
    <label for="ms-vol">Volume: <output for="ms-vol">{prefs.volume}%</output></label>
    <input id="ms-vol" type="range" min="0" max="100" step="10" value={prefs.volume} disabled={!prefs.sound} aria-valuetext="{prefs.volume} percent"
      oninput={(e) => setVolume(Number(e.currentTarget.value))} onchange={() => play('done', true)} />
  </div>
  <div class="row">
    <button type="button" onclick={() => play('save', true)} disabled={!prefs.sound}>Play: saved</button>
    <button type="button" onclick={() => play('done', true)} disabled={!prefs.sound}>Play: done</button>
    <button type="button" onclick={() => play('alert', true)} disabled={!prefs.sound}>Play: needs attention</button>
  </div>
</section>

<style>
  input[type='range'] {
    width: 100%;
    max-width: 24rem;
  }
</style>
