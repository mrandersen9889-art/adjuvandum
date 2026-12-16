/**
 * Phase 1 screens: Create New Entry, Quick save, splits, the safety gates,
 * two-way links, stock reduction, and household profiles in U.S. units.
 * (Formulas, flows and the link check are tested in the Rust backend.)
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, backend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function openInventory() {
  useBackend('unlocked');
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('inventory'));
  await screen.findByRole('heading', { name: 'Inventory', level: 1 });
  return u;
}

/** Locations is its own screen under Inventory (author, 2026-12-14); add places there, then come back. */
async function addLocations(u: ReturnType<typeof userEvent.setup>) {
  flushSync(() => go('locations'));
  await screen.findByRole('heading', { name: 'Locations', level: 1 });
  await u.type(screen.getByLabelText('Name'), 'Home');
  await u.selectOptions(screen.getByLabelText('Kind'), 'place');
  await u.click(screen.getByRole('button', { name: 'Add location' }));
  await screen.findByText('Home', { selector: 'li' });
  await u.selectOptions(screen.getByLabelText('Inside'), screen.getByRole('option', { name: 'Home' }));
  await u.type(screen.getByLabelText('Name'), 'Pantry');
  await u.click(screen.getByRole('button', { name: 'Add location' }));
  await u.selectOptions(screen.getByLabelText('Inside'), screen.getByRole('option', { name: 'Home' }));
  await u.type(screen.getByLabelText('Name'), 'Basement');
  await u.click(screen.getByRole('button', { name: 'Add location' }));
  await screen.findByText('Basement', { selector: 'li' });
  // Each kind of place under its own heading, with what is inside bulleted beneath it.
  const places = screen.getByRole('list', { name: 'Places (home, cabin, office)' });
  const home = within(places).getByText('Home', { selector: 'li' });
  expect(within(home).getAllByRole('listitem').map((li) => li.firstChild?.textContent?.trim())).toEqual(['Pantry', 'Basement']);
  // What each place is for: Home is for hunkering down, and its rooms start as it is.
  const forHome = screen.getByRole('group', { name: 'What Home is for' });
  expect((within(forHome).getByLabelText('Hunkering down') as HTMLInputElement).checked).toBe(true);
  expect((within(forHome).getByLabelText('Bugging out') as HTMLInputElement).checked).toBe(false);
  // A garage can be both; neither is refused.
  const forPantry = screen.getByRole('group', { name: 'What Pantry is for' });
  await u.click(within(forPantry).getByLabelText('Bugging out'));
  await waitFor(() => expect((within(screen.getByRole('group', { name: 'What Pantry is for' })).getByLabelText('Bugging out') as HTMLInputElement).checked).toBe(true));
  await u.click(within(screen.getByRole('group', { name: 'What Pantry is for' })).getByLabelText('Hunkering down'));
  await u.click(within(screen.getByRole('group', { name: 'What Pantry is for' })).getByLabelText('Bugging out'));
  expect(await screen.findByText('Tick at least one: hunkering down, bugging out, or both.')).toBeTruthy();
  flushSync(() => go('inventory'));
  await screen.findByRole('heading', { name: 'Inventory', level: 1 });
}

