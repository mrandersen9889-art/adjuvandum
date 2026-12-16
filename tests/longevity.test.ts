/**
 * Batch F: the Longevity card (five ratings on the Adjuvandum Longevity Standard,
 * where each came from, the household's own ratings, the high-to-low-tech
 * spectrum) and Inventory sorted by longevity. The scoring, FoodKeeper and the
 * materials are checked in src-tauri/src/longevity/tests.rs.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

describe('Longevity', () => {
  it('rates a product on five parts, says where each came from, takes the household\'s own rating, and shows the spectrum', async () => {
    const b = useBackend('unlocked');
    const id = await b.api.createEntry({ name: 'Nonstick frying pan', categoryId: 'cat3' } as never, null, []);
    const { default: LongevityCard } = await import('../src/lib/components/LongevityCard.svelte');
    const u = userEvent.setup();
    render(LongevityCard, { productId: id });
    const card = await screen.findByRole('region', { name: 'Longevity' });
    await within(card).findByText(/of 100 on the Adjuvandum Longevity Standard/);
    const repair = within(card).getByRole('combobox', { name: /Repairability/ }) as HTMLSelectElement;
    expect(repair.value).toBe('1');
    expect(within(card).getByText('from its material')).toBeTruthy();
    // The spectrum, from high tech to low.
    expect(within(card).getByRole('heading', { name: 'Cooking pan: from high tech to low' })).toBeTruthy();
    expect(within(card).getByText('Cast-iron or carbon-steel pan (low)')).toBeTruthy();
    // The household's own rating wins.
    await u.selectOptions(repair, '4');
    await u.click(within(card).getByRole('button', { name: 'Save my ratings' }));
    await within(card).findByRole('button', { name: 'Go back to the defaults' });
    expect(within(card).getByText('your rating')).toBeTruthy();
    expect((await b.api.longevity(id)).edited).toBe(true);
    // The standard, defined.
    await u.click(within(card).getByText('The Adjuvandum Longevity Standard'));
    expect(within(card).getByRole('rowheader', { name: /Dependency \(25%\)/ })).toBeTruthy();
    await expectNoA11yViolations('the longevity card');
    await u.click(within(card).getByRole('button', { name: 'Go back to the defaults' }));
    await waitFor(async () => expect((await b.api.longevity(id)).edited).toBe(false));
  });

  it('Inventory shows each score and sorts by it', async () => {
    const b = useBackend('unlocked');
    const pan = await b.api.createEntry({ name: 'Nonstick frying pan', categoryId: 'cat3' } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await b.api.createEntry({ name: 'Unrated thing', categoryId: 'cat3' } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await b.api.saveLongevity(pan, { service: 5 });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const dlg = screen.queryByRole('dialog');
    if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    flushSync(() => go('inventory'));
    expect(await screen.findByRole('columnheader', { name: 'Longevity' })).toBeTruthy();
    // Click the heading: greatest first; the unrated item stays at the bottom either way.
    await u.click(screen.getByRole('button', { name: 'Longevity' }));
    expect(screen.getByRole('columnheader', { name: /Longevity/ }).getAttribute('aria-sort')).toBe('descending');
    const first = screen.getAllByRole('row')[1];
    expect(within(first).getByRole('rowheader').textContent).toContain('Nonstick frying pan');
    await u.click(screen.getByRole('button', { name: /Longevity/ }));
    expect(screen.getByRole('columnheader', { name: /Longevity/ }).getAttribute('aria-sort')).toBe('ascending');
    expect(within(screen.getAllByRole('row')[2]).getByRole('rowheader').textContent).toContain('Unrated thing');
  });
});
