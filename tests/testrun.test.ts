/**
 * Phase 6 screen: Hunker-Down Test. Done when a test household's run reproduces
 * hand-checked failure days (src-tauri testrun/tests.rs), the SWOT and actions
 * appear, and approved actions become goals. Here: the screen shows all of
 * it, by keyboard-reachable controls, with Narrator labels.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { stamp } from '../src/lib/api';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function start() {
  const b = useBackend('unlocked');
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('testrun'));
  await screen.findByRole('heading', { name: 'Hunker-Down Test', level: 1 });
  return { u, b };
}

describe('Hunker-Down Test', () => {
  it('picks a scenario and length, runs it, and shows failures, the grid, the SWOT and actions', async () => {
    const { u, b } = await start();
    // Omaha order: winter storm first; the three lengths come from the agencies.
    const pick = await screen.findByRole('group', { name: /Scenario/ });
    const radios = await within(pick).findAllByRole('radio');
    expect(radios).toHaveLength(15);
    expect((radios[0] as HTMLInputElement).checked).toBe(true);
    expect(within(pick).getByLabelText(/1\. Winter storm or blizzard/)).toBeTruthy();
    await u.click(screen.getByLabelText(/Catastrophic grid-down/));
    expect(screen.getByLabelText(/Likely: 2 months/)).toBeTruthy();
    expect((screen.getByLabelText(/Likely: 2 months/) as HTMLInputElement).checked).toBe(true);
    await expectNoA11yViolations('test run, before a run');
    await u.click(screen.getByRole('button', { name: /Run Catastrophic grid-down or cyberattack, 2 months/ }));

    const res = await screen.findByRole('region', { name: /Catastrophic grid-down or cyberattack, 2 months/ });
    expect(within(res).getByText(/Likely case, in order: Heat runs out on day 1; after fixing that, water is next on day 10/)).toBeTruthy();
    // The lifeline grid reads to Narrator one row at a time.
    expect(within(res).getByRole('rowheader', { name: /Energy.*fails on day 1/ })).toBeTruthy();
    expect(within(res).getByRole('rowheader', { name: /Food, Water, Shelter.*amber from day 7, fails on day 10/ })).toBeTruthy();
    expect(within(res).getByRole('rowheader', { name: /Communications.*not measured/ })).toBeTruthy();
    // Each failure opens to its fixes, with the range.
    await u.click(within(res).getByText(/Day 10: Water/));
    expect(within(res).getByText(/best 15, worst 9/)).toBeTruthy();
    expect(within(res).getByText(/Ruth \(Neighbors\): Has: Hand-pump well/)).toBeTruthy();
    // The written briefing.
    // A headline for each case, and a note that the cases are computed, not chosen.
    const cases = within(res).getByRole('list', { name: 'Three cases' });
    expect(cases.textContent).toMatch(/Best case: Heat runs out on day 1.*Likely case: Heat runs out on day 1.*Worst case: Heat runs out on day 1/s);
    expect(within(res).getByText(/not options to choose/)).toBeTruthy();
    await u.click(within(res).getByRole('button', { name: 'Written briefing' }));
    expect(within(res).getByRole('article', { name: 'Written briefing' }).textContent).toMatch(/Day 1: Heat .*Day 10: Water/);
    expect(within(res).getByRole('button', { name: 'Print the briefing' })).toBeTruthy();

    // SWOT and actions; approved actions become goals, once.
    const swot = screen.getByRole('region', { name: 'SWOT for this scenario' });
    for (const box of ['Strengths', 'Weaknesses', 'Opportunities', 'Threats']) expect(within(swot).getByRole('region', { name: box })).toBeTruthy();
    expect(within(swot).getByText(/Day 10: Water runs out/)).toBeTruthy();
    const make = within(swot).getByRole('button', { name: /^Create Goals?$/ }) as HTMLButtonElement;
    expect(make.disabled).toBe(true);
    await u.click(within(swot).getByRole('checkbox', { name: /Store about 4 more gallons of water/ }));
    await u.click(make);
    await within(swot).findByText(/1 goal added/);
    expect(b.api.goalsFromTestRuns()).toEqual(['Store about 4 more gallons of water']);
    expect((within(swot).getByRole('checkbox', { name: /Store about 4 more gallons of water.*already a goal/ }) as HTMLInputElement).disabled).toBe(true);
    // The message links to Goals › Active goals.
    expect(within(swot).getByRole('button', { name: 'Goals › Active goals' })).toBeTruthy();

    // After-action review.
    const aar = screen.getByRole('region', { name: 'After-action review' });
    await u.click(within(aar).getByRole('button', { name: 'Save the review' }));
    expect((await within(aar).findByRole('alert')).textContent).toMatch(/Say what happened/);
    await u.type(within(aar).getByLabelText('What happened'), 'Heat failed on day 1');
    await u.type(within(aar).getByLabelText('What changes'), 'Buy a wood stove');
    await u.click(within(aar).getByRole('button', { name: 'Save the review' }));
    await within(aar).findByText(/Heat failed on day 1 What changes: Buy a wood stove/);

    // The first run says there is nothing to compare with yet.
    expect(screen.getByRole('note', { name: 'Compared with your last run' }).textContent).toMatch(/none yet. This is the first saved run/);
    // Saved runs; a second run shows the first.
    const savedRuns = screen.getByRole('region', { name: 'Saved runs' });
    expect(within(savedRuns).getByText('Heat, day 1')).toBeTruthy();
    await u.click(screen.getByRole('button', { name: /Run Catastrophic grid-down/ }));
    await waitFor(() =>
      expect(screen.getByRole('note', { name: 'Compared with your last run' }).textContent).toMatch(new RegExp(`${stamp('2026-11-19T15:04:05Z')}, 2 months:\\s+first failure on day 1\\.\\s+No change\\.`)),
    );
    await expectNoA11yViolations('test run, with a result');
    expectAllControlsFocusable();
  });

  it('puts the first meal short on the visible food line, and says food is drawn three meals a day', async () => {
    const { u, b } = await start();
    // Food holds in the fake run: the Holding line says how it is drawn.
    await u.click(await screen.findByRole('button', { name: /^Run / }));
    let res = await screen.findByRole('region', { name: /, / });
    expect(within(res).getByText(/Holding: Food \(20 days to spare, drawn three meals a day\)/)).toBeTruthy();

    // Food fails at lunch on day 7 (author, 2026-12-05: on the line, not only in the folded detail).
    const run = b.api.runTest;
    b.api.runTest = async (s, d) => {
      const [id, r] = await run(s, d);
      r.failures = [{ key: 'food', name: 'Food', lifeline: 'food_water_shelter', need: 'food', detail: '5.5 days of shelf-stable food', productId: null, meal: 'lunch', day: 7, best: 8, worst: 6, remedies: [], people: [] }, ...r.failures];
      r.holds = [];
      return [id, r];
    };
    await u.click(screen.getByRole('button', { name: /^Run / }));
    res = await screen.findByRole('region', { name: /, / });
    await waitFor(() => expect(within(res).getByText(/^Day 7, at lunch: Food/)).toBeTruthy());
    await u.click(within(res).getByRole('button', { name: 'Written briefing' }));
    expect(within(res).getByRole('article', { name: 'Written briefing' }).textContent).toMatch(/Day 7, at lunch: Food/);
  });

  it('shows the sourced figures, lets the household change them, and resets them', async () => {
    const { u, b } = await start();
    const sec = await screen.findByRole('region', { name: 'Assumptions you can change' });
    expect(within(sec).getByText(/best is a frugal household in mild conditions/)).toBeTruthy();
    await u.click(await within(sec).findByText('Show the figures'));
    const heat = within(sec).getByLabelText('Fuel-heater hours a day, likely case') as HTMLInputElement;
    expect(heat.value).toBe('8');
    await u.clear(heat);
    await u.type(heat, '10');
    expect(within(sec).getByText('(source default 8)')).toBeTruthy();
    await u.click(within(sec).getByRole('button', { name: 'Save the figures' }));
    await within(sec).findByText(/Saved. The next run uses these figures/);
    expect(b.api.savedAssumptions().likely.heaterHours).toBe(10);
    // A bad figure is refused, and the message says which case.
    const water = within(sec).getByLabelText('Water, gallons per person a day, worst case');
    await u.clear(water);
    await u.type(water, '0.1');
    await u.click(within(sec).getByRole('button', { name: 'Save the figures' }));
    expect((await within(sec).findByRole('alert')).textContent).toMatch(/Worst case: water/);
    await u.click(within(sec).getByRole('button', { name: 'Reset to the sourced defaults' }));
    await within(sec).findByText(/Back to the sourced defaults/);
    expect(b.api.savedAssumptions().likely.heaterHours).toBe(8);
    // Sources are numbered at the bottom.
    expect(within(sec).getByText(/Ready.gov, "Water"/)).toBeTruthy();
    await expectNoA11yViolations('test run assumptions');
  });

  it('runs a length of the household\'s own (batch G), and refuses one out of range', async () => {
    const { u } = await start();
    await screen.findByRole('group', { name: /Scenario/ });
    await u.click(await screen.findByRole('radio', { name: 'Your own length' }));
    const days = screen.getByRole('spinbutton', { name: 'Days (1 to 730)' });
    await u.clear(days);
    await u.type(days, '800');
    await u.click(screen.getByRole('button', { name: /^Run .*800 days \(your own length\)/ }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/1 to 730/);
    await u.clear(days);
    await u.type(days, '45');
    await expectNoA11yViolations('test run, own length');
    await u.click(screen.getByRole('button', { name: /^Run .*45 days \(your own length\)/ }));
    expect(await screen.findByRole('region', { name: /45 days \(your own length\)/ })).toBeTruthy();
  });

  it('reorders the scenario picker', async () => {
    const { u } = await start();
    await screen.findByLabelText(/1\. Winter storm/);
    await u.click(screen.getByLabelText(/Flood and water-system loss/));
    expect((screen.getByRole('button', { name: 'Move up' }) as HTMLButtonElement).disabled).toBe(false);
    await u.click(screen.getByRole('button', { name: 'Move up' }));
    expect(screen.getByLabelText(/3\. Flood and water-system loss/)).toBeTruthy();
    await u.click(screen.getByLabelText(/1\. Winter storm/));
    expect((screen.getByRole('button', { name: 'Move up' }) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe('stamp', () => {
  it('shows a saved moment as local YYYY-MM-DD, HH:MM:SS', () => {
    const d = new Date(2026, 10, 20, 7, 5, 9); // local time
    expect(stamp(d.toISOString())).toBe('2026-11-20, 07:05:09');
  });
  it('falls back to the plain date when no time was kept', () => {
    expect(stamp('', '2026-11-19')).toBe('2026-11-19');
  });
});

describe('eventStamp', () => {
  it('shows the recorded time when the event was recorded on its own day, and the date alone when backdated', async () => {
    const { eventStamp } = await import('../src/lib/api');
    const at = new Date(2026, 10, 20, 9, 30, 0).toISOString();
    expect(eventStamp('2026-11-20', at)).toBe('2026-11-20, 09:30:00');
    expect(eventStamp('2026-11-18', at)).toBe('2026-11-18');
    expect(eventStamp('2026-11-18', undefined)).toBe('2026-11-18');
  });
});