describe('Create New Entry', () => {
  it('adds a place without leaving the form, and keeps what was typed (audit, 2026-12-14)', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'beans');
    await u.click(await screen.findByRole('button', { name: /Canned beans/ }));
    const add = await screen.findByRole('group', { name: 'Add a place' });
    await u.type(within(add).getByLabelText('New place'), 'Garage');
    await u.click(within(add).getByRole('button', { name: 'Add this place' }));
    expect(await screen.findByRole('option', { name: 'Garage' })).toBeTruthy();
    expect(screen.getByLabelText('Name')).toHaveProperty('value', 'Canned beans');
  });

  it('a catalog match prefills, splits across locations, and is checked before it saves', async () => {
    const u = await openInventory();
    await addLocations(u);
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'beans');
    await u.click(await screen.findByRole('button', { name: /Canned beans/ }));

    expect(screen.getByLabelText('Name')).toHaveProperty('value', 'Canned beans');
    await expectNoA11yViolations('entry details');
    // Nutrition is entered in label order: servings per container, then serving size, then calories.
    const facts = screen.getByRole('group', { name: 'Nutrition Facts' });
    const order = within(facts).getAllByRole('spinbutton').map((el) => el.id);
    expect(order.slice(0, 3)).toEqual(['tf-servings_per_container', 'tf-serving_size_g', 'tf-calories']);
    // Micronutrients start collapsed (spec).
    expect(screen.getByText('Micronutrients: electrolytes').closest('details')?.open).toBe(false);

    await u.type(screen.getByLabelText('Quantity (each)'), '12');
    await u.click(screen.getByRole('button', { name: 'Split across another location' }));
    await u.selectOptions(screen.getByLabelText('Location 1'), screen.getAllByRole('option', { name: 'Home › Pantry' })[0]);
    await u.type(screen.getByLabelText('Quantity here', { selector: '#new-sq-0' }), '8');
    await u.selectOptions(screen.getByLabelText('Location 2'), screen.getAllByRole('option', { name: 'Home › Basement' })[1]);
    await u.type(screen.getByLabelText('Quantity here', { selector: '#new-sq-1' }), '4');
    await u.click(screen.getByRole('button', { name: 'Save' }));

    // One check before saving: Confirm and save, Go back and edit, or Discard. Confirming opens the item.
    await screen.findByRole('heading', { name: 'Check the new item', level: 3 });
    expect(screen.getByRole('button', { name: 'Discard' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Confirm and save' }));
    await screen.findByRole('heading', { name: 'Canned beans', level: 2 });
    const places = screen.getByRole('table', { name: 'On hand by location' });
    expect(within(places).getByRole('rowheader', { name: 'Home › Pantry' }).closest('tr')?.textContent).toContain('8');
    expect(within(places).getByRole('rowheader', { name: 'Home › Basement' }).closest('tr')?.textContent).toContain('4');
    await expectNoA11yViolations('product view');

    // Taking stock says which shelf to take it from.
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const take = await screen.findByRole('dialog', { name: /^Take/ });
    await u.type(await within(take).findByLabelText('How many (containers)'), '2');
    await u.selectOptions(within(take).getByLabelText('Why'), 'spoiled');
    // Every take asks which place (agreed 2026-12-10); the default is where it was added.
    const place = within(take).getByLabelText('From which place') as HTMLSelectElement;
    // Then every other place, in case it was moved (hand-test 2026-12-13).
    expect([...place.options].map((o) => o.textContent)).toEqual(['Home › Pantry (8 on hand) · where it was added', 'Home › Basement (4 on hand)', 'Home']);
    await expectNoA11yViolations('the Take window');
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    expect((await screen.findByText(/^Spoiled:/, { selector: 'p.success' })).textContent).toBe('Spoiled: 2 containers from Home › Pantry.');

    // Move part of a lot to another place.
    await u.click(screen.getByRole('button', { name: /Move or edit the lot at Home › Pantry/ }));
    await expectNoA11yViolations('move lot');
    await u.selectOptions(screen.getByLabelText('Move to'), screen.getAllByRole('option', { name: 'Home › Basement' }).at(-1)!);
    await u.clear(screen.getByLabelText('How many'));
    await u.type(screen.getByLabelText('How many'), '3');
    await u.click(screen.getByRole('button', { name: 'Move' }));
    // Basement already held this same purchase (4), so the 3 join it: one row, 7.
    await screen.findByRole('button', { name: /Move or edit the lot at Home › Basement, 7 on hand/ });
    expect(screen.getByRole('button', { name: /Move or edit the lot at Home › Pantry, 3 on hand/ })).toBeTruthy();
    const byPlace = screen.getByRole('table', { name: 'On hand by location' });
    expect(within(byPlace).getByRole('rowheader', { name: 'Home › Basement' }).closest('tr')?.textContent).toContain('7');
    expect(within(byPlace).getByRole('rowheader', { name: 'Total' }).closest('tr')?.textContent).toContain('10');
  }, 20_000); // Many typed fields; under a full parallel run it can pass 5 s.

  /** Walk-through F11 (author, 2026-12-08): a medicine asks its strength and the count in each bottle on entry. */
  it('a medicine asks its strength and how many are in each bottle up front', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.click(screen.getByRole('button', { name: /^New product/ }));
    await u.type(screen.getByLabelText('Name'), 'Metformin');
    await u.selectOptions(screen.getByLabelText('Category'), 'cat2');
    const med = await screen.findByRole('group', { name: 'The medicine' });
    expect(within(med).getByText(/asked once, on the Medicines screen/)).toBeTruthy();
    await u.type(within(med).getByLabelText('Strength'), '500 mg');
    await u.type(within(med).getByLabelText(/How many in each/), '90');
    // Strength is not asked a second time below.
    expect(screen.getAllByLabelText('Strength').length).toBe(1);
  });

  it('splits that do not add up are refused', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.click(screen.getByRole('button', { name: /^New product/ }));
    await u.type(screen.getByLabelText('Name'), 'Rice');
    await u.selectOptions(screen.getByLabelText('Category'), 'cat1');
    await u.type(screen.getByLabelText('Quantity (each)'), '10');
    await u.click(screen.getByRole('button', { name: 'Split across another location' }));
    await u.type(screen.getByLabelText('Quantity here', { selector: '#new-sq-0' }), '3');
    await u.type(screen.getByLabelText('Quantity here', { selector: '#new-sq-1' }), '3');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getAllByText(/add up to 6, not 10/).length).toBeGreaterThan(0);
  });

  it('a new product shows a review screen before saving', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'Peanut butter');
    await u.click(screen.getByRole('button', { name: 'New product: Peanut butter' }));
    await u.selectOptions(screen.getByLabelText('Category'), 'cat1');
    await u.type(screen.getByLabelText('Quantity (each)'), '3');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await screen.findByRole('heading', { name: 'Check the new item' });
    await expectNoA11yViolations('review');
    await u.click(screen.getByRole('button', { name: 'Confirm and save' }));
    await screen.findByRole('heading', { name: 'Peanut butter', level: 2 });
  });

  it('Discard drops a new item without saving anything', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'Bad batch');
    await u.click(screen.getByRole('button', { name: 'New product: Bad batch' }));
    await u.selectOptions(screen.getByLabelText('Category'), 'cat1');
    await u.type(screen.getByLabelText('Quantity (each)'), '3');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Discard' }));
    expect((await backend.current.api.products()).length).toBe(0);
    expect(screen.queryByRole('heading', { name: 'Check the new item' })).toBeNull();
  });

  it('Quick save needs only name, category and quantity, and is marked incomplete', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.click(screen.getByRole('button', { name: /^New product/ }));
    await u.type(screen.getByLabelText('Name'), 'Batteries AA');
    await u.selectOptions(screen.getByLabelText('Category'), 'cat1');
    await u.type(screen.getByLabelText('Quantity (each)'), '24');
    await u.click(screen.getByRole('button', { name: 'Quick save' }));
    await screen.findByText('Incomplete: finish this entry');
    await u.click(screen.getByRole('button', { name: '← Back to inventory' }));
    expect(await screen.findByText('Incomplete')).toBeTruthy();
  });
});

