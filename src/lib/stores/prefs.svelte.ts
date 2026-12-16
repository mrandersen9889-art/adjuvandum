/**
 * Display preferences: theme, contrast and text size; action sounds and their volume (Phase 10).
 *
 * These are not household data, so they live in the window's own local storage
 * rather than the encrypted database. That way they also apply on the Unlock
 * screen, before the database is open.
 *
 * Windows' own light/dark and contrast settings are followed through
 * matchMedia *listeners*: Windows tells us when they change, so nothing polls.
 */

export type ThemePref = 'system' | 'dark' | 'light';
export type ContrastPref = 'system' | 'normal' | 'high';

export const TEXT_MIN = 100;
export const TEXT_MAX = 200;
export const TEXT_STEP = 10;

const KEY = 'adjuvandum.prefs';

export const prefs = $state({
  theme: 'system' as ThemePref,
  contrast: 'system' as ContrastPref,
  textScale: 100,
  /** Action sounds in everyday use (author, 2026-12-02: on at first, with a switch and volume). */
  sound: true,
  /** 0 to 100. */
  volume: 60,
});

/** What is actually showing right now, after following Windows. */
export const resolved = $state({ theme: 'dark' as 'dark' | 'light', highContrast: false });

function media(q: string): MediaQueryList | null {
  return typeof window !== 'undefined' && window.matchMedia ? window.matchMedia(q) : null;
}

export function applyPrefs(): void {
  const darkMq = media('(prefers-color-scheme: dark)');
  const lightMq = media('(prefers-color-scheme: light)');
  const contrastMq = media('(prefers-contrast: more)');
  // Dark is the fallback when Windows gives no answer.
  const systemTheme = lightMq?.matches && !darkMq?.matches ? 'light' : 'dark';
  resolved.theme = prefs.theme === 'system' ? systemTheme : prefs.theme;
  // Emergency mode is always dark (spec, "Light or dark").
  if (document.documentElement.dataset.emergency === 'on') resolved.theme = 'dark';
  resolved.highContrast = prefs.contrast === 'system' ? !!contrastMq?.matches : prefs.contrast === 'high';

  const root = document.documentElement;
  root.dataset.theme = resolved.theme;
  if (resolved.highContrast) root.dataset.contrast = 'high';
  else delete root.dataset.contrast;
  root.style.fontSize = `${prefs.textScale}%`;
}

function save(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    /* storage unavailable: preferences just won't persist */
  }
}

export function loadPrefs(): void {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const p = JSON.parse(raw);
      if (['system', 'dark', 'light'].includes(p.theme)) prefs.theme = p.theme;
      if (['system', 'normal', 'high'].includes(p.contrast)) prefs.contrast = p.contrast;
      if (typeof p.textScale === 'number') prefs.textScale = clampScale(p.textScale);
      if (typeof p.sound === 'boolean') prefs.sound = p.sound;
      if (typeof p.volume === 'number') prefs.volume = Math.min(100, Math.max(0, Math.round(p.volume)));
    }
  } catch {
    /* ignore damaged or missing preferences */
  }
  applyPrefs();
  for (const q of ['(prefers-color-scheme: dark)', '(prefers-contrast: more)']) {
    media(q)?.addEventListener?.('change', applyPrefs);
  }
}

function clampScale(n: number): number {
  return Math.min(TEXT_MAX, Math.max(TEXT_MIN, Math.round(n / TEXT_STEP) * TEXT_STEP));
}

export function setTheme(t: ThemePref): void {
  prefs.theme = t;
  applyPrefs();
  save();
}
export function setContrast(c: ContrastPref): void {
  prefs.contrast = c;
  applyPrefs();
  save();
}
export function setTextScale(n: number): void {
  prefs.textScale = clampScale(n);
  applyPrefs();
  save();
}
export function setSound(on: boolean): void {
  prefs.sound = on;
  save();
}
export function setVolume(n: number): void {
  prefs.volume = Math.min(100, Math.max(0, Math.round(n)));
  save();
}
export function toggleHighContrast(): void {
  setContrast(resolved.highContrast ? 'normal' : 'high');
}
