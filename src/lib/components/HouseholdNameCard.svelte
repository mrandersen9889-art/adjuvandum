<!--
  Settings › This household on this computer (author, 2026-12-10: several households on one laptop). The name the
  sign-in screen shows for this household, and whether it is listed there. Read before anyone unlocks, so it is
  not encrypted: a nickname is fine (src-tauri/src/households.rs).
-->
<script lang="ts">
  import { api, errorText } from '../api';
  import { announce } from '../stores/announce.svelte';

  let label = $state('');
  let listed = $state(true);
  let err = $state('');
  api.signInHouseholds().then((s) => { label = s.current.label; listed = s.current.listed; }).catch(() => {});
  async function save(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    try {
      const s = await api.householdRename(label, listed);
      announce(`Saved: shown at sign-in as ${s.label}${s.listed ? '' : ', off the list (type its name to sign in)'}.`);
    } catch (x) {
      err = errorText(x);
    }
  }
</script>

<section class="card" aria-labelledby="hhn-h">
  <h2 id="hhn-h">This household on this computer</h2>
  <p class="hint">
    More than one household can use this computer, each with its own encrypted data and PIN: add one at sign-in. The sign-in screen shows the last household first,
    and a list of the others by the name each chose. Anyone who opens this computer can read that name, so a nickname is fine; leave this household off the list to
    sign in by typing its name instead.
  </p>
  <form onsubmit={save}>
    <div class="field">
      <label for="hhn-label">Name shown at sign-in</label>
      <input id="hhn-label" type="text" bind:value={label} maxlength="40" />
    </div>
    <label class="check"><input type="checkbox" bind:checked={listed} /> Show it on the sign-in list</label>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    <button type="submit">Save</button>
  </form>
</section>