describe('USDA reference foods', () => {
  it('fill nutrition blanks as estimates, and a label value always wins', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'beans');
    await u.click(await screen.findByRole('button', { name: /Canned beans/ }));

    await u.type(screen.getByLabelText('Search USDA foods'), 'black beans');
    await u.click(await screen.findByRole('button', { name: /Beans, black, mature seeds, canned/ }));
    await u.click(await screen.findByRole('button', { name: '1 cup = 240 g' }));
    // 91 kcal per 100 g × 240 g = 218: shown as a hint in the empty field.
    await vi.waitFor(() => expect(screen.getByLabelText(/^Calories/).getAttribute('placeholder')).toBe('≈ 218 estimate'));
    expect(screen.getByLabelText(/^Serving size, grams/)).toHaveProperty('value', '240');
    await expectNoA11yViolations('reference food');

    // Estimates are grey and say "estimate"; both serving fields share one hint about the label's first line.
    expect(screen.getByLabelText(/^Calories/).classList.contains('estimated')).toBe(true);
    for (const f of [/^Serving size, household measure/, /^Serving size, grams/]) {
      expect(screen.getByLabelText(f).getAttribute('aria-describedby')).toMatch(/serving-both/);
    }
    expect(screen.getByText("Both come from the label's first line: Serving size 1/2 cup (130g).")).toBeTruthy();
    // The Library card opens in place, so a form not yet saved is kept.
    backend.current.api.guide = async (id: string) =>
      ({ id, body: 'WHY: per 100 g.\n\nTHE ARITHMETIC: USDA figure per 100 g × your serving in grams ÷ 100.' }) as never;
    const how = screen.getByText(/How USDA figures are scaled to your serving/).closest('details')!;
    how.open = true;
    how.dispatchEvent(new Event('toggle'));
    await vi.waitFor(() => expect(how.textContent).toMatch(/× your serving in grams ÷ 100/));

    // The label gives protein: it replaces the estimate, and the box shows plain.
    await u.type(screen.getByLabelText(/^Protein/), '14');
    expect(screen.getByLabelText(/^Protein/).getAttribute('placeholder')).toBeNull();
    expect(screen.getByLabelText(/^Protein/).classList.contains('estimated')).toBe(false);

    await u.type(screen.getByLabelText('Quantity (each)'), '6');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Confirm and save' }));
    const table = await screen.findByRole('table', { name: /Nutrition per serving/ });
    expect(within(table).getByRole('rowheader', { name: 'Protein' }).closest('tr')?.textContent).toMatch(/14 g.*Label/);
    expect(within(table).getByRole('rowheader', { name: 'Calories' }).closest('tr')?.textContent).toMatch(/218.*USDA estimate/);
  });
});

