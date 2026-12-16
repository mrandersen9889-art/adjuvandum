/**
 * The Tutorial's tour (2026-12-04): walks the Menu map's stops in order. Each step opens the
 * stop's screen; actions (Where am I now, Declare emergency, Search, Lock) are only explained,
 * and the tour never declares an emergency or locks the app. The tour changes no household data.
 * Where it stopped is kept in this computer's local storage (not household data), so it resumes.
 */
import { mapStops, menuMap, type MapStop } from '../menuMap';
import { go, type ScreenId } from './nav.svelte';
import { announce } from './announce.svelte';

const KEY = 'adjuvandum.tutorial';
const ACTIONS = new Set(['where', 'declare', 'search', 'lock']);

/**
 * part: which part of the stop's screen the tour is pointing at (author, 2026-12-07: "more guided ...
 * as a whole and its various parts"; it points and explains, and asks nothing). -1 is the stop's
 * overview; 0 and up index the parts found on the screen (src/lib/tourParts.ts).
 */
export const tour = $state({ active: false, index: 0, part: -1, signIn: false });

function load(): void {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return;
    const v = JSON.parse(raw) as { index?: number };
    if (typeof v.index === 'number' && v.index >= 0 && v.index < mapStops().length) tour.index = v.index;
  } catch {
    /* storage unavailable: start from the beginning */
  }
}
function save(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify({ index: tour.index }));
  } catch {
    /* not needed to work */
  }
}
load();

export function stops(): MapStop[] {
  return mapStops();
}
export function isAction(s: MapStop): boolean {
  return ACTIONS.has(s.id);
}
export function currentStop(): MapStop {
  return mapStops()[tour.index];
}

function show(i: number): void {
  const all = mapStops();
  tour.index = Math.max(0, Math.min(i, all.length - 1));
  tour.part = -1;
  tour.active = true;
  save();
  const s = all[tour.index];
  if (!isAction(s)) go(s.id as ScreenId);
  announce(`Tutorial, stop ${tour.index + 1} of ${all.length}: ${s.title}`);
}

export function startTour(at = 0): void {
  show(at);
}
/**
 * From the beginning (author, 2026-12-10): "the Tutorial starts at a demonstration sign-in page with easy credentials
 * it gives, then continues the tour". The page is a pretend one (src/lib/components/DemoSignIn.svelte): nothing on it
 * reaches the household's data, and its PIN opens nothing real.
 */
export function startTourAtSignIn(): void {
  tour.signIn = true;
  tour.active = true;
  tour.index = 0;
  tour.part = -1;
  announce('Tutorial: a practice sign-in screen first. Its PIN is on the screen.');
}
export function signedInToDemo(): void {
  tour.signIn = false;
  show(0);
}
export function nextStop(): void {
  if (tour.index >= mapStops().length - 1) endTour(true);
  else show(tour.index + 1);
}
export function prevStop(): void {
  if (tour.index > 0) show(tour.index - 1);
}
/** Leave the tour. Finishing it goes back to the start next time; leaving early keeps the place. */
export function endTour(finished = false): void {
  tour.active = false;
  tour.signIn = false;
  tour.part = -1;
  if (finished) {
    tour.index = 0;
    save();
    go('tutorial');
    announce('Tutorial finished.');
  } else {
    announce('Tutorial closed. It will continue from here next time.');
  }
}

/** The stage (Parameters, Assessment, ...) a stop belongs to, and whether it opens that stage. */
export function stageOf(index: number): { stage: string; note: string; first: boolean; group: string | null } {
  let n = 0;
  for (const st of menuMap()) {
    let first = true;
    for (const g of st.groups) {
      for (const _ of g.stops) {
        if (n === index) return { stage: st.stage, note: st.note, first, group: g.label };
        first = false;
        n++;
      }
    }
  }
  return { stage: '', note: '', first: false, group: null };
}

