/**
 * Test setup. jsdom is a simulated browser; it lacks a few things a real
 * WebView2 window has, so they are stubbed here.
 */
import { vi, afterEach } from 'vitest';
import { cleanup } from '@testing-library/svelte';

// Windows' light/dark and contrast settings. Tests flip these to simulate Windows.
export const systemMedia = { dark: true, contrastMore: false };

const listeners = new Set<() => void>();
export function changeWindowsSetting(patch: Partial<typeof systemMedia>) {
  Object.assign(systemMedia, patch);
  listeners.forEach((l) => l());
}

window.matchMedia = ((query: string) => {
  const matches = () =>
    query.includes('prefers-color-scheme: dark')
      ? systemMedia.dark
      : query.includes('prefers-color-scheme: light')
        ? !systemMedia.dark
        : query.includes('prefers-contrast: more')
          ? systemMedia.contrastMore
          : false;
  return {
    get matches() {
      return matches();
    },
    media: query,
    onchange: null,
    addEventListener: (_: string, l: () => void) => listeners.add(l),
    removeEventListener: (_: string, l: () => void) => listeners.delete(l),
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  } as unknown as MediaQueryList;
}) as typeof window.matchMedia;

window.print = vi.fn();
Element.prototype.scrollIntoView = vi.fn();

afterEach(() => {
  cleanup();
  localStorage.clear();
});