describe('USDA reference foods in Edit details', () => {
  it('estimates appear after choosing a reference and typing a serving size', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'beans');
    await u.click(await screen.findByRole('button', { name: /Canned beans/ }));
    await u.type(screen.getByLabelText('Quantity (each)'), '6');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Confirm and save' }));

    await u.click(await screen.findByRole('button', { name: 'Edit details' }));
    // The panel opens at the top, above the flow numbers, and takes focus.
    const editH = screen.getByRole('heading', { name: 'Edit details', level: 3 });
    const flowH = screen.getByRole('heading', { name: 'At a glance' });
    expect(editH.compareDocumentPosition(flowH) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await vi.waitFor(() => expect(document.activeElement).toBe(editH));
    await u.type(screen.getByLabelText('Search USDA foods'), 'black beans');
    await u.click(await screen.findByRole('button', { name: /Beans, black, mature seeds, canned/ }));
    // Portion buttons stay available even after a serving size is typed.
    await u.type(screen.getByLabelText(/^Serving size, grams/), '130');
    expect(screen.getByRole('button', { name: '1 cup = 240 g' })).toBeTruthy();
    // 91 kcal per 100 g × 130 g = 118.
    await vi.waitFor(() => expect(screen.getByLabelText(/^Calories/).getAttribute('placeholder')).toBe('≈ 118 estimate'));
    // Also written out under the field, not only as a faint placeholder.
    expect(screen.getByText('USDA estimate: about 118 kcal')).toBeTruthy();
    await expectNoA11yViolations('edit details with estimates');
  });

  it('a failed estimate is reported, not left blank', async () => {
    const u = await openInventory();
    backend.current.api.previewNutrition = async () => {
      throw new Error('table missing');
    };
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'beans');
    await u.click(await screen.findByRole('button', { name: /Canned beans/ }));
    await u.type(screen.getByLabelText('Search USDA foods'), 'black beans');
    await u.click(await screen.findByRole('button', { name: /Beans, black, mature seeds, canned/ }));
    await u.click(await screen.findByRole('button', { name: '1 cup = 240 g' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/USDA estimates could not be made: .*table missing/);
  });
});

