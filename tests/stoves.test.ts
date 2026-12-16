/**
 * Fuel & Heating (its own screen under Inventory since 2026-12-11), in three tabs after the author's slide (2026-12-13):
 * 1. Fuel and 2. Burners gather what the household has, in either direction with Inventory; 3. Stock and Use combines a
 * burner with one fuel, where it runs and its setting, checks it, and is what flows into Readiness.
 */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

async function open() {
  const { default: FuelHeating } = await import('../src/lib/screens/FuelHeating.svelte');
  render(FuelHeating, { target: document.body.appendChild(document.createElement('main')) });
  return screen.findByRole('heading', { name: 'Fuel & Heating', level: 1 });
}
const FUEL = '1. Fuel: what you have';
const USE = '3. Stock and Use: each burner with its fuel';
const ADDS_UP = 'What it adds up to: how long each fuel lasts';
type U = ReturnType<typeof userEvent.setup>;
const tab = (u: U, name: string) => u.click(screen.getByRole('button', { name }));
/** 2. Burners › Add: the burner waits, stored, until 3. Stock and Use. */
async function addBurner(u: U, kind: 'stove' | 'heater', pick: string, name?: string) {
  await tab(u, '2. Burners');
  const form = await screen.findByRole('form', { name: 'Add a stove, heater or light' });
  if (kind === 'heater') {
    await u.click(within(form).getByRole('radio', { name: /A heater/ }));
    await u.selectOptions(within(form).getByLabelText('From the list of common heaters'), pick);
  } else {
    await u.selectOptions(within(form).getByLabelText('Stove and fuel'), pick);
    await u.type(within(form).getByLabelText('Name'), name!);
  }
  await u.click(within(form).getByRole('button', { name: `Add the ${kind}` }));
  expect((await within(form).findByRole('status')).textContent).toMatch(/It is stored until you combine it with its fuel/);
  await u.click(within(form).getByRole('button', { name: 'Go to 3. Stock and Use ›' }));
  return screen.findByRole('region', { name: USE });
}

