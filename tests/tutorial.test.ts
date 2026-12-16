/**
 * Tutorial (written 2026-12-04): a tour of the Menu map's stops, in order, with a lesson at each.
 * Every stop needs a lesson; the tour opens screens but never declares an emergency or locks.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, nav, resetNav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { mapStops } from '../src/lib/menuMap';
import { LESSONS } from '../src/lib/tutorial';
import { tour, endTour } from '../src/lib/stores/tour.svelte';
import { drill } from '../src/lib/stores/drill.svelte';
import { practice } from '../src/lib/stores/practice.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
  tour.active = false;
  drill.active = false;
  practice.on = false;
  tour.index = 0;
  try {
    localStorage.clear();
  } catch {
    /* none */
  }
});

describe('Tutorial', () => {
  it('has a lesson for every stop on the Menu map, and none left over', () => {
    const ids = mapStops().map((s) => s.id);
    for (const id of ids) expect(LESSONS[id as keyof typeof LESSONS]?.text, id).toBeTruthy();
    expect(Object.keys(LESSONS).sort()).toEqual([...ids].sort());
  });

  it('walks the stops in order, opening each screen, and finishes back on the Tutorial', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('tutorial');
    await screen.findByRole('heading', { name: 'Tutorial', level: 1 });
    expect(screen.getByRole('heading', { name: 'Parameters', level: 2 })).toBeTruthy();
    await expectNoA11yViolations('tutorial page');

    await u.click(screen.getByRole('button', { name: 'Start the tour' }));
    // First a practice sign-in, with the PIN it gives (author, 2026-12-10); a wrong one only repeats it.
    const demo = await screen.findByRole('dialog', { name: 'Signing in' });
    expect(within(demo).getByText(/nothing here is real/)).toBeTruthy();
    await expectNoA11yViolations('tutorial: practice sign-in');
    await u.type(within(demo).getByLabelText('PIN'), 'my-real-pin{Enter}');
    expect(within(demo).getByRole('alert').textContent).toMatch(/the PIN is "practice"/);
    await u.type(within(demo).getByLabelText('PIN'), 'practice{Enter}');
    expect(screen.queryByRole('dialog', { name: 'Signing in' })).toBeNull();
    expect(nav.current).toBe('dashboard');
    const bar = () => screen.getByRole('region', { name: 'Tutorial' });
    expect(within(bar()).getByText(/stop 1 of/)).toBeTruthy();
    await expectNoA11yViolations('tour bar');

    // Next walks the screen's parts first; Skip moves straight on (parts: the test below).
    const onTo = (title: string) => within(bar()).queryByRole('button', { name: `Skip to ${title}` }) ?? within(bar()).getByRole('button', { name: `Next: ${title}` });
    await u.click(onTo('Household'));
    expect(nav.current).toBe('household');
    expect(within(bar()).getByText(/Parameters › People/)).toBeTruthy();
    await u.click(within(bar()).getByRole('button', { name: 'Back' }));
    expect(nav.current).toBe('dashboard');

    // Every remaining stop: the screens open; the actions are explained, never done.
    const all = mapStops();
    for (let i = 1; i < all.length; i++) {
      // A screen's parts are found a moment after it opens; a click then may step into a part first.
      for (let n = 0; tour.index !== i && n < 40; n++) await u.click(onTo(all[i].title));
      expect(tour.index).toBe(i);
      if (!['where', 'declare', 'search', 'lock'].includes(all[i].id)) expect(nav.current).toBe(all[i].id);
      expect(emergency.open).toBe(false);
      expect(screen.queryByRole('heading', { name: /Unlock/i })).toBeNull();
    }
    while (!within(bar()).queryByRole('button', { name: 'Finish the tour' })) await u.click(within(bar()).getByRole('button', { name: /^Next part/ }));
    await u.click(within(bar()).getByRole('button', { name: 'Finish the tour' }));
    expect(tour.active).toBe(false);
    expect(nav.current).toBe('tutorial');
    expect(screen.queryByRole('region', { name: 'Tutorial' })).toBeNull();
  });

  /** Author, 2026-12-07: "more guided ... as a whole and its various parts": it points and explains, asking nothing. */
  it('points at each part of a screen in turn, then moves on', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('tutorial');
    await screen.findByRole('heading', { name: 'Tutorial', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Start the tour at Readiness' }));
    const bar = () => screen.getByRole('region', { name: 'Tutorial' });
    const first = await within(bar()).findByRole('button', { name: /^Next part: / });
    const title = first.textContent!.replace('Next part: ', '');
    await u.click(first);
    expect(within(bar()).getByText((t) => t.startsWith('Part 1 of ') && t.endsWith(`: ${title}`))).toBeTruthy();
    const spot = document.querySelector('.tour-spot');
    expect(spot?.textContent).toContain(title);
    await expectNoA11yViolations('tour pointing at a part');
    await u.click(within(bar()).getByRole('button', { name: 'Back' }));
    expect(document.querySelector('.tour-spot')).toBeNull();
    expect(nav.current).toBe('readiness');
    await u.click(within(bar()).getByRole('button', { name: /^Skip to / }));
    expect(nav.current).not.toBe('readiness');
  });

  /** Author, 2026-12-07: "Practice Household could be invited but not required". */
  it('offers a practice household, shows it on every screen, and leaves it', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(screen.queryByRole('region', { name: 'Practice household' })).toBeNull();
    go('tutorial');
    await screen.findByRole('heading', { name: 'Tutorial', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Open the practice household' }));
    const banner = await screen.findByRole('region', { name: 'Practice household' });
    expect(banner.textContent).toMatch(/nothing here is saved/);
    expect(nav.current).toBe('dashboard');
    go('inventory');
    expect(await screen.findByRole('region', { name: 'Practice household' })).toBeTruthy();
    await expectNoA11yViolations('practice banner');
    await u.click(within(screen.getByRole('region', { name: 'Practice household' })).getByRole('button', { name: 'Leave practice' }));
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(screen.queryByRole('region', { name: 'Practice household' })).toBeNull();
  });

  /** Author, 2026-12-07: the practice household guides 'preparing for a disaster, then going live in a disaster, then coming out'. */
  it('walks the practice family through a winter storm: before, during and after', async () => {
    const b = useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('tutorial');
    await screen.findByRole('heading', { name: 'Tutorial', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Walk through a winter storm' }));
    const bar = () => screen.getByRole('region', { name: 'Practice storm' });
    await screen.findByRole('region', { name: 'Practice storm' });
    expect(screen.getByRole('region', { name: 'Practice household' })).toBeTruthy();
    expect(bar().textContent).toMatch(/Before:.*Meet the practice family/);
    expect(nav.current).toBe('household');
    await expectNoA11yViolations('practice storm bar');
    const next = () => u.click(within(bar()).getByRole('button', { name: /^Next: / }));
    for (let i = 0; i < 4; i++) await next();
    expect(nav.current).toBe('risk');
    await u.click(within(bar()).getByRole('button', { name: /Rate the storm highly likely/ }));
    await vi.waitFor(() => expect(within(bar()).getByRole('status').textContent).toMatch(/Mitigate/));
    await next();
    await u.click(within(bar()).getByRole('button', { name: /Make the goal/ }));
    await vi.waitFor(async () => expect((await b.api.goals()).some((g: { title: string }) => g.title.startsWith('Winter storm:'))).toBe(true));
    await next();
    await next();
    expect(bar().textContent).toMatch(/During:/);
    await u.click(within(bar()).getByRole('button', { name: 'Declare the winter storm' }));
    await vi.waitFor(async () => expect((await b.api.emergencyState()).active).toBe(true));
    expect(nav.current).toBe('emergency');
    expect(await b.api.emergencyMode()).toBe(true);
    await next();
    await u.click(within(bar()).getByRole('button', { name: 'Go to reduced rations' }));
    await vi.waitFor(async () => expect((await b.api.emergencyState()).rations).toBe('reduced'));
    await next();
    await next();
    expect(bar().textContent).toMatch(/Day by day/);
    await next();
    expect(bar().textContent).toMatch(/After:/);
    await u.click(within(bar()).getByRole('button', { name: 'Move to recovery' }));
    await vi.waitFor(async () => expect((await b.api.emergencyState()).stage).toBe('recovery'));
    await next();
    await u.click(within(bar()).getByRole('button', { name: /End the storm/ }));
    await vi.waitFor(async () => expect((await b.api.emergencyState()).active).toBe(false));
    await next();
    expect(nav.current).toBe('reports');
    await u.click(within(bar()).getByRole('button', { name: 'Finish the storm' }));
    expect(screen.queryByRole('region', { name: 'Practice storm' })).toBeNull();
    await u.click(within(screen.getByRole('region', { name: 'Practice household' })).getByRole('button', { name: 'Leave practice' }));
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  });

  it('closing early keeps the place, and the page offers to continue there', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('tutorial');
    await screen.findByRole('heading', { name: 'Tutorial', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Start the tour at Readiness' }));
    expect(nav.current).toBe('readiness');
    expect(screen.getByText(/Assessment:/)).toBeTruthy(); // the first stop of a stage introduces it
    await u.click(screen.getByRole('button', { name: 'Close the tour' }));
    expect(tour.active).toBe(false);
    go('tutorial');
    expect(await screen.findByRole('button', { name: /^Continue the tour at Readiness/ })).toBeTruthy();
  });

  it('steps aside in Emergency mode', async () => {
    useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    tour.active = true;
    expect(await screen.findByRole('region', { name: 'Tutorial' })).toBeTruthy();
    emergency.open = true;
    await vi.waitFor(() => expect(screen.queryByRole('region', { name: 'Tutorial' })).toBeNull());
    emergency.open = false;
    endTour();
  });
});