describe('safety gates', () => {
  it('a mushroom cannot be saved until the identification checklist is complete', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'morel');
    await u.click(await screen.findByRole('button', { name: /Morel/ }));
    expect(screen.getByText('False morels (Gyromitra) are deadly.')).toBeTruthy();
    expect(screen.getByText('Photos are never proof of identity.')).toBeTruthy();

    await u.type(screen.getByLabelText('Quantity (each)'), '1');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getAllByText(/mushroom identification checklist/i).length).toBeGreaterThan(1);
    expect(backend.current.api.products).toBeDefined();
    expect((await backend.current.api.products()).length).toBe(0);

    const checklist = screen.getByRole('group', { name: /Mushroom identification checklist/ });
    for (const box of within(checklist).getAllByRole('checkbox')) await u.click(box);
    // Still refused: the spore print color and the look-alike warning are part of the gate.
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect((await backend.current.api.products()).length).toBe(0);
    await u.type(screen.getByLabelText('Spore print color you saw'), 'cream');
    await u.click(screen.getByRole('checkbox', { name: 'I have read the look-alike warning' }));
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Confirm and save' }));
    await screen.findByRole('heading', { name: 'Morel', level: 2 });
  });

  it('a carrot-family plant can be logged only as bought or garden-grown', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'carrot');
    await u.click(await screen.findByRole('button', { name: /Wild carrot/ }));
    await u.type(screen.getByLabelText('Quantity (each)'), '1');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getAllByText(/only as bought or garden-grown, never foraged/).length).toBeGreaterThan(0);
    await u.click(screen.getByRole('checkbox', { name: 'This was bought or garden-grown, not foraged' }));
    await u.click(screen.getByRole('checkbox', { name: 'I have read the look-alike warning' }));
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await u.click(await screen.findByRole('button', { name: 'Confirm and save' }));
    await screen.findByRole('heading', { name: 'Wild carrot', level: 2 });
  });

  it('the backend refuses a gated entry even if the screen is skipped', async () => {
    useBackend('unlocked');
    const api = backend.current.api;
    const lot = { quantity: 1, acquiredOn: '2026-11-18' };
    await expect(api.createEntry({ name: 'Morel', categoryId: 'cat2', catalogItemId: 'ci-morel' } as never, lot, [])).rejects.toMatch(/checklist/);
    await expect(api.createEntry({ name: 'False morels', categoryId: 'cat2', catalogItemId: 'ci-false-morel' } as never, lot, [])).rejects.toMatch(/identification only/);
  });
});

describe('stock and links', () => {
  async function quickAdd(u: ReturnType<typeof userEvent.setup>, name: string, qty: string) {
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.click(screen.getByRole('button', { name: /^New product/ }));
    await u.type(screen.getByLabelText('Name'), name);
    await u.selectOptions(screen.getByLabelText('Category'), 'cat1');
    await u.type(screen.getByLabelText('Quantity (each)'), qty);
    await u.click(screen.getByRole('button', { name: 'Quick save' }));
    await screen.findByRole('heading', { name, level: 2 });
  }

  it('a link added on one record appears on the other, worded from its side', async () => {
    const u = await openInventory();
    await quickAdd(u, 'Gasoline', '5');
    await quickAdd(u, 'Generator', '1');
    await u.click(screen.getByRole('button', { name: 'Add a link' }));
    await u.selectOptions(screen.getByLabelText('This item…'), 'needs');
    await u.type(screen.getByLabelText('…which record?'), 'Gaso');
    await u.click(await screen.findByRole('button', { name: /Gasoline/ }));
    expect(await screen.findByText('Needs')).toBeTruthy();

    await u.click(screen.getByRole('button', { name: '← Back to inventory' }));
    await u.click(await screen.findByRole('button', { name: 'Gasoline' }));
    await screen.findByRole('heading', { name: 'Gasoline', level: 2 });
    expect(await screen.findByText('Used by')).toBeTruthy();
    expect(screen.getByText('Generator')).toBeTruthy();
  });

  /** Hand-test 2026-12-11: the place shows as soon as the Take window opens; no reason is chosen for you. */
  it('shows From which place at once, and asks why before recording', async () => {
    const u = await openInventory();
    await quickAdd(u, 'Canned soup', '10');
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const take = await screen.findByRole('dialog', { name: /^Take/ });
    expect(await within(take).findByLabelText('From which place')).toBeTruthy();
    await u.type(within(take).getByLabelText('How many (containers)'), '1');
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    expect((await within(take).findByRole('alert')).textContent).toBe('Why? Choose a reason.');
  });

  it('food is taken only for the agreed reasons; giving goes through Giving', async () => {
    const u = await openInventory();
    await quickAdd(u, 'Canned soup', '10');
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const take = await screen.findByRole('dialog', { name: /^Take/ });
    const why = await within(take).findByLabelText('Why');
    // Agreed 2026-12-10: food goes down by Meals (snacks too), Giving, Spoiled, Lost, Stolen, Pet food, the Table, Count correction.
    expect([...(why as HTMLSelectElement).options].map((o) => o.value)).toEqual(['', 'meal', 'snack', 'pet_food', 'spoiled', 'expired', 'lost', 'stolen', 'count_correction']);
    expect(within(take).getByRole('button', { name: 'Meals ›' })).toBeTruthy();
    await u.type(within(take).getByLabelText('How many (containers)'), '4');
    await u.selectOptions(why, 'count_correction');
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    expect(await screen.findByText(/^Count corrected: 4 containers/, { selector: 'p.success' })).toBeTruthy();
    await screen.findByText('6 containers');
    // Giving (audit E2): Give it opens Giving, where the floor is kept and the gift recorded.
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const again = await screen.findByRole('dialog', { name: /^Take/ });
    await u.click(await within(again).findByRole('button', { name: 'Give it ›' }));
    expect(await screen.findByRole('heading', { name: 'Giving', level: 1 })).toBeTruthy();
  });

  it('Made a meal opens Meals and takes nothing (hand-test 2026-12-13)', async () => {
    const u = await openInventory();
    await quickAdd(u, 'Canned soup', '10');
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const take = await screen.findByRole('dialog', { name: /^Take/ });
    await u.selectOptions(await within(take).findByLabelText('Why'), 'meal');
    expect(within(take).getByText(/^Record opens Meals/, { selector: 'p' })).toBeTruthy();
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    expect(screen.queryByRole('dialog', { name: /^Take/ })).toBeNull();
    const [soup] = await backend.current.api.products();
    expect((await backend.current.api.productDetail(soup.id)).flow.onHand).toBe(10);
  });
});