/** Author's slide "Fuel and Burner Format" (2026-12-13): 1. Fuel → 2. Burners → 3. Stock and Use, like Village and Barter. */
describe('Fuel & Heating', () => {
  it('fuel added on 1. Fuel goes into Inventory; a stove from 2. Burners is combined and counted on 3. Stock and Use', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    await open();
    expect(screen.getByRole('button', { name: '1. Fuel' }).getAttribute('aria-pressed')).toBe('true');
    const fuel = await screen.findByRole('region', { name: FUEL });
    expect(within(fuel).getByText('Denatured alcohol')).toBeTruthy();

    // "In either directions": fuel added here is an Inventory product too.
    const add = within(fuel).getByRole('form', { name: 'Add fuel' });
    await u.type(within(add).getByLabelText('Name, as on its label'), 'Lamp oil quart');
    await u.selectOptions(within(add).getByLabelText('Fuel type'), 'Kerosene');
    await u.type(within(add).getByLabelText('Fuel in each container'), '32');
    await u.selectOptions(within(add).getByLabelText('Measured in'), 'fl oz');
    await u.click(within(add).getByRole('button', { name: 'Add the fuel' }));
    expect(await within(fuel).findByText('Lamp oil quart')).toBeTruthy();

    // The sourced table is on 1. Fuel, folded away.
    const table = screen.getByRole('group', { name: 'The table' });
    await u.click(within(table).getByRole('button', { name: 'Survivalist and homestead fuels' }));
    expect(within(table).getByText('Dried dung')).toBeTruthy();
    await expectNoA11yViolations('fuel: 1. Fuel');

    const use = await addBurner(u, 'stove', 'alcohol', 'Spirit burner');
    const card = within(use).getByRole('group', { name: /^Spirit burner/ });
    // In use needs where it runs first: its safe use depends on it.
    await u.click(within(card).getByRole('radio', { name: 'In use' }));
    expect((await within(card).findByRole('status')).textContent).toMatch(/First choose where it runs/);
    await u.click(within(card).getByRole('radio', { name: 'Outdoors' }));
    expect(await within(card).findByText('Safe with these conditions.')).toBeTruthy();
    await u.click(within(card).getByRole('button', { name: 'Save the combination' }));
    expect((await within(card).findByRole('status')).textContent).toMatch(/Saved. Spirit burner with Alcohol: denatured alcohol or ethanol. It is stored/);
    await u.click(within(card).getByRole('radio', { name: 'In use' }));
    await u.type(await within(card).findByLabelText('Minutes a day for Spirit burner'), '25');
    await u.tab();
    // 2 × 946 ml at 100 ml (25 minutes) a day: about 19 days.
    const line = within(screen.getByRole('region', { name: ADDS_UP })).getByRole('group', { name: 'Alcohol: how long it lasts' });
    expect(await within(line).findByText(/lasts 19 days/)).toBeTruthy();
    await expectNoA11yViolations('fuel: 3. Stock and Use');
  });

  /** Author, 2026-12-13: Low, Medium and High, "Medium is the middle ground"; a container used up at step 3. */
  it('a heater runs at Low, Medium or High, shows how long its fuel lasts at each, and a container is used up', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    await open();
    const use = await addBurner(u, 'heater', 'test_kero_heater');
    const card = within(use).getByRole('group', { name: /^Test kerosene heater/ });
    // A burner of the list burns only its maker's fuel.
    expect([...(within(card).getByLabelText('Fuel for Test kerosene heater') as HTMLSelectElement).options].map((o) => o.textContent)).toEqual(['Kerosene']);
    await u.click(within(card).getByRole('radio', { name: /^Indoors \(a room/ }));
    await u.click(within(card).getByRole('radio', { name: 'Medium' }));
    await u.click(within(card).getByRole('button', { name: 'Save the combination' }));
    expect((await within(card).findByRole('status')).textContent).toMatch(/Saved. .* medium\. It is stored/);
    await u.click(within(card).getByRole('radio', { name: 'In use' }));
    await u.type(await within(card).findByLabelText(/Hours a day for Test kerosene heater/), '5');
    await u.tab();
    // A 5-gallon can at 5 hours a day: Low 0.05 gal an hour lasts 20 days, Medium 0.075 lasts 13, High 0.1 lasts 10.
    const t = await within(card).findByRole('table', { name: /How long your kerosene lasts at each setting/ });
    const rows = within(t).getAllByRole('row').slice(1).map((r) => r.textContent);
    expect(rows[0]).toMatch(/^Low.*20 days$/);
    expect(rows[1]).toMatch(/^Medium \(yours\).*the middle of low and high, worked out.*13 days$/);
    expect(rows[2]).toMatch(/^High.*10 days$/);
    expect(within(screen.getByRole('region', { name: ADDS_UP })).getByRole('group', { name: 'Kerosene: how long it lasts' }).textContent).toMatch(/lasts 13 days/);

    // Stored: not counted.
    await u.click(within(card).getByRole('radio', { name: 'Stored' }));
    expect((await within(card).findByRole('status')).textContent).toMatch(/stored, not counted/);
    expect(within(screen.getByRole('region', { name: ADDS_UP })).getByRole('group', { name: 'Kerosene: how long it lasts' }).textContent).toMatch(/Nothing you have entered burns it yet/);

    // A container used up: out of Inventory.
    await u.click(within(card).getByRole('button', { name: 'Used one up' }));
    expect((await within(card).findByRole('status')).textContent).toMatch(/One Kerosene can used up on Test kerosene heater: taken out of Inventory/);
    await expectNoA11yViolations('fuel: settings');
  });
});

/**
 * Author, 2026-12-10: "Refuse to Save, but give a prompt as well, let that prompt always repeat itself ... an option to
 * ignore ... but they need to acknowledge the risk in a second prompt." Checked at 3. Stock and Use (2026-12-13).
 */
