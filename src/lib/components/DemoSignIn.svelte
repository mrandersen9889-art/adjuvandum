<!--
  The Tutorial's first stop (author, 2026-12-10): "the Tutorial starts at a demonstration sign-in page with easy
  credentials it gives, then continues the tour". A pretend sign-in screen, drawn like the real one, that explains
  each part: the household list (several households on one computer), its PIN, Forgot PIN, Restore, and Upload
  Data from Old Device. Its PIN is given on the screen and opens nothing real; the real sign-in is untouched.
-->
<script lang="ts">
  import { autofocus } from '../actions';
  import { endTour, signedInToDemo } from '../stores/tour.svelte';

  const DEMO_PIN = 'practice';
  let pin = $state('');
  let who = $state('demo-1');
  let error = $state('');
  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (pin.trim().toLowerCase() !== DEMO_PIN) {
      error = `In this practice, the PIN is "${DEMO_PIN}". (Your real PIN is never asked for here.)`;
      pin = '';
      return;
    }
    signedInToDemo();
  }
</script>

<div class="demo" role="dialog" aria-modal="true" aria-labelledby="demo-h" aria-describedby="demo-d">
  <div class="panel">
    <p class="badge">Tutorial · practice sign-in · nothing here is real</p>
    <h1 id="demo-h" tabindex="-1">Signing in</h1>
    <p id="demo-d">
      Every session starts at a screen like this. Try it: the practice PIN is <strong class="pin">{DEMO_PIN}</strong>. Type it and press Unlock, and the tour
      goes on to the Dashboard.
    </p>
    <div class="part">
      <label for="demo-who">Sign in to</label>
      <select id="demo-who" bind:value={who}>
        <option value="demo-1">The Practice Family</option>
        <option value="demo-2">Grandma</option>
      </select>
      <p class="hint">
        <strong>Households.</strong> Several households can share one computer, each with its own encrypted data and PIN. The household that
        signed in last comes first; the others are on this list by the name each chose, or off it and found by typing the name. Add one with
        <em>Add a household on this computer</em>; name yours in Settings › This household on this computer.
      </p>
    </div>
    <form onsubmit={submit}>
      <div class="field">
        <label for="demo-pin">PIN</label>
        <input id="demo-pin" type="password" bind:value={pin} autocomplete="off" use:autofocus aria-describedby="demo-pin-h" />
        <span class="hint" id="demo-pin-h">The practice PIN: <strong class="pin">{DEMO_PIN}</strong></span>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">Unlock</button>
        <button type="button" onclick={() => endTour()}>Close the tour</button>
      </div>
    </form>
    <ul class="hint">
      <li><strong>Forgot PIN?</strong> The printed recovery key opens the household and sets a new PIN.</li>
      <li><strong>Restore from a backup:</strong> a backup file from a stick, with its recovery key.</li>
      <li>
        <strong>Upload Data from Old Device:</strong> moving to a new computer. On the old one, Settings › Move to a new device sends the
        household by Wi-Fi, Bluetooth or USB stick, still encrypted; it opens here with the same PIN, and the old computer asks whether to keep a
        copy.
      </li>
      <li>Five wrong PINs in a row mean a 5-minute wait. Windows' own lock (Windows key + L) or sleep locks Adjuvandum too.</li>
    </ul>
  </div>
</div>

<style>
  .demo {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    overflow: auto;
    padding: 2rem;
    background: var(--bg);
  }
  .panel {
    width: min(36rem, 100%);
    background: var(--surface);
    border: 1px solid var(--divider);
    border-top: 0.35rem solid var(--accent);
    border-radius: 0.4rem;
    padding: 2rem;
  }
  .badge {
    font-weight: 700;
    color: var(--text-muted);
    margin: 0;
  }
  /* Author, 2026-12-10: the practice PIN in neon yellow and bold; black text keeps it readable on the yellow. */
  .pin {
    font-weight: 800;
    color: #000;
    background: #e6ff00;
    padding: 0.05em 0.35em;
    border-radius: 0.2em;
    box-shadow: 0 0 0 1px #000;
  }
  @media (forced-colors: active) {
    .pin {
      color: MarkText;
      background: Mark;
    }
  }
  .part select,
  .field input {
    width: 100%;
  }
</style>
