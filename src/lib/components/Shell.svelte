<!--
  The frame around every unlocked screen: skip link, sidebar, main area and
  the Ctrl+K search. When the screen changes, focus moves to its heading and
  Narrator announces it, so keyboard and screen-reader users always know where
  they are.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Sidebar from './Sidebar.svelte';
  import CommandPalette from './CommandPalette.svelte';
  import type { Command } from '../commands';
  import { SCREENS, nav, go, back, screenDef, pending } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';
  import { toggleHighContrast, setTextScale, prefs, TEXT_STEP, applyPrefs } from '../stores/prefs.svelte';
  import { exportChangeLogInteractive } from '../tasks';
  import { errorText } from '../api';
  import Dashboard from '../screens/Dashboard.svelte';
  import Placeholder from '../screens/Placeholder.svelte';
  import Settings from '../screens/Settings.svelte';
  import About from '../screens/About.svelte';
  import Tutorial from '../screens/Tutorial.svelte';
  import MenuMap from '../screens/MenuMap.svelte';
  import Inventory from '../screens/Inventory.svelte';
  import Household from '../screens/Household.svelte';
  import Goals from '../screens/Goals.svelte';
  import Skills from '../screens/Skills.svelte';
  import Readiness from '../screens/Readiness.svelte';
  import Tasks from '../screens/Tasks.svelte';
  import Giving from '../screens/Giving.svelte';
  import Reports from '../screens/Reports.svelte';
  import Library from '../screens/Library.svelte';
  import Calculator from '../screens/Calculator.svelte';
  import Relationships from '../screens/Relationships.svelte';
  import TestRun from '../screens/TestRun.svelte';
  import Risk from '../screens/Risk.svelte';
  import BugoutTest from '../screens/BugoutTest.svelte';
  import Network from '../screens/Network.svelte';
  import SocialMap from '../screens/SocialMap.svelte';
  import Community from '../screens/Community.svelte';
  import Fellowship from '../screens/Fellowship.svelte';
  import VillageGuide from '../screens/VillageGuide.svelte';
  import Plans from '../screens/Plans.svelte';
  import Bugout from '../screens/Bugout.svelte';
  import Emergency from '../screens/Emergency.svelte';
  import ShoppingTrip from '../screens/ShoppingTrip.svelte';
  import FuelHeating from '../screens/FuelHeating.svelte';
  import LocationsScreen from '../screens/LocationsScreen.svelte';
  import Medicines from '../screens/Medicines.svelte';
  import { emergency, toggleEmergency } from '../stores/emergency.svelte';
  import { api, type EmergencyState } from '../api';
  import AttentionWindow from './AttentionWindow.svelte';
  import WhereAmI from './WhereAmI.svelte';
  import SectionBar from './SectionBar.svelte';
  import TourBar from './TourBar.svelte';
  import DemoSignIn from './DemoSignIn.svelte';
  import DrillBar from './DrillBar.svelte';
  import { drill, startDrill } from '../stores/drill.svelte';
  import { tour } from '../stores/tour.svelte';
  import { practice, leavePractice } from '../stores/practice.svelte';
  import { whereAmI, openWhereAmI } from '../stores/where.svelte';
  import { attention, startAttention, stopAttention } from '../stores/attention.svelte';

  let { onlock, firstLaunch = false }: { onlock: () => void; firstLaunch?: boolean } = $props();

  let paletteOpen = $state(false);
  let mainEl = $state<HTMLElement | undefined>(undefined);
  // Show About once, right after first-time setup (an initial value only, on purpose).
  // svelte-ignore state_referenced_locally
  let showWelcomeAbout = $state(firstLaunch);
  // Choosing any screen (sidebar, search, a link) leaves the welcome About: before, the sidebar
  // marked the new screen but About stayed in front (walk-through, 2026-12-08).
  const welcomeScreen = nav.current;
  $effect(() => {
    if (nav.current !== welcomeScreen) showWelcomeAbout = false;
  });

  const commands: Command[] = [
    ...SCREENS.map((s) => ({
      id: `go-${s.id}`,
      label: s.title,
      group: 'Go to' as const,
      keywords: s.blurb,
      run: () => go(s.id),
    })),
    { id: 'emergency', label: 'Emergency mode (on or off)', group: 'Action', shortcut: 'Ctrl+E', keywords: 'terminal crisis disaster rations plan', run: () => toggleEmergency() },
    { id: 'where', label: 'Where am I now', group: 'Action', keywords: 'location zip postal code coordinates gps grid map walking lost', run: () => openWhereAmI() },
    { id: 'lock', label: 'Lock now', group: 'Action', shortcut: 'Ctrl+L', keywords: 'pin sign out', run: () => onlock() },
    { id: 'contrast', label: 'Turn high contrast on or off', group: 'Action', keywords: 'accessibility color colour', run: () => toggleHighContrast() },
    { id: 'text-up', label: 'Larger text', group: 'Action', shortcut: 'Ctrl+=', keywords: 'size zoom font bigger', run: () => setTextScale(prefs.textScale + TEXT_STEP) },
    { id: 'text-down', label: 'Smaller text', group: 'Action', shortcut: 'Ctrl+-', keywords: 'size zoom font', run: () => setTextScale(prefs.textScale - TEXT_STEP) },
    { id: 'text-reset', label: 'Reset text size', group: 'Action', shortcut: 'Ctrl+0', keywords: 'size zoom font', run: () => setTextScale(100) },
    {
      id: 'export-log',
      label: 'Export change history (CSV)',
      group: 'Action',
      keywords: 'csv excel download save',
      run: async () => {
        try {
          const msg = await exportChangeLogInteractive();
          if (msg) announce(msg);
        } catch (e) {
          announce(`Export failed: ${errorText(e)}`);
        }
      },
    },
    { id: 'pin', label: 'Change PIN', group: 'Action', keywords: 'security password', run: () => go('settings') },
    { id: 'recovery', label: 'New recovery key', group: 'Action', keywords: 'security print lost', run: () => go('settings') },
    { id: 'backup', label: 'Make a backup', group: 'Action', keywords: 'backup stick usb restore drill check copy', run: () => go('settings') },
  ];

  // The app opens in the mode it was left in. A declared emergency with the mode
  // off shows a notice above every screen instead (user request 2026-11-23).
  let declared = $state<EmergencyState | null>(null);
  // Batch B: the "!" lists stay live while unlocked. The opening window shows
  // on every unlock, except when the app reopens in Emergency mode (Emergency
  // home opens as before) or on first launch (About comes first).
  let openingWindow = $state(false);
  Promise.all([api.emergencyMode().catch(() => false), startAttention()]).then(([on]) => {
    if (on && !emergency.open) toggleEmergency();
    if (!on && !emergency.open && !showWelcomeAbout && attention.data) {
      openingWindow = true;
      attention.open = true;
    }
  });
  $effect(() => () => stopAttention());
  $effect(() => {
    void nav.current;
    if (emergency.open) return;
    api.emergencyState().then((s) => (declared = s.active ? s : null)).catch(() => {});
  });

  // The network adapters changed during Meet nearby, a swap or the Table (author, 2026-12-01). The
  // app changes no network setting; this asks the person to check, on whatever screen they are.
  let networkNote = $state('');
  $effect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    Promise.resolve()
      .then(() => api.onNearby((e) => {
        if (e.kind === 'network') {
          networkNote = e.text;
          announce(e.text);
        }
      }))
      .then((u) => (gone ? u?.() : (off = u)))
      .catch(() => {});
    return () => {
      gone = true;
      off?.();
    };
  });

  // The Library's books beside the installer (author, 2026-12-04): asked once per unlock, never polled.
  let booksWaiting = $state<string | null>(null);
  api.booksWaiting().then((w) => (booksWaiting = w)).catch(() => {});
  function openBooks() {
    booksWaiting = null;
    pending.books = true;
    go('library');
  }

  // Emergency mode runs across the whole app: dark only, no motion, and a banner over every screen.
  let banner = $state<EmergencyState | null>(null);
  $effect(() => {
    const on = emergency.open;
    const root = document.documentElement;
    if (on) root.dataset.emergency = 'on';
    else delete root.dataset.emergency;
    // Untracked: this effect depends only on the mode, not on the theme settings applyPrefs reads.
    untrack(applyPrefs);
    return () => {
      delete root.dataset.emergency;
      applyPrefs();
    };
  });
  // The banner's status is read when the mode opens and on each change of screen; no timers.
  $effect(() => {
    void nav.current;
    void emergency.changed; // declared, ended or moved stage on Emergency home (walk-through, 2026-12-08)
    if (!emergency.open) return;
    api.emergencyState().then((s) => (banner = s)).catch(() => {});
  });

  // Whenever the screen changes: move focus to its heading and announce it.
  let firstRun = true;
  $effect(() => {
    const id = nav.current;
    const welcome = showWelcomeAbout;
    tick().then(() => {
      document.getElementById('screen-title')?.focus();
      if (!firstRun || welcome) announce(`${welcome ? 'About' : screenDef(id).title} screen${emergency.open && id === 'emergency' ? ', Emergency mode' : ''}`);
      firstRun = false;
    });
  });

  function onkeydown(e: KeyboardEvent) {
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      paletteOpen = !paletteOpen;
    } else if (ctrl && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'e') {
      e.preventDefault();
      toggleEmergency();
    } else if (ctrl && !e.altKey && e.key.toLowerCase() === 'l') {
      e.preventDefault();
      onlock();
    } else if (e.altKey && e.key === 'ArrowLeft' && !paletteOpen) {
      e.preventDefault();
      back();
    }
  }