describe('Fuel & Heating › an unsafe combination', () => {
  it('is refused with a warning every time, and saved only after the risk is acknowledged', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    await open();
    const use = await addBurner(u, 'stove', 'alcohol', 'Spirit burner');
    const card = within(use).getByRole('group', { name: /^Spirit burner/ });
    await u.click(within(card).getByRole('radio', { name: /^Indoors \(a room/ }));
    // Shown before saving, with its source.
    expect(await within(card).findByText(/Unsafe: A portable camp stove is not for indoors/)).toBeTruthy();
    expect(within(card).getAllByText(/Never use a portable gas camp stove indoors/)[0].closest('li')!.textContent).toMatch(/Tier 1/);

    // First try: refused, the warning.
    await u.click(within(card).getByRole('button', { name: 'Save the combination' }));
    let warn = await within(card).findByRole('alertdialog', { name: /Not saved: this combination is unsafe/ });
    expect(document.activeElement?.tagName).toBe('H4');
    await expectNoA11yViolations('stoves: unsafe warning');
    await u.click(within(warn).getByRole('button', { name: "Don't save it" }));
    expect(within(card).queryByRole('alertdialog')).toBeNull();

    // Every time: the warning again, then the second prompt; Save stays off until the risk is acknowledged.
    await u.click(within(card).getByRole('button', { name: 'Save the combination' }));
    warn = await within(card).findByRole('alertdialog', { name: /Not saved/ });
    await u.click(within(warn).getByRole('button', { name: 'I want to take this risk…' }));
    const ack = await within(card).findByRole('alertdialog', { name: 'Acknowledge the risk' });
    const save = within(ack).getByRole('button', { name: 'Save it anyway' }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    await u.click(within(ack).getByRole('checkbox', { name: /can injure or kill people in my household/ }));
    expect(save.disabled).toBe(false);
    await expectNoA11yViolations('stoves: acknowledge the risk');
    await u.click(save);
    expect(await within(card).findByText(/Kept after two warnings on 2026-12-13/)).toBeTruthy();
    // The burners' safety, on 2. Burners, shows it in red.
    await tab(u, '2. Burners');
    const safe = await screen.findByRole('group', { name: /^About burners/ });
    expect(within(safe).getByRole('group', { name: /Spirit burner/ }).textContent).toMatch(/Unsafe: A portable camp stove/);
  });
});

/** Author, 2026-12-07: choose a stove or fuel from the table on Create new entry, as with USDA foods. */
describe('Create new entry › Stove and fuel table', () => {
  it('a stove chosen from the table fills its fuel, shows sourced estimates in grey, and saves its fuel per meal', async () => {
    const { backend } = await import('./helpers');
    const { flushSync } = await import('svelte');
    const { go } = await import('../src/lib/stores/nav.svelte');
    const { default: App } = await import('../src/App.svelte');
    useBackend('unlocked');
    const cooking = [
      { key: 'fuel_type', label: 'Fuel type', kind: 'choice', options: ['Propane', 'Alcohol', 'Other'], section: 'Fuel' },
      { key: 'meals_per_canister', label: 'Meals per canister', kind: 'number', section: 'Cooking' },
      { key: 'burns_fuel', label: 'Burns fuel', kind: 'yesno', section: 'Safety' },
    ];
    backend.current.api.templateFields = (async (c: string) => (c === 'cat3' ? cooking : [])) as typeof backend.current.api.templateFields;
    let sent: Record<string, unknown> | undefined;
    const create = backend.current.api.createEntry;
    backend.current.api.createEntry = (async (p, l, sp) => {
      sent = p.attributes as Record<string, unknown>;
      return create(p, l, sp);
    }) as typeof create;
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('inventory'));
    await screen.findByRole('heading', { name: 'Inventory', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'Spirit burner');
    await u.click(await screen.findByRole('button', { name: /^New product/ }));
    await u.selectOptions(screen.getByLabelText('Category'), 'cat3');

    const box = await screen.findByRole('group', { name: 'Stove and fuel table (optional)' });
    await u.click(within(box).getByRole('radio', { name: 'A stove' }));
    await u.selectOptions(within(box).getByLabelText('Stove kind'), 'alcohol');
    expect((screen.getByLabelText('Fuel type') as HTMLSelectElement).value).toBe('Alcohol');
    expect((screen.getByRole('checkbox', { name: 'Burns fuel' }) as HTMLInputElement).checked).toBe(true);
    const est = within(box).getByRole('group', { name: /from the table, sourced estimates/ });
    expect(within(est).getByText(/One 100 ml filling burns about 25 minutes/)).toBeTruthy();
    await u.type(within(box).getByLabelText('Minutes on the flame for one meal'), '15');
    await u.click(within(box).getByRole('button', { name: 'Use this estimate' }));
    expect((within(box).getByLabelText('Fuel one meal takes') as HTMLInputElement).value).toBe('60');
    await expectNoA11yViolations('create new entry: stove picker');

    await u.type(screen.getByLabelText(/^Quantity/), '1');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Confirm and save' }));
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent).toMatchObject({ cooking_kind: 'stove', stove_row: 'alcohol', fuel_type: 'Alcohol', fuel_per_meal: 60, fuel_per_meal_unit: 'ml' });
  });
});

