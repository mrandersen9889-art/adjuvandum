/**
 * Action sounds (spec, "Motion and sound"; Phase 10, author 2026-12-02): short tones
 * the app makes itself with the Web Audio API, so there are no sound files to bundle
 * or license.
 *
 *   save   a soft tick when something is saved
 *   done   two rising notes when a task, chore, drill or trip is finished
 *   alert  two falling notes when a new critical item appears
 *
 * On at first, with a switch and a volume in Settings. Quiet under Windows reduce
 * motion or battery saver, and in Emergency mode (which keeps its own single chime
 * for critical items). Each sound opens the audio device and closes it when the tone
 * ends, so nothing stays running between sounds (energy).
 */
import { isSave, onCall } from './api';
import { prefs } from './stores/prefs.svelte';
import { isCalm } from './stores/motion.svelte';

export type SoundKind = 'save' | 'done' | 'alert';

/** [frequency in Hz, start in seconds, length in seconds] */
const TUNES: Record<SoundKind, [number, number, number][]> = {
  save: [[880, 0, 0.07]],
  done: [[523.25, 0, 0.12], [783.99, 0.11, 0.22]],
  alert: [[659.25, 0, 0.16], [440, 0.16, 0.3]],
};

/** Calls that finish something: they play "done" rather than "save". */
const DONE = /^(runTask|kidsChoreDone|kidsPracticed|logDrill|tableSeal|finishTrip|reminderDone|signOffPractice|checkInGoal)$/;
/** Saves that are not the household's own action (unlocking, setup, opening a mode): no sound. */
const SILENT = /^(unlock|recover|restore|confirm|finish(Setup)?$|start[A-Z]|end[A-Z]|set(Emergency|Missing|Location|CurrentZip|HomeZip|ReportFavorite|MapPosition)|tidy|sort|community(Swap|Meet|Receive|Open|Accept|CardIn))/;

/** Whether a sound may play now. */
export function canPlay(): boolean {
  return prefs.sound && prefs.volume > 0 && !isCalm();
}

export function play(kind: SoundKind, force = false): void {
  if (!force && !canPlay()) return;
  try {
    const Ctx = (window as unknown as { AudioContext?: typeof AudioContext }).AudioContext;
    if (!Ctx) return;
    const ctx = new Ctx();
    const peak = 0.25 * (prefs.volume / 100);
    let end = 0;
    for (const [freq, at, len] of TUNES[kind]) {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = 'sine';
      o.frequency.value = freq;
      const t0 = ctx.currentTime + at;
      g.gain.setValueAtTime(0.0001, t0);
      g.gain.exponentialRampToValueAtTime(Math.max(peak, 0.0002), t0 + 0.01);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + len);
      o.connect(g).connect(ctx.destination);
      o.start(t0);
      o.stop(t0 + len);
      end = Math.max(end, at + len);
    }
    setTimeout(() => void ctx.close().catch(() => {}), (end + 0.1) * 1000);
  } catch {
    /* no sound device: nothing to do */
  }
}

/** The sound a finished call should make, if any. */
export function soundFor(name: string): SoundKind | null {
  if (DONE.test(name)) return 'done';
  if (SILENT.test(name)) return null;
  return isSave(name) ? 'save' : null;
}

let started = false;
/** Listen to every successful call. Started once, from main.ts. */
export function startSounds(): void {
  if (started) return;
  started = true;
  onCall((name) => {
    const k = soundFor(name);
    if (k) play(k);
  });
}