</script>

<svelte:window {onkeydown} />

<a class="skip" href="#main">Skip to main content</a>
<div class="layout">
  <Sidebar onsearch={() => (paletteOpen = true)} {onlock} />
  <main id="main" tabindex="-1" bind:this={mainEl}>
    {#if emergency.open}
      <div class="em-banner" role="region" aria-label="Emergency mode is on">
        <strong>EMERGENCY MODE</strong>
        <span>
          {#if banner?.active}
            {banner.scenarioName} · {banner.phase === 'hits' ? 'happening now' : 'aftermath'}{banner.phase !== 'hits' && banner.aftermathOn ? ` since ${banner.aftermathOn}` : ''}
          {:else}
            No emergency declared
          {/if}
        </span>
        {#if nav.current !== 'emergency'}<button type="button" onclick={() => go('emergency')}>Emergency home</button>{/if}
        <button type="button" onclick={toggleEmergency} aria-keyshortcuts="Control+E">Leave Emergency mode <kbd aria-hidden="true">Ctrl+E</kbd></button>
      </div>
    {/if}
    {#if !emergency.open && declared}
      <div class="em-notice" role="region" aria-label="An emergency is declared">
        <span><strong>An emergency is declared:</strong> {declared.scenarioName}.</span>
        <button type="button" onclick={toggleEmergency} aria-keyshortcuts="Control+E">Open Emergency mode <kbd aria-hidden="true">Ctrl+E</kbd></button>
      </div>
    {/if}
    {#if networkNote}
      <div class="em-notice net-notice" role="region" aria-label="Check your network adapter">
        <span>{networkNote}</span>
        <button type="button" onclick={() => (networkNote = '')}>Got it</button>
      </div>
    {/if}
    {#if practice.on}
      <div class="practice-banner" role="region" aria-label="Practice household">
        <strong>Practice household.</strong> Made up, and kept only in memory: nothing here is saved, and your own household is untouched.
        Backups, pairing and sharing are off while it is open.
        {#if !drill.active}<button type="button" onclick={startDrill}>Walk through a winter storm</button>{/if}
        <button type="button" onclick={leavePractice}>Leave practice</button>
      </div>
    {/if}
    {#if practice.on && drill.active && !showWelcomeAbout}<DrillBar />{/if}
    {#if tour.active && tour.signIn && !emergency.open}<DemoSignIn />{/if}
    {#if tour.active && !tour.signIn && !emergency.open && !showWelcomeAbout && !(practice.on && drill.active)}<TourBar onsearch={() => (paletteOpen = true)} />{/if}
    {#if booksWaiting && !emergency.open && !showWelcomeAbout}
      <div class="em-notice net-notice" role="region" aria-label="The Library's books are waiting">
        <span><strong>The Library's books are waiting beside the installer,</strong> in {booksWaiting}. Add them now so the Library is complete.</span>
        <button type="button" class="primary" onclick={openBooks}>Open the Library to add them</button>
        <button type="button" onclick={() => (booksWaiting = null)}>Later</button>
      </div>
    {/if}
    {#if !showWelcomeAbout}<SectionBar root={mainEl} screen={nav.current} />{/if}
    {#key drill.n}
    {#if showWelcomeAbout}
      <About firstLaunch oncontinue={() => (showWelcomeAbout = false)} ontutorial={() => ((showWelcomeAbout = false), go('tutorial'))} />
    {:else if nav.current === 'dashboard'}
      <Dashboard />
    {:else if nav.current === 'settings'}
      <Settings {onlock} />
    {:else if nav.current === 'menumap'}
      <MenuMap onsearch={() => (paletteOpen = true)} {onlock} />
    {:else if nav.current === 'tutorial'}
      <Tutorial />
    {:else if nav.current === 'about'}
      <About />
    {:else if nav.current === 'inventory'}
      <Inventory />
    {:else if nav.current === 'household'}
      <Household />
    {:else if nav.current === 'goals'}
      <Goals />
    {:else if nav.current === 'skills'}
      <Skills />
    {:else if nav.current === 'readiness'}
      <Readiness />
    {:else if nav.current === 'tasks'}
      <Tasks />
    {:else if nav.current === 'shopping'}
      <ShoppingTrip />
    {:else if nav.current === 'medicines'}
      <Medicines />
    {:else if nav.current === 'giving'}
      <Giving />
    {:else if nav.current === 'reports'}
      <Reports />
    {:else if nav.current === 'calculator'}
      <Calculator />
    {:else if nav.current === 'library'}
      <Library />
    {:else if nav.current === 'testrun'}
      <TestRun />
    {:else if nav.current === 'risk'}
      <Risk />
    {:else if nav.current === 'bugouttest'}
      <BugoutTest />
    {:else if nav.current === 'network'}
      <Network />
    {:else if nav.current === 'socialmap'}
      <SocialMap />
    {:else if nav.current === 'community'}
      <Community />
    {:else if nav.current === 'fellowship'}
      <Fellowship />
    {:else if nav.current === 'villageguide'}
      <VillageGuide />
    {:else if nav.current === 'relationships'}
      <Relationships />
    {:else if nav.current === 'plans'}
      <Plans />
    {:else if nav.current === 'kits'}
      <Bugout part="kits" />
    {:else if nav.current === 'fuel'}
      <FuelHeating />
    {:else if nav.current === 'locations'}
      <LocationsScreen />
    {:else if nav.current === 'bugout'}
      <Bugout part="leave" />
    {:else if nav.current === 'emergency'}
      <Emergency />
    {:else}
      {#key nav.current}
        <Placeholder def={screenDef(nav.current)} />
      {/key}
    {/if}
    {/key}
  </main>
</div>

{#if paletteOpen}
  <CommandPalette {commands} onclose={() => (paletteOpen = false)} />
{/if}

{#if whereAmI.open}
  <WhereAmI />
{/if}

{#if attention.open}
  <AttentionWindow
    opening={openingWindow}
    onclose={() => {
      attention.open = false;
      openingWindow = false;
    }}
  />
{/if}

<style>
  .practice-banner {
    margin: -1rem 0 1rem;
    padding: 0.5rem 1rem;
    border: 2px dashed var(--accent);
    border-radius: 0.4rem;
    background: var(--surface);
  }
  .practice-banner button {
    margin-left: 0.5rem;
  }
  .layout {
    display: grid;
    /* At large text the menu keeps at most 30% of the window; its words wrap instead. */
    grid-template-columns: minmax(min(12rem, 30vw), min(15rem, 30vw)) minmax(0, 1fr);
    height: 100vh;
  }
  main {
    overflow-y: auto;
    padding: 2rem min(2.5rem, 3vw);
  }
  main:focus {
    outline: none;
  }
  .em-banner {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    border: 2px solid var(--danger);
    background: var(--surface);
    padding: 0.4rem 0.8rem;
    margin: -1rem 0 1.25rem;
    font-family: Consolas, 'Cascadia Mono', 'Courier New', monospace;
  }
  .em-banner strong {
    color: var(--danger);
    letter-spacing: 0.05em;
  }
  .em-banner span {
    flex: 1;
  }
  .em-notice {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    border: 2px solid var(--danger);
    border-radius: 0.3rem;
    padding: 0.4rem 0.8rem;
    margin: -1rem 0 1.25rem;
  }
  .net-notice {
    border-color: var(--accent);
  }
  .em-notice span {
    flex: 1;
  }
  @media (forced-colors: active) {
    .em-notice {
      border-color: CanvasText;
    }
  }
  .skip {
    position: absolute;
    left: -999rem;
    top: 0.5rem;
    z-index: 20;
    background: var(--accent);
    color: var(--on-accent);
    padding: 0.5rem 1rem;
    font-weight: 700;
  }
  .skip:focus {
    left: 0.5rem;
  }
</style>