/** Author, 2026-12-07: "Extra stove rows as the first add-on pack". */
describe('Fuel & Heating › Add-on packs', () => {
  it('a checked pack is previewed, added to the table, and removed with a warning', async () => {
    const { backend } = await import('./helpers');
    useBackend('unlocked');
    const u = userEvent.setup();
    await open();
    let packs = await screen.findByRole('group', { name: 'Add-on packs' });
    expect(within(packs).getByText('No packs added.')).toBeTruthy();

    // A pack with an unnamed source is refused, with the reason.
    backend.current.api.chooseAddonFile = async () => 'E:/bad.json';
    await u.click(within(packs).getByRole('button', { name: 'Add a pack from a file…' }));
    expect(await within(packs).findByText(/"my_memory" is not listed/)).toBeTruthy();
    expect(within(packs).queryByRole('button', { name: 'Add this pack' })).toBeNull();
    await u.click(within(packs).getByRole('button', { name: 'Close' }));

    backend.current.api.chooseAddonFile = async () => 'E:/reactor.json';
    await u.click(within(packs).getByRole('button', { name: 'Add a pack from a file…' }));
    const pv = await within(packs).findByRole('group', { name: 'The pack you chose' });
    expect(within(pv).getByText(/SHA-256 ab12/)).toBeTruthy();
    await expectNoA11yViolations('stoves: pack preview');
    await u.click(within(pv).getByRole('button', { name: 'Add this pack' }));
    expect(await within(packs).findByText('Example: one canister stove')).toBeTruthy();
    const table = screen.getByRole('group', { name: 'The table' });
    expect(within(table).getByText(/from the pack “Example: one canister stove”/)).toBeTruthy();
    // "Make it one of our stoves" fills the Add a stove form with the pack's row.
    const packRow = within(table).getByText(/from the pack “Example: one canister stove”/).closest('details')!;
    await u.click(within(packRow).getByRole('button', { name: 'Make it one of our stoves', hidden: true }));
    const form = screen.getByRole('form', { name: 'Add a stove, heater or light' });
    expect((within(form).getByRole('combobox', { name: 'Stove and fuel' }) as HTMLSelectElement).value.startsWith('example-reactor/')).toBe(true);
    expect(document.activeElement?.id).toBe('st-add-name');

    await u.click(screen.getByRole('button', { name: '1. Fuel' }));
    packs = await screen.findByRole('group', { name: 'Add-on packs' });
    await u.click(within(packs).getByRole('button', { name: 'Remove the pack Example: one canister stove' }));
    expect(within(packs).getByRole('alert').textContent).toMatch(/Its rows leave the table/);
    await u.click(within(packs).getByRole('button', { name: 'Yes, remove the pack' }));
    expect(await within(packs).findByText('No packs added.')).toBeTruthy();
  });
});
