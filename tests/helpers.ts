/** Shared helpers for interface tests. */
import { vi, expect } from 'vitest';
import axe from 'axe-core';
import { makeFakeBackend } from './fakeBackend';

/** The fake backend currently in use; each test installs a fresh one. */
export const backend = { current: makeFakeBackend() };

export function useBackend(start: 'setup' | 'locked' | 'unlocked') {
  backend.current = makeFakeBackend(start);
  return backend.current;
}

/**
 * Replace src/lib/api's `api` object with one that forwards to the fake
 * backend. Call `vi.mock` with this in each test file.
 */
export async function mockApiModule(importOriginal: () => Promise<unknown>) {
  const orig = (await importOriginal()) as Record<string, unknown>;
  // After each call, tell the save listeners, as the real api does (batch B: live "!" counts).
  const noteCall = orig.noteCall as (name: string) => void;
  const api = new Proxy(
    {},
    {
      get:
        (_t, key: string) =>
        (...args: unknown[]) => {
          const r = (backend.current.api as Record<string, (...a: unknown[]) => unknown>)[key](...args);
          return r instanceof Promise ? r.then((v) => (noteCall(key), v)) : r;
        },
    },
  );
  return { ...orig, api };
}

/**
 * Run the axe accessibility checker over the page and fail on any problem.
 * Color contrast is checked separately (jsdom cannot compute rendered colors).
 */
export async function expectNoA11yViolations(label: string) {
  const result = await axe.run(document.body, {
    rules: { 'color-contrast': { enabled: false } },
  });
  const problems = result.violations.map(
    (v) => `${v.id}: ${v.help}\n    ${v.nodes.map((n) => n.target.join(' ')).join('\n    ')}`,
  );
  expect(problems, `Accessibility problems on ${label}`).toEqual([]);
}

/** Every visible control should be reachable with Tab. */
export function expectAllControlsFocusable() {
  const controls = document.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href]');
  const unreachable = [...controls].filter((el) => el.tabIndex < 0 && !el.hasAttribute('disabled'));
  expect(unreachable.map((e) => e.outerHTML.slice(0, 80))).toEqual([]);
}

export { vi };

/** The Village's four tabs (2026-11-30): open a part by its old name, through the tab that holds it. */
const VILLAGE_TAB: Record<string, string> = {
  Exchanges: 'Records',
  Requests: 'Records',
  'Aid ledger': 'Records',
  'This household': 'Households',
  'Paired households': 'Households',
  'Courier stick': 'Other ways to swap',
};
export async function villagePart(u: { click: (e: Element) => Promise<void> }, part: string) {
  const { screen } = await import('@testing-library/svelte');
  const tab = VILLAGE_TAB[part];
  await u.click(await screen.findByRole('button', { name: tab }));
  if (tab !== 'Other ways to swap') await u.click(await screen.findByRole('button', { name: part }));
}
