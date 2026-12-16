/**
 * Batch C screens: the spending split, Shopping trip mode (check off, finish,
 * put away), where a product is bought, Medicines with the dosing guide, and
 * the everyday-pantry figure on the Hunker-Down Test. The list, the default
 * split, days of supply and the dosing tables are checked in src-tauri
 * (shopping/tests.rs, medicine/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav, nav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { allocate, cents } from '../src/lib/shopping';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
});

async function boot(where: 'shopping' | 'medicines' | 'testrun', title: string) {
  const b = useBackend('unlocked');
  const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
  const felix = await b.api.savePerson(null, { name: 'Felix', birthDate: '2023-12-20' } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  const dlg = screen.queryByRole('dialog');
  if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
  return {
    b, u, jacob, felix,
    open: async () => {
      flushSync(() => go(where));
      await screen.findByRole('heading', { name: title, level: 1 });
      await waitFor(() => expect(screen.queryByText('Loading…')).toBeNull());
    },
  };
}

describe('The spending split', () => {
  it('fills tiers in order and passes unused money on', () => {
    const lines = [
      { key: 'water', tier: 1, costCents: 3000 },
      { key: 'beans', tier: 1, costCents: 3000 },
      { key: 'radio', tier: 2, costCents: 2500 },
      { key: 'cards', tier: 4, costCents: null },
    ];
    const { tiers, fit } = allocate(lines, 10000, [{ tier: 1, pct: 50 }, { tier: 2, pct: 40 }, { tier: 4, pct: 10 }]);
    expect(fit).toEqual({ water: 'fits', beans: 'over', radio: 'fits', cards: 'unpriced' });
    // Tier 1: $50 share, $30 used, $20 goes on; tier 2: $40 + $20 = $60, $25 used.
    expect(tiers.map((t) => [t.tier, t.availCents, t.usedCents])).toEqual([[1, 5000, 3000], [2, 6000, 2500], [4, 4500, 0]]);
    expect(cents('12.5')).toBe(1250);
    expect(cents('')).toBeNull();
  });
});

describe('Shopping trip mode', () => {
  it('checks off what was bought, finishes the trip and puts it in the stockpile', async () => {
    const { b, u, open } = await boot('shopping', 'Shopping trip');
    const ibu = await b.api.createEntry({ name: 'Ibuprofen', categoryId: 'cat2', critical: true } as never, null, []);
    const lamp = await b.api.createEntry({ name: 'Lantern', categoryId: 'cat3', critical: true } as never, null, []);
    await open();
    expect(screen.getByText(/everyday groceries and supplies are not tracked/)).toBeTruthy();
    // The default split from the list: one line in each of two tiers.
    expect((screen.getByRole('spinbutton', { name: 'Percent for Physiological' }) as HTMLInputElement).value).toBe('50');
    await u.type(screen.getByRole('spinbutton', { name: 'Amount (US dollars)' }), '20');
    await u.click(screen.getByRole('checkbox', { name: /Ibuprofen/ }));
    await u.type(screen.getByRole('spinbutton', { name: 'Price paid, all of them (US dollars)' }), '6');
    expect(screen.getAllByText('Fits the budget').length).toBeGreaterThan(0);
    await expectNoA11yViolations('the shopping trip');
    await u.click(screen.getByRole('button', { name: 'Finish the trip (1 checked)' }));
    expect((await screen.findAllByText(/1 item put away in the stockpile/)).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/Add the dates at home for: Ibuprofen/).length).toBeGreaterThan(0);
    expect((await b.api.products()).find((p) => p.id === ibu)!.onHand).toBe(1);
    expect((await b.api.shoppingTrips())[0].spentCents).toBe(600);
    // The lantern is still on the list; ibuprofen is not short of two yet, so it is too.
    expect(screen.getByRole('checkbox', { name: /Lantern/ })).toBeTruthy();
    void lamp;
  });

  it('links to the Goals stock targets it comes from, and back (flowchart gap, 2026-12-15)', async () => {
    const { u, open } = await boot('shopping', 'Shopping trip');
    await open();
    await u.click(screen.getByRole('button', { name: 'Goals (stock targets) ›' }));
    await waitFor(() => expect(document.activeElement?.id).toBe('targets-h'));
    await u.click(screen.getByRole('button', { name: 'Shopping trip ›' }));
    expect(await screen.findByRole('heading', { name: 'Shopping trip', level: 1 })).toBeTruthy();
  });

  it('refuses a split that does not add to 100, and keeps one that does', async () => {
    const { b, u, open } = await boot('shopping', 'Shopping trip');
    await b.api.createEntry({ name: 'Ibuprofen', categoryId: 'cat2', critical: true } as never, null, []);
    await b.api.createEntry({ name: 'Lantern', categoryId: 'cat3', critical: true } as never, null, []);
    await open();
    const p1 = screen.getByRole('spinbutton', { name: 'Percent for Physiological' });
    await u.clear(p1);
    await u.type(p1, '70');
    expect(screen.getByRole('alert').textContent).toContain('must add up to 100%');
    expect((screen.getByRole('button', { name: 'Save as my split' }) as HTMLButtonElement).disabled).toBe(true);
    const p2 = screen.getByRole('spinbutton', { name: 'Percent for Safety' });
    await u.clear(p2);
    await u.type(p2, '30');
    await u.click(screen.getByRole('button', { name: 'Save as my split' }));
    await screen.findByRole('button', { name: 'Go back to the default' });
    expect((await b.api.shoppingList()).splitIsCustom).toBe(true);
  });
});

describe('Where to buy it', () => {
  it('sets the kind of vendor and adds a store from the product', async () => {
    const { b, u } = await boot('shopping', 'Shopping trip');
    const ibu = await b.api.createEntry({ name: 'Ibuprofen', categoryId: 'cat2' } as never, null, []);
    const { default: VendorCard } = await import('../src/lib/components/VendorCard.svelte');
    document.body.innerHTML = '';
    render(VendorCard, { productId: ibu });
    await u.selectOptions(await screen.findByRole('combobox', { name: 'Kind of vendor' }), 'Pharmacy');
    expect(screen.getByText(/For example: Walgreens, CVS Pharmacy/)).toBeTruthy();
    await u.type(screen.getByRole('textbox', { name: "New store's name" }), 'Walgreens Dodge');
    await u.click(screen.getByRole('button', { name: 'Add store' }));
    expect(((await screen.findByRole('checkbox', { name: /Walgreens Dodge/ })) as HTMLInputElement).checked).toBe(true);
    await u.click(screen.getByRole('button', { name: 'Save where to buy it' }));
    await waitFor(async () => expect((await b.api.productVendor(ibu)).vendorKind).toBe('Pharmacy'));
    expect((await b.api.productVendor(ibu)).storeIds.length).toBe(1);
    await expectNoA11yViolations('where to buy it');
  });

  it('is part of Create New Entry, before the product exists', async () => {
    const { u } = await boot('shopping', 'Shopping trip');
    const { default: VendorCard } = await import('../src/lib/components/VendorCard.svelte');
    document.body.innerHTML = '';
    render(VendorCard, { idPrefix: 'new-vendor' });
    expect(await screen.findByRole('group', { name: 'Where to buy it (optional)' })).toBeTruthy();
    await u.selectOptions(await screen.findByRole('combobox', { name: 'Kind of vendor' }), 'Grocery store');
    expect(screen.queryByRole('button', { name: 'Save where to buy it' })).toBeNull();
  });
});

describe('Medicines', () => {
  it('adds a prescription that runs short as critical, and shows a child dose from the table', async () => {
    const { b, u, open, jacob, felix } = await boot('medicines', 'Medicines');
    const rx = await b.api.createEntry({ name: 'Lisinopril', categoryId: 'cat2', attributes: { units_per_package: 10, kind: 'prescription' } } as never,
      { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await b.api.createEntry({ name: "Children's Tylenol", categoryId: 'cat2', attributes: { units_per_package: 120 } } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await open();
    await u.click(screen.getByRole('button', { name: 'Add a medicine or supplement' }));
    const form = screen.getByRole('form', { name: 'Add a medicine or supplement' });
    await u.selectOptions(within(form).getByRole('combobox', { name: 'For' }), jacob);
    await u.selectOptions(within(form).getByRole('combobox', { name: 'Medicine' }), rx);
    await u.type(within(form).getByRole('spinbutton', { name: 'Dose' }), '1');
    await u.click(within(form).getByRole('checkbox', { name: 'Morning' }));
    await u.click(within(form).getByRole('checkbox', { name: 'Evening' }));
    await u.type(within(form).getByRole('textbox', { name: 'Notes' }), 'Take with water');
    await u.click(within(form).getByRole('button', { name: 'Save' }));
    const jims = await screen.findByRole('region', { name: 'Jacob' });
    expect(within(jims).getByText('Critical')).toBeTruthy();
    expect(within(jims).getByText(/5 days left: refill now/)).toBeTruthy();
    expect(within(jims).getByText('Note: Take with water')).toBeTruthy();
    // A child's dose, from the published table, with its source.
    await b.api.saveMedicine(null, { productId: (await b.api.products()).find((p) => p.name === "Children's Tylenol")!.id, personId: felix, dose: 5, doseUnit: 'mL',
      times: [], asNeeded: true } as never);
    flushSync(() => go('dashboard'));
    await open();
    await u.click(await screen.findByRole('button', { name: "Dosing for Felix: Children's Tylenol" }));
    const dose = await screen.findByRole('region', { name: "Dosing for Felix: Children's Tylenol" });
    expect(within(dose).getByText(/For Felix: 5 mL \(160 mg\)/)).toBeTruthy();
    expect(within(dose).getByText(/American Academy of Pediatrics/)).toBeTruthy();
    await expectNoA11yViolations('medicines');
  });

  it('is reached from each profile on Household: adding the first, or at that person (flowchart gap, 2026-12-15)', async () => {
    const { b, u } = await boot('medicines', 'Medicines');
    flushSync(() => go('household'));
    // None yet: the link opens the form with that person chosen.
    await u.click(await screen.findByRole('button', { name: 'Medicines: none yet for Jacob on the Medicines screen. Open it.' }));
    const form = await screen.findByRole('form', { name: 'Add a medicine or supplement' });
    const jimId = (await b.api.household()).find((p) => p.name === 'Jacob')!.id;
    expect((within(form).getByRole('combobox', { name: 'For' }) as HTMLSelectElement).value).toBe(jimId);
    // With one: the link lands on that person's heading.
    const rx = await b.api.createEntry({ name: 'Lisinopril', categoryId: 'cat2', attributes: { units_per_package: 10 } } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await b.api.saveMedicine(null, { productId: rx, personId: jimId, dose: 1, times: ['morning'], asNeeded: false } as never);
    flushSync(() => go('dashboard'));
    flushSync(() => go('household'));
    await u.click(await screen.findByRole('button', { name: 'Medicines: 1 for Jacob on the Medicines screen. Open it.' }));
    await waitFor(() => expect(document.activeElement?.textContent).toBe('Jacob'));
    expect(nav.current).toBe('medicines');
  });

  it('opens the dosing reference with the "never" list and the under-2 note', async () => {
    const { u, open } = await boot('medicines', 'Medicines');
    await open();
    await u.click(screen.getByText("Children's dosing reference"));
    expect(await screen.findByText(/baby under 12 weeks old is an emergency/)).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Under 2, when no doctor or pharmacist can be reached' })).toBeTruthy();
    expect(screen.getByText(/at your own risk/)).toBeTruthy();
    expect(nav.current).toBe('medicines');
  });
});

describe('The everyday pantry', () => {
  it('is saved on the Hunker-Down Test and never counted', async () => {
    const { b, u, open } = await boot('testrun', 'Hunker-Down Test');
    await open();
    const f = screen.getByRole('spinbutton', { name: 'Everyday pantry would last about (days)' });
    await u.type(f, '10');
    await u.click(within(f.closest('.pantry') as HTMLElement).getByRole('button', { name: 'Save' }));
    await waitFor(async () => expect(await b.api.pantryDays()).toBe(10));
  });
});

describe('A USDA food with no portion sizes', () => {
  it('still offers a serving size, so the estimates can appear', async () => {
    const b = useBackend('unlocked');
    (b.api as unknown as Record<string, unknown>).usdaFood = async (id: number) => ({
      fdcId: id, description: 'Tomato, roma', category: 'Vegetables and Vegetable Products', source: 'Foundation', portions: [],
    });
    const { default: ReferenceFood } = await import('../src/lib/components/ReferenceFood.svelte');
    const attrs: Record<string, unknown> = { reference_fdc_id: 1999634 };
    const u = userEvent.setup();
    render(ReferenceFood, { props: { attrs } });
    expect(await screen.findByText(/USDA lists no portion sizes for this food/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: '100 g' }));
    expect(attrs.serving_size_g).toBe(100);
  });
});
