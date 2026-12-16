/**
 * Motion and sound rest (spec, "Motion and sound"; Phase 10) when Windows asks for
 * reduced motion or battery saver is on. Emergency mode has its own, stricter rule
 * (theme.css, data-emergency).
 *
 * No polling (energy first): reduced motion comes from a matchMedia listener, and
 * battery saver is asked for when the window opens and each time it comes back into
 * view or focus. While either is on, <html data-calm="on"> turns every animation off.
 */
import { api } from '../api';

export const motion = $state({ reduce: false, saver: false });

export const isCalm = () => motion.reduce || motion.saver || document.documentElement.dataset.emergency === 'on';

function apply() {
  const root = document.documentElement;
  if (motion.reduce || motion.saver) root.dataset.calm = 'on';
  else delete root.dataset.calm;
}

function checkSaver() {
  api
    .powerSaver()
    .then((on) => {
      motion.saver = on;
      apply();
    })
    .catch(() => {});
}

let started = false;
export function startMotion(): void {
  if (started || typeof window === 'undefined') return;
  started = true;
  const mq = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  motion.reduce = !!mq?.matches;
  mq?.addEventListener?.('change', (e) => {
    motion.reduce = e.matches;
    apply();
  });
  apply();
  checkSaver();
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) checkSaver();
  });
  window.addEventListener('focus', checkSaver);
}
