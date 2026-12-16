/**
 * Risk (author, 2026-12-07): "1 through 4 ... so long as it flows organically through the steps of
 * the app (i.e. parameters, to assessment... etc.)". Parameters: the tolerance and each adult's
 * check on Household. Assessment and planning: the register on Risk. The report is in Reports.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, nav, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function start() {
  const b = useBackend('unlocked');
  await b.api.savePerson(null, { name: 'Ann', birthDate: '1988-04-15' } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  return { u, b };
}

describe('Risk', () => {
  it('Parameters: the tolerance sets the case and length, and an adult takes the ten-choice check', async () => {
    const { u } = await start();
    flushSync(() => go('household'));
    const card = (await screen.findByRole('heading', { name: 'How we weigh risk' })).closest('section')!;
    await u.click(await within(card).findByLabelText(/Cautious/));
    await vi.waitFor(() => expect((within(card).getByLabelText(/Plan for the Hunker-Down/) as HTMLSelectElement).value).toBe('worst'));
    expect((within(card).getByLabelText(/^at the/) as HTMLSelectElement).value).toBe('long');

    await u.click(await within(card).findByRole('button', { name: 'Take the check (Ann)' }));
    const form = within(card).getByRole('form', { name: "Ann's ten choices" });
    expect(within(form).getByText('A: 2/10 of $20.00, 8/10 of $16.00')).toBeTruthy();
    await expectNoA11yViolations('risk-aversion check');
    await u.click(within(form).getByRole('button', { name: /Save Ann/ }));
    expect(within(card).getByRole('alert').textContent).toMatch(/each of the ten rows/);
    for (let n = 1; n <= 10; n++) {
      const row = within(form).getByRole('group', { name: `Choice ${n}` });
      await u.click(within(row).getByLabelText(n <= 5 ? /^A:/ : /^B:/));
    }
    await u.click(within(form).getByRole('button', { name: /Save Ann/ }));
    const row = await within(card).findByRole('row', { name: /Ann/ });
    expect(row.textContent).toMatch(/5.*risk averse.*0\.15 < r < 0\.41/);
  });

  it('Assessment and planning: a rated risk ranks first, is flagged above the tolerance, and becomes a goal', async () => {
    const { u, b } = await start();
    flushSync(() => go('risk'));
    await screen.findByRole('heading', { name: 'Risk', level: 1 });
    const storm = (await screen.findByRole('heading', { name: 'Winter storm or blizzard', level: 3 })).closest('article')!;
    expect(storm.textContent).toMatch(/Heat fails on day 2 of 4/);
    await u.selectOptions(within(storm).getByLabelText('How likely'), 'highly_likely');
    await u.selectOptions(within(storm).getByLabelText('Response'), 'accept');
    const again = (await screen.findByRole('heading', { name: 'Winter storm or blizzard', level: 3 })).closest('article')!;
    await vi.waitFor(() => expect(within(again).getByRole('note').textContent).toMatch(/Accepted, but very high is above/));
    expect(again.textContent).toMatch(/Score 15, very high, above the tolerance/);
    await expectNoA11yViolations('risk register');

    await u.click(within(again).getByRole('button', { name: 'Make the next step for Winter storm or blizzard a goal' }));
    expect((await screen.findAllByText(/Goal created: Winter storm or blizzard: Get a safe indoor heat source/)).length).toBeGreaterThan(0);
    expect((await b.api.goals()).some((g: { title: string }) => g.title.startsWith('Winter storm or blizzard:'))).toBe(true);

    await u.click(screen.getByRole('button', { name: /Change it in Household/ }));
    expect(nav.current).toBe('household');
  });
});
