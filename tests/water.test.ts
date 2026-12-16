/**
 * Inventory › Water (author, 2026-11-30): add water by container, see where it is and how long it
 * lasts, mark some used or refilled, and list sources that are never counted as stored.
 */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('Inventory › Water', () => {
  it('adds water by container and place, shows the days it lasts, and lists sources apart', async () => {
    const b = useBackend('unlocked');
    await b.api.createLocation(null, 'Basement', 'room');
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Water' }));
    expect(await screen.findByText('No stored water yet. Add it below.')).toBeTruthy();

    const form = screen.getByRole('region', { name: 'Add water' });
    await u.selectOptions(within(form).getByLabelText('Container'), '5-gallon jug');
    await u.clear(within(form).getByLabelText('How many'));
    await u.type(within(form).getByLabelText('How many'), '3');
    await u.selectOptions(within(form).getByLabelText('Where it is kept'), within(form).getByRole('option', { name: 'Basement' }));
    expect(within(form).getByText('That is 15 gallons.')).toBeTruthy();
    await u.click(within(form).getByRole('button', { name: 'Add water' }));

    const summary = await screen.findByRole('region', { name: 'Water' });
    expect(summary.textContent).toMatch(/15 gallons\s*stored\s*=\s*7\.5 days\s*for 2 people/);
    expect(summary.textContent).toMatch(/13 more to go/);
    const where = screen.getByRole('region', { name: 'Where it is' });
    expect(within(where).getByRole('cell', { name: 'Basement' })).toBeTruthy();
    expect(within(where).getByRole('cell', { name: '3 × 5-gallon jug' })).toBeTruthy();

    // Some used: 2 gallons left in each.
    await u.click(within(where).getByRole('button', { name: 'Some used: 5-gallon jug, Basement' }));
    await u.clear(screen.getByLabelText('Gallons left in each container'));
    await u.type(screen.getByLabelText('Gallons left in each container'), '2');
    await u.click(within(where).getByRole('button', { name: 'Save' }));
    expect(await within(screen.getByRole('region', { name: 'Water' })).findByText('6 gallons')).toBeTruthy();
    await u.click(within(screen.getByRole('region', { name: 'Where it is' })).getByRole('button', { name: 'Refilled today: 5-gallon jug, Basement' }));
    expect(await within(screen.getByRole('region', { name: 'Water' })).findByText('15 gallons')).toBeTruthy();

    // A source: listed, never counted.
    const sources = screen.getByRole('region', { name: 'Sources' });
    await u.type(within(sources).getByLabelText('Name'), 'Rain barrel by the garage');
    await u.click(within(sources).getByRole('button', { name: 'Add the source' }));
    expect(await within(sources).findByText('Rain barrel by the garage')).toBeTruthy();
    expect(within(screen.getByRole('region', { name: 'Water' })).getByText('15 gallons')).toBeTruthy();
    await expectNoA11yViolations('inventory: water');
  });
});
