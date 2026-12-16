<!--
  Left sidebar, in the order data flows (user decision 2026-11-20):
    Dashboard
    1 Parameters   People: Household, Relationships · Supplies: Inventory, Kits
    2 Assessment   Hunker-Down Test, Bug-Out Test, Reports
    3 Planning     Emergency Plans · Doing: Tasks · Growing: Skills, Goals, Giving
  The lower-left corner holds reference and action: Library, Bug out, and
  Declare emergency (red), then Search, Lock, Settings and About.
  It is a <nav> landmark, so Narrator users can jump straight to it; each stage
  is a labelled group, and the current screen is marked aria-current="page".
-->
<script lang="ts">
  import { openWhereAmI } from '../stores/where.svelte';
  import { MENU, CORNER, nav, go, screenDef, sidebarHome } from '../stores/nav.svelte';
  import { emergency, toggleEmergency } from '../stores/emergency.svelte';

  import MenuIcon from './MenuIcon.svelte';
  import { api, errorText } from '../api';
  import { kidsMode } from '../stores/kids.svelte';

  let { onsearch, onlock }: { onsearch: () => void; onlock: () => void } = $props();

  /** Kids' corner (Phase 10): the whole window becomes the children's screen. */
  let kidsErr = $state('');
  async function openKids() {
    kidsErr = '';
    try {
      await api.kidsStart();
      kidsMode.on = true;
    } catch (e) {
      kidsErr = errorText(e);
    }
  }
</script>

<nav aria-label="Sections">
  <p class="brand" aria-hidden="true">Adjuvandum</p>
  {#each MENU as st, si (si)}
    <div class="stage" role="group" aria-label={st.stage ?? 'Home'}>
      {#if st.stage}<p class="stage-name" aria-hidden="true"><span class="num">{si}</span> {st.stage}</p>{/if}
      {#each st.groups as g, gi (gi)}
        {#if g.label}<p class="group-name" aria-hidden="true">{g.label}</p>{/if}
        <ul>
          {#each g.items as it (it.id)}
            <li class:indent={it.indent}>
              <button type="button" aria-current={sidebarHome(nav.current) === it.id ? 'page' : undefined} onclick={() => go(it.id)}><span class="lbl"><MenuIcon name={it.id} />{screenDef(it.id).title}</span></button>
            </li>
            {#if it.id === 'household'}
              <!-- Kids' corner: styled like Declare emergency, under Household (author, 2026-12-02). -->
              <li class="indent">
                <button type="button" class="special kids" onclick={openKids}><span class="lbl"><MenuIcon name="kids" />Kids' corner</span></button>
                {#if kidsErr}<p class="side-err" role="alert">{kidsErr}</p>{/if}
              </li>
            {/if}
          {/each}
        </ul>
      {/each}
    </div>
  {/each}

  <div class="corner" role="group" aria-label="Reference and action">
    <ul>
      {#each CORNER as { id, indent } (id)}
        <li class:indent><button type="button" aria-current={nav.current === id ? 'page' : undefined} onclick={() => go(id)}><span class="lbl"><MenuIcon name={id} />{screenDef(id).title}</span></button></li>
      {/each}
      <li><button type="button" onclick={openWhereAmI}><span class="lbl"><MenuIcon name="where" />Where am I now</span></button></li>
      <li>
        <button type="button" class="special declare" aria-current={nav.current === 'emergency' ? 'page' : undefined} aria-keyshortcuts="Control+E" onclick={() => (emergency.open ? go('emergency') : toggleEmergency())}>
          <span class="lbl"><MenuIcon name="emergency" />{emergency.open ? 'Emergency home' : 'Declare emergency'}</span> <kbd aria-hidden="true">Ctrl+E</kbd>
        </button>
      </li>
    </ul>
  </div>

  <div class="footer">
    <button type="button" onclick={onsearch} aria-keyshortcuts="Control+K"><span class="lbl"><MenuIcon name="search" />Search</span> <kbd aria-hidden="true">Ctrl+K</kbd></button>
    <button type="button" aria-current={nav.current === 'menumap' ? 'page' : undefined} onclick={() => go('menumap')}><span class="lbl"><MenuIcon name="menumap" />Menu map</span></button>
    <button type="button" onclick={onlock} aria-keyshortcuts="Control+L"><span class="lbl"><MenuIcon name="lock" />Lock</span> <kbd aria-hidden="true">Ctrl+L</kbd></button>
    <button type="button" aria-current={nav.current === 'settings' ? 'page' : undefined} onclick={() => go('settings')}><span class="lbl"><MenuIcon name="settings" />Settings</span></button>
    <button type="button" aria-current={nav.current === 'about' ? 'page' : undefined} onclick={() => go('about')}><span class="lbl"><MenuIcon name="about" />About</span></button>
    <button type="button" aria-current={nav.current === 'tutorial' ? 'page' : undefined} onclick={() => go('tutorial')}><span class="lbl"><MenuIcon name="tutorial" />Tutorial</span></button>
  </div>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--surface);
    border-right: 1px solid var(--divider);
    padding: 1rem 0.75rem;
    overflow-y: auto;
  }
  .brand {
    font-family: 'Big Shoulders Stencil', sans-serif;
    font-weight: 800;
    font-size: 1.6rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--accent);
    margin: 0 0.5rem 0.75rem;
  }
  .stage {
    margin-bottom: 0.6rem;
  }
  .stage-name {
    font-family: 'Big Shoulders Stencil', sans-serif;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
    margin: 0.4rem 0.5rem 0.1rem;
  }
  .stage-name .num {
    color: var(--text-muted);
  }
  .group-name {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin: 0.3rem 0.6rem 0.1rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  li.indent {
    padding-left: 1rem;
  }
  button {
    width: 100%;
    text-align: left;
    background: transparent;
    border: 2px solid transparent;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
  }
  button:hover {
    background: var(--surface-2);
    border-color: transparent;
  }
  button[aria-current='page'] {
    background: var(--surface-2);
    border-left: 0.3rem solid var(--accent);
    color: var(--accent);
  }
  .corner {
    margin-top: auto;
    padding-top: 0.75rem;
    border-top: 1px solid var(--divider);
  }
  .lbl {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
  }
  .lbl :global(.menu-icon) {
    opacity: 0.85;
    transition: transform 0.15s ease-out;
  }
  button:hover .lbl :global(.menu-icon),
  button[aria-current='page'] .lbl :global(.menu-icon) {
    opacity: 1;
    transform: scale(1.15) rotate(-6deg);
  }
  .special {
    font-weight: 700;
    margin-top: 0.2rem;
  }
  .kids {
    color: var(--ok);
    border-color: var(--ok);
  }
  .kids:hover {
    border-color: var(--ok);
  }
  .side-err {
    color: var(--danger);
    font-size: 0.85rem;
    margin: 0.2rem 0.4rem;
  }
  .declare {
    color: var(--danger);
    border-color: var(--danger);
    font-weight: 700;
    margin-top: 0.2rem;
  }
  .declare:hover {
    border-color: var(--danger);
  }
  .footer {
    padding-top: 0.6rem;
    margin-top: 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    border-top: 1px solid var(--divider);
  }
  kbd {
    color: var(--text-muted);
  }
  @media (forced-colors: active) {
    button[aria-current='page'] {
      border: 2px solid Highlight;
    }
    .special {
      border-color: ButtonText;
    }
  }
</style>
