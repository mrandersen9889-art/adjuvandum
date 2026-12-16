/**
 * The Menu map (author, 2026-12-03): the whole app in the sidebar's own order, built from
 * the sidebar's lists (MENU and CORNER in stores/nav) and each screen's blurb, so it moves
 * when the sidebar does. The Tutorial uses the same stops, in the same order, as its
 * lesson plan (author, 2026-12-03).
 *
 * Tabs are listed by hand in PLACES; tests/menumap.test.ts opens each screen and checks
 * that every tab named here is really there, so a renamed tab fails the tests.
 */
import { CORNER, MENU, VILLAGE_TABS, screenDef, type ScreenId } from './stores/nav.svelte';

/** The tabs (views) inside a screen, as their buttons are labeled. */
export const PLACES: Partial<Record<ScreenId, string[]>> = {
  inventory: ['Products', 'Create new entry', 'Water', 'Meals', 'Radio'],
  community: ['Start here', 'Records', 'Households', 'Other ways to swap'],
  readiness: ['Days of supply', 'Lifelines', 'What depends on what', 'Outside dependencies', 'Pathways', 'Who goes?'],
  library: ['Guides and cards', 'Manuals', 'Skills and roles', 'Herbs and fungi', 'Finds', 'Practice', 'Binder'],
};

/** What each part of the sidebar is for: the order the work flows in. */
export const STAGE_NOTES: Record<string, string> = {
  Parameters: 'The facts: who is in the household, who you know, and what you have.',
  Assessment: 'What the facts mean: how ready you are, and what runs out or fails first.',
  Planning: 'The answers: plans for each event, the work that keeps things going, and how the household grows.',
  'Reference and action': 'Knowledge to look things up in, and the steps to take when it is time to act.',
  'Tools and help': 'Search, lock, settings, and help to find your way.',
};

export interface MapStop {
  /** A screen to open, or an action (Where am I now, Declare emergency). */
  id: ScreenId | 'where' | 'declare' | 'search' | 'lock';
  title: string;
  blurb: string;
  /** Shown under its parent in the sidebar. */
  indent: boolean;
  places: string[];
}
export interface MapGroup {
  label: string | null;
  stops: MapStop[];
}
export interface MapStage {
  stage: string;
  note: string;
  groups: MapGroup[];
}

const screenStop = (id: ScreenId, indent = false): MapStop => {
  const d = screenDef(id);
  return { id, title: d.title, blurb: d.blurb, indent, places: PLACES[id] ?? [] };
};

/** Every stop on the map, in the sidebar's order from top to bottom. */
export function menuMap(): MapStage[] {
  const stages: MapStage[] = [
    { stage: 'Start', note: 'Where every session begins.', groups: [{ label: null, stops: [screenStop('dashboard')] }] },
  ];
  for (const st of MENU) {
    if (!st.stage) continue;
    stages.push({
      stage: st.stage,
      note: STAGE_NOTES[st.stage] ?? '',
      // Village and Barter's other tabs (Fellowship, How the Village works) follow it, as their own stops (audit P1).
      groups: st.groups.map((g) => ({ label: g.label, stops: g.items.flatMap((i) => (i.id === 'community' ? VILLAGE_TABS.map((t) => screenStop(t.id, true)) : [screenStop(i.id, !!i.indent)])) })),
    });
  }
  stages.push({
    stage: 'Reference and action',
    note: STAGE_NOTES['Reference and action'],
    groups: [
      {
        label: null,
        stops: [
          ...CORNER.map((c) => screenStop(c.id, !!c.indent)),
          { id: 'where', title: 'Where am I now', blurb: 'Your location from the ZIP code or coordinates, for when you are away from home or lost.', indent: false, places: [] },
          { id: 'declare', title: 'Declare emergency', blurb: screenDef('emergency').blurb, indent: false, places: [] },
        ],
      },
    ],
  });
  stages.push({
    stage: 'Tools and help',
    note: STAGE_NOTES['Tools and help'],
    groups: [
      {
        label: null,
        stops: [
          { id: 'search', title: 'Search', blurb: 'Find any screen or action by name (Ctrl+K).', indent: false, places: [] },
          screenStop('menumap'),
          { id: 'lock', title: 'Lock', blurb: 'Lock the app at once (Ctrl+L); the PIN opens it again.', indent: false, places: [] },
          screenStop('settings'),
          screenStop('about'),
          screenStop('tutorial'),
        ],
      },
    ],
  });
  return stages;
}

/** Every stop, in order: the Tutorial's lesson plan. */
export function mapStops(): MapStop[] {
  return menuMap().flatMap((s) => s.groups.flatMap((g) => g.stops));
}
