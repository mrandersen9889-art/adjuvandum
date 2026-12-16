/**
 * Where the practice storm is (src/lib/practiceDrill.ts). It runs only in the practice household.
 * `n` changes after a step's action, so the screen below reloads and shows what it did.
 */
import { DRILL } from '../practiceDrill';
import { go } from './nav.svelte';
import { announce } from './announce.svelte';
import { errorText } from '../api';

export const drill = $state({ active: false, index: 0, n: 0, done: [] as number[], busy: false, err: '' });

function show(i: number): void {
  drill.index = Math.max(0, Math.min(i, DRILL.length - 1));
  drill.err = '';
  const s = DRILL[drill.index];
  go(s.screen);
  announce(`Practice storm, step ${drill.index + 1} of ${DRILL.length}, ${s.act}: ${s.title}`);
}

export function startDrill(): void {
  drill.active = true;
  drill.done = [];
  show(0);
}
export function nextDrill(): void {
  if (drill.index >= DRILL.length - 1) endDrill();
  else show(drill.index + 1);
}
export function prevDrill(): void {
  if (drill.index > 0) show(drill.index - 1);
}
export function endDrill(): void {
  drill.active = false;
  drill.err = '';
  announce('Practice storm closed.');
}

export async function doStep(): Promise<void> {
  const s = DRILL[drill.index];
  if (!s.action || drill.busy) return;
  drill.busy = true;
  drill.err = '';
  try {
    await s.action.run();
    drill.done = [...drill.done, drill.index];
    go(s.screen);
    drill.n++;
    announce(s.action.done);
  } catch (e) {
    drill.err = errorText(e);
  } finally {
    drill.busy = false;
  }
}