describe('household', () => {
  it('profiles are entered in feet, inches and pounds, and show daily needs', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('household'));
    await screen.findByRole('heading', { name: 'Household', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Add a household member' }));
    await u.type(screen.getByLabelText('Name'), 'Test adult');
    await u.selectOptions(screen.getByLabelText('Sex'), 'female');
    await u.type(screen.getByLabelText('Feet'), '5');
    await u.type(screen.getByLabelText('Inches'), '5');
    await u.type(screen.getByLabelText('Weight (lb)'), '139');
    await expectNoA11yViolations('household form');
    const spy = vi.spyOn(backend.current.api, 'savePerson');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect(spy).toHaveBeenCalledWith(null, expect.objectContaining({ heightFeet: 5, heightInches: 5, weightLb: 139, sex: 'female' }));
    await screen.findByText(/2,280 calories a day/);
    await u.click(screen.getByRole('button', { name: 'Show daily nutrient needs' }));
    await screen.findByText('Vitamins and minerals: Females 19–30 years');
    expect(screen.getByRole('rowheader', { name: 'Calories' }).closest('tr')?.textContent).toContain('About 2,280');
    await expectNoA11yViolations('household needs');
  });
  it('shows the life stage and supreme head, and a death record hands over what they left (batch A)', async () => {
    const b = useBackend('unlocked');
    const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male', headOfHousehold: true } as never);
    const kaia = await b.api.savePerson(null, { name: 'Kaia', sex: 'female', headOfHousehold: true } as never);
    await b.api.setRelation(jacob, kaia, 'husband', null, false);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('household'));
    const card = (await screen.findByRole('heading', { name: 'Jacob', level: 2 })).closest('section')!;
    expect(card.textContent).toMatch(/Maturity/);
    expect(card.textContent).toMatch(/Supreme head of household/);
    // The emancipation box is only for 14 to 17.
    await u.click(within(card).getByRole('button', { name: 'Edit profile' }));
    expect((screen.getByLabelText('Emancipated or trusted as an adult') as HTMLInputElement).disabled).toBe(true);
    await u.clear(screen.getByLabelText('Birth date'));
    await u.type(screen.getByLabelText('Birth date'), '2011-02-01');
    expect(screen.getByText(/Life stage:/).textContent).toMatch(/Transitional adult/);
    expect((screen.getByLabelText('Emancipated or trusted as an adult') as HTMLInputElement).disabled).toBe(false);
    await u.click(screen.getByRole('button', { name: 'Cancel' }));

    await u.click(within(card).getByRole('button', { name: 'Record a death' }));
    await u.click(screen.getByRole('button', { name: 'Record the death' }));
    const h = await screen.findByRole('heading', { name: 'What Jacob left' });
    const box = h.closest('section')!;
    expect(box.textContent).toContain('Shutoffs (lead) in every plan');
    await expectNoA11yViolations('hand-over');
    await u.click(within(box).getByRole('button', { name: 'Hand over: Shutoffs (lead) in every plan' }));
    expect(await within(box).findByText('Taken up by Kaia.')).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Jacob', level: 2 })).toBeNull();
    const mem = screen.getByRole('heading', { name: 'In memory' }).closest('section')!;
    expect(mem.textContent).toMatch(/Jacob/);
    // Entered by mistake: restored.
    await u.click(within(mem).getByRole('button', { name: 'Remove the death record for Jacob (entered by mistake)' }));
    await u.click(within(mem).getByRole('button', { name: 'Yes, remove the record' }));
    expect(await screen.findByRole('heading', { name: 'Jacob', level: 2 })).toBeTruthy();
  });
});

