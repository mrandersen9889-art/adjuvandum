/**
 * Bug-out, part A (docs/bugout-design.md): carry capacity first, kits, and
 * everything marked to go; weights in US units with metric beside them.
 * The arithmetic is checked in src-tauri bugout/tests.rs; here: the screens,
 * by keyboard, with Narrator labels and an accessibility scan.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, openProduct, resetNav } from '../src/lib/stores/nav.svelte';
import { weightText, volumeText, toGrams, toMl } from '../src/lib/units';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

describe('units', () => {
  it('show US units first with metric beside them', () => {
    expect(weightText(toGrams(25.5, 'lb'))).toBe('25 lb 8 oz (11.57 kg)');
    expect(weightText(toGrams(6, 'oz'))).toBe('6 oz (170 g)');
    expect(weightText(null)).toBe('no weight');
    expect(volumeText(toMl(1, 'gal'))).toBe('1 gal (3.79 L)');
    expect(volumeText(toMl(2, 'cup'))).toBe('2 cups (473 mL)');
  });
});

async function start() {
  const b = useBackend('unlocked');
  const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male', weightLb: 170 } as never);
  const felix = await b.api.savePerson(null, { name: 'Felix', sex: 'male', weightLb: 30 } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  return { b, u, jacob, felix };
}

describe('Bug-out', () => {
  it('starts with carry capacity, then kits; a child’s bag on a parent counts against the parent', async () => {
    const { b, u } = await start();
    flushSync(() => go('kits'));
    await screen.findByRole('heading', { name: 'Kits', level: 1 });
    await screen.findByRole('region', { name: '1. How much can we carry?' });
    // Capacity comes first on the page.
    const headings = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(headings.slice(0, 3)).toEqual(['1. How much can we carry?', '2. Vehicles', '3. Kits']);
    // The start-over essentials: 12 lines, each with what the household has toward it.
    const so = screen.getByRole('region', { name: 'Start over' });
    expect(within(so).getAllByRole('listitem')).toHaveLength(12);
    expect(within(so).getByText('Documents and cash')).toBeTruthy();
    const cap = screen.getByRole('region', { name: '1. How much can we carry?' });
    // Normal: 15% of 170 lb.
    expect(within(cap).getByRole('row', { name: /Jacob/ }).textContent).toMatch(/25 lb 8 oz \(11\.57 kg\)/);
    await expectNoA11yViolations('bug-out, empty');
    expectAllControlsFocusable();

    // Jacob is Strong (30%: 51 lb); Felix can't carry.
    await u.selectOptions(within(cap).getByLabelText('Jacob: ability to carry'), 'strong');
    expect(await within(cap).findByText(/51 lb \(23\.13 kg\)/)).toBeTruthy();
    await u.selectOptions(within(cap).getByLabelText('Felix: ability to carry'), 'none');

    // A child's kit for Felix, carried by Jacob, weighed at 60 lb: over Jacob's 51 lb.
    const kits = screen.getByRole('region', { name: '3. Kits' });
    await u.click(within(kits).getByRole('button', { name: 'Make a kit' }));
    const form = within(kits).getByRole('form', { name: 'New kit' });
    await u.selectOptions(within(form).getByLabelText('Kind of kit'), 'Infant and child kit');
    expect(within(form).getByText(/What small children need/)).toBeTruthy();
    await u.selectOptions(within(form).getByLabelText('Whose kit'), 'Felix');
    await u.selectOptions(within(form).getByLabelText('Who carries it'), 'Jacob');
    await u.click(within(form).getByRole('button', { name: 'Make the kit' }));
    expect(await within(kits).findByRole('heading', { name: 'Infant and child kit: Felix', level: 3 })).toBeTruthy();
    await u.click(within(kits).getByRole('button', { name: 'Weigh Infant and child kit: Felix' }));
    await u.type(within(kits).getByLabelText('Weight on the scale'), '60');
    await u.click(within(kits).getByRole('button', { name: 'Save the weight' }));
    expect((await within(cap).findByRole('row', { name: /Jacob/ })).textContent).toMatch(/Infant and child kit: Felix.*60 lb.*OVER/);
    await expectNoA11yViolations('bug-out, a kit');
    void b;
  });

  it('an item’s page takes its weight in US or metric units, and marks it to grab', async () => {
    const { b, u } = await start();
    const water = await b.api.createEntry({ name: 'Water jug', categoryId: 'cat1', unit: 'jug' } as never, { quantity: 4, acquiredOn: '2026-11-01' } as never, []);
    flushSync(() => openProduct(water));
    // Weight is part of the one Edit form.
    await u.click(await screen.findByRole('button', { name: 'Edit details' }));
    const card = await screen.findByRole('region', { name: 'Weight and bug-out' });
    // A liquid: 1 gallon of water weighs 8.35 lb, shown as you type.
    await u.click(await within(card).findByLabelText('A liquid: measure it'));
    await u.type(within(card).getByLabelText('Volume of one jug'), '1');
    await u.selectOptions(within(card).getByLabelText('Unit'), 'gal');
    expect(within(card).getByText(/8 lb 5\.5 oz \(3\.79 kg\)/)).toBeTruthy();
    // Grab when leaving, and who grabs it.
    await u.click(within(card).getByLabelText(/Grab when leaving/));
    await u.selectOptions(await within(card).findByLabelText('Who grabs it'), 'Jacob');
    await expectNoA11yViolations('product page, weight and bug-out');
    // One Save for everything; At a glance shows the weight.
    await u.click(screen.getByRole('button', { name: 'Save changes' }));
    const glance = await screen.findByRole('region', { name: 'At a glance' });
    expect(await within(glance).findByText(/8 lb 5\.5 oz \(3\.79 kg\) each/)).toBeTruthy();

    // It shows on the Bug out grab list, not sorted yet; one Save sorts it into a tier with a time target.
    flushSync(() => go('bugout'));
    await screen.findByRole('heading', { name: 'Bug out', level: 1 });
    const unsorted = await screen.findByRole('region', { name: 'Not sorted yet' });
    const row = within(unsorted).getByRole('row', { name: /Water jug/ });
    expect(row.textContent).toMatch(/Pantry.*8 lb 5\.5 oz/);
    expect((within(row).getByLabelText('Who grabs Water jug') as HTMLSelectElement).selectedOptions[0].textContent).toBe('Jacob');
    await u.selectOptions(within(row).getByLabelText('Tier for Water jug'), 'then');
    await u.type(screen.getByLabelText('Out the door in (minutes)', { selector: '#tg-then' }), '15');
    await expectNoA11yViolations('the grab list');
    await u.click(screen.getByRole('button', { name: 'Save the grab list' }));
    const then = await screen.findByRole('region', { name: 'Then' });
    expect(await within(then).findByRole('row', { name: /Water jug/ })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Not sorted yet' })).toBeNull();
    expect((screen.getByLabelText('Out the door in (minutes)', { selector: '#tg-then' }) as HTMLInputElement).value).toBe('15');
  });
});

describe('Documents and cash (checked by hand)', () => {
  it('asks on Kits and Bug out, records the check, and names the next one', async () => {
    const { u } = await start();
    flushSync(() => go('bugout'));
    const card = await screen.findByRole('region', { name: 'Documents and cash: check these by hand' });
    expect(within(card).getByText('NEVER CHECKED')).toBeTruthy();
    expect(within(card).getByText('Cash in small bills')).toBeTruthy();
    await u.click(within(card).getByRole('button', { name: 'I checked them today' }));
    await vi.waitFor(() => expect(screen.getByRole('region', { name: 'Documents and cash: check these by hand' }).textContent).toMatch(/CHECKED.*Last checked 2026-11-21; next check 2027-05-22/));
    flushSync(() => go('kits'));
    expect(await screen.findByRole('region', { name: 'Documents and cash: check these by hand' })).toBeTruthy();
    await expectNoA11yViolations('documents and cash');
  });
});

describe('the Evacuation test (bug-out part B)', () => {
  it('has its own screen under Assessment, reached from the Hunker-Down Test and Bug out, and names what runs out at 1, 3, 7 and 30 days', async () => {
    const { u } = await start();
    flushSync(() => go('testrun'));
    await u.click(await screen.findByRole('button', { name: 'Open the Bug-Out Test' }));
    await screen.findByRole('heading', { name: 'Bug-Out Test', level: 1 });
    flushSync(() => go('bugout'));
    await u.click(await screen.findByRole('button', { name: 'Test this bug-out' }));
    await screen.findByRole('heading', { name: 'Bug-Out Test', level: 1 });
    await u.click(await screen.findByRole('button', { name: 'Run the test' }));
    const r = await screen.findByRole('region', { name: 'Evacuation test result' });
    expect(within(r).getByText('The kits last 1 day: Food runs out first.')).toBeTruthy();
    // Two answers (audit D1): leaving right now, and with time to get ready.
    expect(within(r).getByRole('heading', { name: 'Leave right now' })).toBeTruthy();
    expect(within(r).getByRole('heading', { name: 'Time to get ready' })).toBeTruthy();
    const lengths = within(r).getByRole('table', { name: 'Each length, leaving right now and with time to get ready' });
    expect(within(lengths).getAllByRole('row')).toHaveLength(5);
    expect(lengths.textContent).toMatch(/1 day.*LASTS.*3 days.*RUNS OUT Food runs out on day 2; Water runs out on day 3/s);
    expect(within(r).getByText(/No kit has: light and power/)).toBeTruthy();
    // Every run is kept (audit D2), and opens again as it was.
    const kept = await screen.findByRole('table', { name: 'Every kept Bug-Out Test run, newest first' });
    expect(within(kept).getAllByRole('row')).toHaveLength(2);
    await u.click(within(kept).getByRole('button', { name: /Open the run of/ }));
    expect(await screen.findByText(/A kept run, as it was on/)).toBeTruthy();
    await expectNoA11yViolations('evacuation test');
  });
});

describe('Go: an evacuation in Emergency mode (bug-out part B)', () => {
  it('declares an evacuation and opens the grab list and the evacuation plan', async () => {
    const { b, u, jacob } = await start();
    const meds = await b.api.createEntry({ name: 'Daily medicine', categoryId: 'cat2' } as never, { quantity: 1, acquiredOn: '2026-11-01' } as never, []);
    await b.api.setGrab(meds, { grab: true, tier: 'first', grabberId: jacob });
    flushSync(() => go('bugout'));
    await u.click(await screen.findByRole('button', { name: 'Go: declare an evacuation' }));
    const term = await screen.findByRole('region', { name: 'Emergency home' });
    expect(await within(term).findByText(/EVACUATION \(BUG OUT\) · HAPPENING NOW/)).toBeTruthy();
    const gl = await within(term).findByRole('region', { name: 'Grab list' });
    expect(within(gl).getByRole('heading', { name: /Grab first/ })).toBeTruthy();
    await u.click(within(gl).getByRole('checkbox', { name: /Daily medicine \(Jacob\)/ }));
    // The evacuation plan is the one shown.
    await vi.waitFor(() => expect((within(term).getByLabelText('Plan') as HTMLSelectElement).selectedOptions[0].textContent).toBe('Evacuation'));
    expect(within(term).getByRole('button', { name: 'We are out: start the day count' })).toBeTruthy();
    await expectNoA11yViolations('evacuation in emergency mode');
    (await import('../src/lib/stores/emergency.svelte')).emergency.open = false;
    delete document.documentElement.dataset.emergency;
  });
});

describe('Vehicles (bug-out part B)', () => {
  it('range is mpg times the usual fill; added on Kits or Inventory; the best mpg is the evacuation default', async () => {
    const { b, u } = await start();
    // One added elsewhere (as from Inventory › Locations) with no figures yet; one added right here.
    await b.api.addVehicle('Truck', { mpg: null, tankGal: null, fuelType: 'Gasoline', fill: 0.5 });
    flushSync(() => go('kits'));
    const vh = await screen.findByRole('region', { name: '2. Vehicles' });
    await u.click(await within(vh).findByRole('button', { name: 'Edit Truck' }));
    await u.type(within(vh).getByLabelText('Miles per gallon'), '18');
    await u.type(within(vh).getByLabelText('Tank (gallons)'), '26');
    await u.click(within(vh).getByRole('button', { name: 'Save' }));
    await within(vh).findByRole('button', { name: 'Edit Truck' });
    await u.click(within(vh).getByRole('button', { name: 'Add a vehicle' }));
    const add = within(vh).getByRole('form', { name: 'Add a vehicle' });
    await u.type(within(add).getByLabelText('Name'), 'Car');
    await u.type(within(add).getByLabelText('Miles per gallon'), '32');
    await u.type(within(add).getByLabelText('Tank (gallons)'), '14');
    await u.click(within(add).getByRole('button', { name: 'Add vehicle' }));
    await within(vh).findByRole('button', { name: 'Edit Car' });
    // Car: 32 mpg × half of 14 gallons = 224 miles, and the best mpg.
    expect((await within(vh).findAllByText(/Range:/, { selector: 'p' })).length).toBe(2);
    expect(vh.textContent).toMatch(/Car.*BEST MPG.*224 miles/s);
    // Fuel to keep for leaving (author, 2026-12-08): enough to fill the Car's tank from half full, 7 gal.
    expect(within(vh).getAllByText(/No fuel kept for leaving/).length).toBe(2);
    await u.click(within(vh).getByRole('button', { name: 'Edit Car' }));
    await u.selectOptions(within(vh).getByLabelText('Fuel to keep for leaving'), 'fill');
    await u.click(within(vh).getByRole('button', { name: 'Save' }));
    expect((await within(vh).findByText(/of stored gasoline for leaving/)).textContent).toMatch(/Keeps 7 gal/);
    await expectNoA11yViolations('vehicles');
  });
});

describe('Towns in reach (user, 2026-11-21)', () => {
  it('lists the farthest sizable town in 8 directions; a town opens its coordinates and the map-reading manual', async () => {
    const { b, u } = await start();
    const fm = await b.api.saveGuide(null, { kind: 'manual', title: 'FM 21-26 Map Reading and Land Navigation', summary: 'Maps and compass.' });
    (b.api as unknown as { setMapGuide: (id: string) => void }).setMapGuide(fm);
    await b.api.addVehicle('Car', { mpg: 32, tankGal: 14, fuelType: 'Gasoline', fill: 0.5 });
    flushSync(() => go('kits'));
    const vh = await screen.findByRole('region', { name: '2. Vehicles' });
    await u.type(within(vh).getByLabelText('Home ZIP or postal code'), '68102');
    await u.click(within(vh).getByRole('button', { name: 'Towns in reach of the Car' }));
    const t = await within(vh).findByRole('table', { name: /From ZIP 68102, on 224 miles of road/ });
    expect(within(t).getAllByRole('row')).toHaveLength(9);
    expect(within(t).getByRole('row', { name: /North No town/ })).toBeTruthy();
    expect(within(t).getByRole('row', { name: /West Kearney, NE Town/ })).toBeTruthy();
    // A suburb carries an asterisk, read aloud as "suburb of", with the metro named below.
    expect(within(t).getByRole('row', { name: /Southeast.*Town SE, IA.*suburb of the Kansas City, MO-KS metro area.*City/ })).toBeTruthy();
    expect(screen.getByText(/\* Suburb of a major metro area \(500,000 people or more\): Kansas City, MO-KS\./)).toBeTruthy();
    expect(screen.getByText(/smaller towns are often close-knit and may not welcome outsiders/)).toBeTruthy();
    const kearney = within(t).getByRole('button', { name: 'Kearney, NE' });
    expect(kearney.getAttribute('aria-expanded')).toBe('false');
    await u.click(kearney);
    expect(within(t).getByText('40.70107, -99.08173')).toBeTruthy();
    expect(within(t).getByText(/40° 42′ 4″ N, 99° 4′ 54″ W/)).toBeTruthy();
    await expectNoA11yViolations('towns in reach');
    await u.click(within(t).getByRole('button', { name: 'Read: FM 21-26 Map Reading and Land Navigation' }));
    expect(await screen.findByRole('heading', { name: /FM 21-26 Map Reading/ })).toBeTruthy();
  });
});

describe('Kits are packed from a checklist (process map, flow E)', () => {
  it('a new kit takes its scale weight up front, then opens its checklist; one save packs it', async () => {
    const { b, u } = await start();
    const water = await b.api.createEntry({ name: 'Water bottle', categoryId: 'cat1', unit: 'bottle' } as never, { quantity: 24, acquiredOn: '2026-11-01' } as never, []);
    await b.api.setProductWeight(water, { weightG: 500, volumeMl: null, liquid: null, densityGMl: null });
    await b.api.createEntry({ name: 'Ration bar', categoryId: 'cat1' } as never, { quantity: 12, acquiredOn: '2026-11-01' } as never, []);
    flushSync(() => go('kits'));
    const kits = await screen.findByRole('region', { name: '3. Kits' });
    await u.click(within(kits).getByRole('button', { name: 'Make a kit' }));
    const form = within(kits).getByRole('form', { name: 'New kit' });
    await u.selectOptions(within(form).getByLabelText('Whose kit'), 'Jacob');
    await u.selectOptions(within(form).getByLabelText('Who carries it'), 'Jacob');
    // The scale weight goes in before the kit is saved.
    await u.type(within(form).getByLabelText('Weight on the scale, if weighed'), '12');
    await u.click(within(form).getByRole('button', { name: 'Make the kit' }));

    // The checklist opens on its own: tick, set how many, save once.
    const pack = await within(kits).findByRole('form', { name: 'Pack Personal go-bag: Jacob' });
    await u.click(await within(pack).findByRole('checkbox', { name: /Water bottle/ }));
    const qty = within(pack).getByLabelText('How many Water bottle');
    await u.clear(qty);
    await u.type(qty, '6');
    // The running weight shows before saving: 6 × 500 g.
    expect(within(pack).getByRole('status').textContent).toMatch(/6 lb 9\.8 oz \(3 kg\)/);
    await expectNoA11yViolations('packing checklist');
    await u.click(within(pack).getByRole('button', { name: 'Save the kit' }));
    expect(await within(kits).findByRole('table', { name: 'In Personal go-bag: Jacob' })).toBeTruthy();
    // Checked against its purpose: water is packed; food and documents are named as gaps.
    const needs = within(kits).getByRole('list', { name: 'What Personal go-bag: Jacob needs' });
    expect(needs.textContent).toMatch(/HAS.*Water.*MISSING.*Food/s);
    expect(within(kits).getByText(/Personal go-bag: Jacob: no food, no documents and cash./)).toBeTruthy();
    expect(within(kits).getByText(/weighed 2026-11-20/)).toBeTruthy();
    expect((await screen.findAllByText(/1 items packed/)).length).toBeGreaterThan(0);
  });
});

/** Audit P3 (author, 2026-12-11): Kits and Bug out point to each other. */
describe('Kits and Bug out', () => {
  it('each links to the other', async () => {
    const { u } = await start();
    flushSync(() => go('kits'));
    await screen.findByRole('heading', { name: 'Kits', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Bug out ›' }));
    await screen.findByRole('heading', { name: 'Bug out', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Kits ›' }));
    expect(await screen.findByRole('heading', { name: 'Kits', level: 1 })).toBeTruthy();
  });
});
