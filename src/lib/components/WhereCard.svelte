<!--
  Settings › Where we live (user, 2026-11-24): the home ZIP asked at setup, to
  change after a move; and the temporary ZIP set in Bug Out while on the move.
-->
<script lang="ts">
  import { api, errorText, type Whereabouts } from '../api';
  import { announce } from '../stores/announce.svelte';
  import ZipField from './ZipField.svelte';

  let where = $state<Whereabouts | null>(null);
  let zip = $state('');
  let msg = $state('');
  let err = $state('');
  async function load() {
    where = await api.whereabouts().catch(() => null);
    zip = where?.home?.zip ?? '';
  }
  load();

  async function save(e: SubmitEvent) {
    e.preventDefault();
    msg = err = '';
    try {
      await api.setHomeZip(zip.trim());
      await load();
      msg = `Home ZIP saved: ${zip.trim()}.`;
      announce(msg);
    } catch (x) {
      err = errorText(x);
    }
  }
  async function clearTemp() {
    await api.setCurrentZip(null).catch(() => {});
    await load();
    announce('Back home: the temporary ZIP is cleared.');
  }
</script>

<section class="card" aria-labelledby="where-h">
  <h2 id="where-h">Where we live</h2>
  <p class="hint">The home ZIP informs Bug Out and Towns in reach. Change it after a move. All lookups are offline.</p>
  <form onsubmit={save} aria-labelledby="where-h">
    <ZipField bind:zip label="Home ZIP or postal code" idPrefix="set-home" />
    <button type="submit" disabled={zip.trim().length < 5 || zip.trim() === where?.home?.zip}>Save home ZIP</button>
  </form>
  {#if msg}<p role="status">{msg}</p>{/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if where?.current}
    <p>
      On the move: working from the temporary ZIP <strong>{where.current.zip}</strong> (near {where.current.town}, {where.current.state}).
      <button type="button" onclick={clearTemp}>Back home: clear it</button>
    </p>
  {:else}
    <p class="hint">On the move? Set a temporary ZIP on Bug Out, Kits › Vehicles.</p>
  {/if}
</section>