describe('take and add from the list (process map, flows B and C)', () => {
  it('each row opens a Take or Add window; losses include stolen; equipment can be set aside for repair', async () => {
    const b = useBackend('unlocked');
    const soup = await b.api.createEntry({ name: 'Canned soup', categoryId: 'cat1' } as never, { quantity: 10, acquiredOn: '2026-11-01' } as never, []);
    const gen = await b.api.createEntry({ name: 'Generator', categoryId: 'cat3' } as never, { quantity: 2, acquiredOn: '2026-11-01' } as never, []);
    void soup;
    void gen;
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('inventory'));
    await screen.findByRole('heading', { name: 'Inventory', level: 1 });

    // Take from the list in 3 steps: Take, the window, Record.
    await u.click(await screen.findByRole('button', { name: 'Take Canned soup' }));
    let w = await screen.findByRole('dialog', { name: 'Take: Canned soup' });
    const why = await within(w).findByLabelText('Why');
    // Food can't be "repaired".
    expect(within(why).queryByRole('option', { name: /Needs repair/ })).toBeNull();
    expect(within(why).getByRole('option', { name: 'Stolen' })).toBeTruthy();
    await u.type(within(w).getByLabelText('How many (containers)'), '3');
    await u.selectOptions(why, 'stolen');
    await expectNoA11yViolations('take window from the list');
    await u.click(within(w).getByRole('button', { name: 'Record' }));
    expect(await screen.findByText(/^Stolen: 3 containers/, { selector: 'p.success' })).toBeTruthy();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect((await screen.findByRole('rowheader', { name: 'Canned soup' })).closest('tr')?.textContent).toMatch(/7 each/);

    // Cancel changes nothing; Escape closes too.
    await u.click(screen.getByRole('button', { name: 'Add Canned soup' }));
    w = await screen.findByRole('dialog', { name: 'Add: Canned soup' });
    await u.click(within(w).getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).toBeNull();

    // Equipment: set one generator aside for repair; its page shows it and can mark it fixed.
    await u.click(screen.getByRole('button', { name: 'Take Generator' }));
    w = await screen.findByRole('dialog', { name: 'Take: Generator' });
    await u.selectOptions(await within(w).findByLabelText('Why'), 'repair');
    await u.type(within(w).getByLabelText('How many (containers)'), '1');
    await u.type(within(w).getByLabelText("What's wrong (optional)"), "Won't start");
    await u.click(within(w).getByRole('button', { name: 'Record' }));
    expect(await screen.findByText(/set aside for repair/, { selector: 'p.success' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Generator' }));
    const rep = await screen.findByRole('region', { name: 'Repairs' });
    expect(rep.textContent).toMatch(/1 set aside.*Won't start/);
    expect(screen.getByText('NEEDS REPAIR')).toBeTruthy();
    await u.click(within(rep).getByRole('button', { name: 'Mark fixed' }));
    await u.type(within(rep).getByLabelText('What was done (optional)'), 'New spark plug');
    await u.click(within(rep).getAllByRole('button', { name: 'Mark fixed' }).at(-1)!);
    expect(await within(await screen.findByRole('region', { name: 'Repairs' })).findByText(/Fixed before: 1 on 2026-11-20 \(New spark plug\)/)).toBeTruthy();
  });
});

describe('the Inventory view (2026-11-25)', () => {
  it('groups Perishable and Non-perishable by category, and the tick sorts the rest', async () => {
    const b = useBackend('unlocked');
    await b.api.createEntry({ name: 'Rice', categoryId: 'cat1' } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    const lamp = await b.api.createEntry({ name: 'Lantern', categoryId: 'cat3' } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const dlg = screen.queryByRole('dialog');
    if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    flushSync(() => go('inventory'));
    expect(await screen.findByRole('heading', { name: /^Perishable/, level: 2 })).toBeTruthy();
    expect(screen.getByRole('heading', { name: /^Non-perishable/, level: 2 })).toBeTruthy();
    expect(screen.getByRole('heading', { name: /^1\. Food and Water/, level: 3 })).toBeTruthy();
    expect(screen.getByRole('heading', { name: /^3\. Utilities/, level: 3 })).toBeTruthy();
    const lanternRow = screen.getByRole('button', { name: 'Lantern' }).closest('tr')!;
    expect(within(lanternRow).getByText('Not set')).toBeTruthy();
    await b.api.setKeepKind(lamp, 'kept');
    await u.click(screen.getByRole('button', { name: 'Lantern' }));
    expect((await screen.findByLabelText(/Kept and reused/) as HTMLInputElement).checked).toBe(true);
    await expectNoA11yViolations('inventory groups');
  });
});

describe('Planning on Create new entry: plain questions, principle tags, a live sentence', () => {
  it('asks three questions first, folds the rest, and says when to buy more', async () => {
    const u = await openInventory();
    await u.click(screen.getByRole('button', { name: 'Create new entry' }));
    await u.type(screen.getByLabelText('Search by brand or product'), 'Lamp oil');
    await u.click(screen.getByRole('button', { name: /^New product/ }));
    const plan = screen.getByRole('group', { name: 'Planning (all optional)' });
    // The three questions, in order of need, each with its principle as a small tag.
    const crit = within(plan).getByLabelText('Is this critical?');
    const rate = within(plan).getByLabelText('How much do you use in a week? (containers)');
    const keep = within(plan).getByLabelText('How many containers do you want to keep?');
    expect(crit.compareDocumentPosition(rate) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(rate.compareDocumentPosition(keep) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(document.getElementById(rate.getAttribute('aria-describedby')!.split(' ')[1])?.textContent).toBe('Systems thinking');
    expect(document.getElementById(crit.getAttribute('aria-describedby')!.split(' ')[1])?.textContent).toBe('Robustness');
    // No jargon headings left.
    expect(screen.queryByText('Planning: flows, robustness, stewardship')).toBeNull();

    // When to buy more: folded, with a sentence that follows what is typed.
    const when = screen.getByText('When to buy more').closest('details')!;
    expect(when.open).toBe(false);
    await u.click(screen.getByText('When to buy more'));
    expect(within(when).getByRole('status').textContent).toMatch(/Give the use per week/);
    await u.type(rate, '2');
    await u.type(within(when).getByLabelText('How many days to get more?'), '14');
    await u.type(within(when).getByLabelText('How many extra as a margin?'), '3');
    // 2 a week × 2 weeks + 3 = 7, as the backend's reorder point.
    expect(within(when).getByRole('status').textContent).toBe("You'll be told to buy more when you have fewer than 7 containers.");
    await u.click(crit);
    await u.type(within(when).getByLabelText('Never fewer than'), '10');
    expect(within(when).getByRole('status').textContent).toMatch(/fewer than 10 containers/);

    const about = screen.getByText('About this item').closest('details')!;
    expect(within(about).getByLabelText('Who is it held for?')).toBeTruthy();
    expect(about.textContent).toMatch(/Communitarianism/);
    await expectNoA11yViolations('planning questions');
  });
});