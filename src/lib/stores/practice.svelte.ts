/**
 * The practice household (author, 2026-12-07: "Practice Household could be invited but not required").
 * Made up, kept only in memory by the backend (src-tauri/src/practice.rs); leaving, locking or closing
 * the app drops it. `n` changes on entering and leaving, so every screen reloads from the household now in use.
 */
import { api, today } from '../api';
import { resetNav, go } from './nav.svelte';
import { announce } from './announce.svelte';
import { drill } from './drill.svelte';
import { emergency } from './emergency.svelte';

export const practice = $state({ on: false, n: 0 });

export async function startPractice(): Promise<void> {
  const s = await api.practiceStart(today());
  // The practice household starts out of Emergency mode, whatever your own is in.
  emergency.open = false;
  practice.on = s.practice === true;
  practice.n++;
  resetNav();
  go('dashboard');
  announce('Practice household open. It is made up and kept only in memory; nothing here is saved. Leave it from the banner at the top.');
}

export async function leavePractice(): Promise<void> {
  await api.practiceEnd();
  drill.active = false;
  emergency.open = false;
  practice.on = false;
  practice.n++;
  resetNav();
  // Your own household reopens in the mode it was in.
  if (await api.emergencyMode().catch(() => false)) {
    emergency.open = true;
    go('emergency');
  }
  announce('Left the practice household. Your own household is back.');
}
