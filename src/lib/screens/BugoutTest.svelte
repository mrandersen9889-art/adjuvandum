<!--
  Bug-Out Test (user, 2026-11-21): the evacuation test as its own screen under
  Assessment, beside the Hunker-Down Test. Only what is in the kits goes, plus
  the vehicle when driving; it names what runs out first at 1, 3, 7 and 30 days,
  checks carrying on foot, the kits' combined gaps and the vehicle's range.
-->
<script lang="ts">
  import WhereThisSits from '../components/WhereThisSits.svelte';
  import { go } from '../stores/nav.svelte';
  import EvacTest from '../components/EvacTest.svelte';
</script>

<h1 id="screen-title" tabindex="-1">Bug-Out Test</h1>
<WhereThisSits here="bugouttest" />
<p>
  What the family would have if it left home: right now, only what is packed in the kits goes; with time to get ready, the places ticked for bugging out on Locations go too (and the vehicle, when driving). Nothing in inventory changes.
  The Hunker-Down Test measures staying put.
</p>
<p class="row">
  <button type="button" onclick={() => go('kits')}>Change the kits</button>
  <button type="button" onclick={() => go('bugout')}>Open Bug out</button>
</p>

<EvacTest />
