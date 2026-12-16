<!--
  Settings › Currency (author, 2026-11-30: one currency for the household, another allowed on an entry
  when needed; at least as inclusive as the postal codes). Changing it keeps old entries in the
  currency they were paid in.
-->
<script lang="ts">
  import { api, errorText } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { money, loadMoney, currencyOf } from '../stores/money.svelte';

  loadMoney(true);
  let err = $state('');
  async function choose(code: string) {
    err = '';
    try {
      await api.setCurrency(code);
      money.household = code;
      announce(`Currency: ${currencyOf(code).name}.`);
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

<section class="card" aria-labelledby="cur-h">
  <h2 id="cur-h">Currency</h2>
  <p class="hint">
    The money this household counts in. Every cost box is optional and uses it, unless you choose another currency for that one entry (for a
    purchase across a border). Totals never add two currencies together.
  </p>
  <div class="field">
    <label for="cur-pick">This household's currency</label>
    <select id="cur-pick" value={money.household} onchange={(e) => choose(e.currentTarget.value)} aria-describedby="cur-where">
      {#each money.list as c (c.code)}<option value={c.code}>{c.name} ({c.code}, {c.symbol})</option>{/each}
    </select>
    <span class="hint" id="cur-where">Used in: {currencyOf(money.household).usedIn}.</span>
  </div>
  <p class="hint">Changing it later keeps what was already entered in the currency it was paid in.</p>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>
