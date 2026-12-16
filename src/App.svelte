<!--
  Top of the interface. Asks the backend where things stand, then shows one of:
    Setup   first launch, no database yet
    Unlock  database exists and is locked
    Kids'   Kids' corner: every child's chores and skills, nothing else (Phase 10)
    Before you begin  unlocked, but the understandings are not yet ticked
            (first setup, or a major update since): src-tauri/src/welcome
    Shell   unlocked: sidebar plus screens
  Also owns the shortcuts that work everywhere (text size) and the screen
  reader live region.
-->
<script lang="ts">
  import { api, type AckState, type Status } from './lib/api';
  import { live, announce } from './lib/stores/announce.svelte';
  import { prefs, setTextScale, TEXT_STEP } from './lib/stores/prefs.svelte';
  import { go, resetNav, SCREENS, type ScreenId } from './lib/stores/nav.svelte';
  import Setup from './lib/screens/Setup.svelte';
  import Unlock from './lib/screens/Unlock.svelte';
  import Shell from './lib/components/Shell.svelte';
  import BeforeYouBegin from './lib/screens/BeforeYouBegin.svelte';
  import KidsMode from './lib/screens/KidsMode.svelte';
  import { kidsMode } from './lib/stores/kids.svelte';
  import { emergency, toggleEmergency } from './lib/stores/emergency.svelte';
  import { ackCheck } from './lib/stores/ack.svelte';
  import { practice } from './lib/stores/practice.svelte';

  let status = $state<Status | null>(null);
  let loadError = $state('');
  let justSetUp = $state(false);
  // Before you begin: null until asked; skipped for this session by "Open Emergency mode now".
  let ack = $state<AckState | null>(null);
  // Kids' corner: opened from the sidebar, or still on after a reload (Status.kids).
  const kidOn = $derived(status?.phase === 'unlocked' && (kidsMode.on || !!status?.kids));
  let ackSkipped = $state(false);
  $effect(() => {
    void ackCheck.n;
    if (status?.phase !== 'unlocked' || kidOn) {
      ack = null;
      return;
    }
    api.acknowledgments().then((a) => (ack = a)).catch(() => (ack = { needed: false } as AckState));
  });
  function emergencyNow() {
    ackSkipped = true;
    if (!emergency.open) toggleEmergency();
  }

  api
    .status()
    .then((s) => (status = s))
    .catch((e) => (loadError = String(e)));

  async function lock() {
    locked(await api.lock());
  }
  function locked(s: Status) {
    status = s;
    kidsMode.on = false;
    practice.on = false;
    ackSkipped = false;
    resetNav();
    announce('Locked');
  }
  // Windows went to sleep or was locked: the backend locked already; show the unlock screen.
  $effect(() => {
    const off = api.onLocked(locked);
    return () => void off.then((f) => f());
  });
  // The second window (audit A1) asks for a screen here, e.g. Goals after making a goal.
  $effect(() => {
    const off = api.onAsideGo((s) => {
      if (SCREENS.some((d) => d.id === s)) go(s as ScreenId);
    });
    return () => void off.then((f) => f());
  });

  function onkeydown(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    if (e.key === '=' || e.key === '+') {
      e.preventDefault();
      setTextScale(prefs.textScale + TEXT_STEP);
      announce(`Text size ${prefs.textScale} percent`);
    } else if (e.key === '-') {
      e.preventDefault();
      setTextScale(prefs.textScale - TEXT_STEP);
      announce(`Text size ${prefs.textScale} percent`);
    } else if (e.key === '0') {
      e.preventDefault();
      setTextScale(100);
      announce('Text size 100 percent');
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">{live.message}</div>

{#if loadError}
  <main class="fail">
    <h1>Adjuvandum could not start</h1>
    <p class="error">{loadError}</p>
  </main>
{:else if !status}
  <p class="sr-only">Loading</p>
{:else if status.phase === 'setup'}
  <Setup ondone={(s) => ((justSetUp = true), (status = s))} onrestored={(s) => (status = s)} />
{:else if status.phase === 'locked'}
  <Unlock lockoutSeconds={status.lockoutSeconds} onunlocked={(s) => (status = s)} />
{:else if kidOn}
  <KidsMode onleft={(s) => ((kidsMode.on = false), resetNav(), (status = s))} />
{:else if !ack}
  <p class="sr-only">Loading</p>
{:else if ack.needed && !ackSkipped}
  <BeforeYouBegin {ack} ondone={() => ack && (ack = { ...ack, needed: false })} onemergency={emergencyNow} />
{:else}
  {#key practice.n}<Shell onlock={lock} firstLaunch={justSetUp} />{/key}
{/if}

<style>
  .fail {
    padding: 2rem;
  }
</style>
