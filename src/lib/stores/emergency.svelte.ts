/**
 * Emergency mode: a mode the whole app runs in, not a separate window
 * (user request 2026-11-20: "we should be able to do what is needed to
 * respond to circumstances even in an emergency"). While it is on:
 *   - every screen stays reachable from the sidebar,
 *   - the app is dark only with no motion (html[data-emergency="on"]),
 *   - an emergency banner sits above every screen,
 *   - Emergency home (the terminal view) is the starting screen.
 * Declaring an emergency (on Emergency home) is separate: it starts the day
 * count, the ration check and the tighter reminders. Ctrl+E switches the
 * mode from anywhere.
 *
 * The app reopens in the mode it was left in (user request 2026-11-23): each
 * switch is saved in the encrypted database. A declared emergency alone does
 * not force the mode on at startup; a notice offers it instead.
 */
import { api } from '../api';
import { go, nav, type ScreenId } from './nav.svelte';

/** changed: bumped when an emergency is declared, ended or moves stage, so the banner rereads it. */
export const emergency = $state({ open: false, returnTo: 'dashboard' as ScreenId, changed: 0 });

export function toggleEmergency(): void {
  if (!emergency.open) {
    emergency.returnTo = nav.current === 'emergency' ? 'dashboard' : nav.current;
    emergency.open = true;
    go('emergency');
  } else {
    emergency.open = false;
    go(emergency.returnTo);
  }
  api.setEmergencyMode(emergency.open).catch(() => {});
  // The Table's own window follows (its text version in emergency mode).
  try {
    Promise.resolve(api.announceEmergencyMode(emergency.open)).catch(() => {});
  } catch {
    /* no other window to tell */
  }
}
