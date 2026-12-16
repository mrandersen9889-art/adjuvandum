/**
 * Batch B: the live critical and caution lists behind the "!" buttons and the
 * opening window.
 *
 * No polling (energy first). The lists are asked for:
 *   - when the app is unlocked (startAttention),
 *   - after every save (api's onSaved hook), several saves in a row folded into one ask,
 *   - once at local midnight, when dates roll over (one timer, re-armed each night).
 * Locking the app (stopAttention) clears the lists and the timer.
 */
import { api, onSaved, type Attention } from '../api';
import { play } from '../sound';

export const attention = $state({ data: null as Attention | null, open: false });

let stopSaves: (() => void) | null = null;
let midnight: ReturnType<typeof setTimeout> | null = null;
let queued = false;

export async function refreshAttention(): Promise<void> {
  try {
    const before = attention.data ? new Set(attention.data.critical.map((a) => a.key)) : null;
    attention.data = await api.attention();
    // A new critical item since the last look: the alert sound (not on first opening).
    if (before && attention.data.critical.some((a) => !before.has(a.key))) play('alert');
  } catch {
    // Keep the last lists; the next save or midnight tries again.
  }
}

function soon() {
  if (queued) return;
  queued = true;
  setTimeout(() => {
    queued = false;
    void refreshAttention();
  }, 0);
}

function armMidnight() {
  const now = new Date();
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 0, 0, 5);
  midnight = setTimeout(() => {
    void refreshAttention();
    armMidnight();
  }, next.getTime() - now.getTime());
}

/** Start keeping the lists live. Safe to call more than once. */
export function startAttention(): Promise<void> {
  if (!stopSaves) stopSaves = onSaved(soon);
  if (!midnight) armMidnight();
  return refreshAttention();
}

export function stopAttention(): void {
  stopSaves?.();
  stopSaves = null;
  if (midnight) clearTimeout(midnight);
  midnight = null;
  attention.data = null;
  attention.open = false;
}
