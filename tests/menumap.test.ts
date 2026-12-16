/**
 * Menu map (author, 2026-12-03): the whole app in the sidebar's order, each name opening its
 * screen, and the Tutorial's lesson plan. Each tab the map names must exist on its screen.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, nav, resetNav, SCREENS, type ScreenId } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { PLACES, mapStops } from '../src/lib/menuMap';
import { readFileSync } from 'node:fs';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
});

describe('Menu map', () => {
  it('covers every screen once, in the sidebar order, and its names open the screens', async () => {
    const ids = mapStops().map((s) => s.id);
    for (const s of SCREENS.filter((d) => d.id !== 'emergency')) expect(ids, s.id).toContain(s.id);
    expect(ids).toContain('declare');
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids[0]).toBe('dashboard');

    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Menu map' }));
    await screen.findByRole('heading', { name: 'Menu map', level: 1 });
    expect(screen.getByRole('heading', { name: 'Assessment', level: 2 })).toBeTruthy();
    expect(screen.getByText(/Tabs: Products · Create new entry · Water/)).toBeTruthy();
    await expectNoA11yViolations('menu map');
    const planning = screen.getByRole('heading', { name: 'Planning', level: 2 }).closest('section')!;
    await u.click(within(planning).getByRole('button', { name: 'Goals' }));
    expect(nav.current).toBe('goals');
  });

  it('every tab it names is on its screen', async () => {
    useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    for (const [id, labels] of Object.entries(PLACES) as [ScreenId, string[]][]) {
      if (id === 'community') {
        // The Village's tabs show once the household is set up there: check its tab list instead.
        const src = readFileSync('src/lib/screens/Community.svelte', 'utf8');
        for (const label of labels) expect(src, label).toContain(`label: '${label}'`);
        continue;
      }
      go(id);
      await screen.findByRole('heading', { level: 1, name: SCREENS.find((s) => s.id === id)!.title });
      for (const label of labels) {
        const found = await screen.findAllByRole('button', { name: new RegExp(`^${label.replace(/[?()]/g, '\$&')}`) });
        expect(found.length, `${id}: ${label}`).toBeGreaterThan(0);
      }
    }
  });
});
