/**
 * Before you begin, and where we live (user, 2026-11-24): the understandings
 * asked after setup and after a major update, the home ZIP (found from the town
 * if need be), and the temporary ZIP on the move. The version rule and the
 * Census lookups are checked in src-tauri (welcome/tests.rs, location/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { whereAmI } from '../src/lib/stores/where.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
  whereAmI.open = false;
});

describe('Before you begin', () => {
  it('comes back after a major update; every statement must be ticked; the ZIP can be found from the town', async () => {
    const b = useBackend('unlocked');
    (b.api as unknown as { _majorUpdate: () => void })._majorUpdate();
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Before you begin', level: 1 });
    expect(screen.getByText(/After each major update/)).toBeTruthy();
    expect(screen.getByText(/I track my stockpile here/)).toBeTruthy();
    const go = screen.getByRole('button', { name: 'I understand: continue' }) as HTMLButtonElement;
    expect(go.disabled).toBe(true);
    // Town, not ZIP: Bennington, Nebraska.
    await u.click(screen.getByRole('button', { name: /Don't know the ZIP\? Find it from the town and state/ }));
    await u.type(screen.getByRole('textbox', { name: 'Town' }), 'Benn');
    await u.selectOptions(screen.getByRole('combobox', { name: 'State (optional)' }), 'NE');
    await u.click(await screen.findByRole('button', { name: 'Bennington, NE: ZIP 68007' }));
    expect((screen.getByRole('textbox', { name: 'Home ZIP or postal code' }) as HTMLInputElement).value).toBe('68007');
    expect(await screen.findByText('Near Bennington, NE.')).toBeTruthy();
    await expectNoA11yViolations('before you begin');
    for (const box of screen.getAllByRole('checkbox')) await u.click(box);
    await u.click(go);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(await b.api.homeZip()).toBe('68007');
    expect((await b.api.acknowledgments()).needed).toBe(false);
  });

  it('never blocks an emergency: Emergency mode opens now, and it asks again next time', async () => {
    const b = useBackend('unlocked');
    (b.api as unknown as { _majorUpdate: () => void })._majorUpdate();
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Before you begin', level: 1 });
    await u.click(screen.getByRole('button', { name: 'Open Emergency mode now' }));
    await screen.findByRole('heading', { name: 'Emergency home', level: 1 });
    expect((await b.api.acknowledgments()).needed).toBe(true);
  });
});

describe('Where we live', () => {
  async function boot() {
    const b = useBackend('unlocked');
    await b.api.setHomeZip('68102');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const dlg = screen.queryByRole('dialog');
    if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    return { b, u };
  }

  it('Bug Out works from where the household is now, set in Where am I now, until cleared', async () => {
    const { b, u } = await boot();
    await b.api.addVehicle('Car', { mpg: 32, tankGal: 14, fuelType: 'Gasoline', fill: 0.5 });
    flushSync(() => go('kits'));
    const vh = await screen.findByRole('region', { name: '2. Vehicles' });
    expect(await within(vh).findByText(/near Omaha, NE/)).toBeTruthy();
    await u.click(within(vh).getByRole('button', { name: 'On the move? Set where you are now' }));
    const dlg = await screen.findByRole('dialog', { name: 'Where am I now' });
    await u.type(within(dlg).getByRole('textbox', { name: 'Postal code, town, coordinates or grid reference' }), 'Fremont');
    await u.click(within(dlg).getByRole('button', { name: 'Find' }));
    await u.click(await within(dlg).findByRole('button', { name: 'Use: Fremont, Nebraska, United States' }));
    expect(await within(dlg).findByText(/31.4 miles east/)).toBeTruthy();
    await u.click(within(dlg).getByRole('button', { name: 'Close' }));
    expect(await within(vh).findByText('ON THE MOVE')).toBeTruthy();
    await u.click(within(vh).getByRole('button', { name: 'Towns in reach of the Car' }));
    expect(await within(vh).findByRole('table', { name: /From Fremont, Nebraska/ })).toBeTruthy();
    expect(await b.api.homeZip()).toBe('68102');
    await u.click(within(vh).getByRole('button', { name: 'Back home: clear it' }));
    expect((await b.api.whereabouts()).workingZip).toBe('68102');
    await expectNoA11yViolations('vehicles with where from');
  });

  it('Where am I now: open from anywhere; a Canadian postal code shows kilometers; on foot; the map menu', async () => {
    const { b, u } = await boot();
    await b.api.addVehicle('Car', { mpg: 32, tankGal: 14, fuelType: 'Gasoline', fill: 0.5 });
    await u.click(screen.getByRole('button', { name: 'Where am I now' }));
    const dlg = await screen.findByRole('dialog', { name: 'Where am I now' });
    expect(await within(dlg).findByRole('heading', { name: 'At home' })).toBeTruthy();
    // Towns in reach on the map: blue a day's walk, green three days, grey by car, linked to the car.
    expect(await within(dlg).findByText(/A day's walk \(circle\)/)).toBeTruthy();
    expect(within(dlg).getByText(/Kearney, NE: a day's walk/)).toBeTruthy();
    expect(within(dlg).getByRole('button', { name: 'Open the Car on Kits › Vehicles' })).toBeTruthy();
    expect(within(dlg).getByText(/12.4 miles \(20 km\) a day/)).toBeTruthy();
    expect(within(dlg).getByText(/FM 21-18/)).toBeTruthy();
    await u.click(within(dlg).getByRole('button', { name: "Towns within one day's walk" }));
    expect(await within(dlg).findByRole('table', { name: /on 12 miles of road/ })).toBeTruthy();
    expect(within(dlg).getByText('Starting point: In Omaha, Nebraska, United States.')).toBeTruthy();
    // The map's menu is the keyboard's way to choose a state or province.
    const menu = await within(dlg).findByRole('combobox', { name: 'State, province or country' });
    // Zoom by buttons; choosing a province zooms to it.
    const view = () => within(dlg).getByRole('img', { name: /Map of North America/ }).getAttribute('viewBox');
    const whole = view();
    await u.click(within(dlg).getByRole('button', { name: 'Zoom in' }));
    expect(view()).not.toBe(whole);
    expect(within(dlg).getByText(/Zoomed 1.6 times/)).toBeTruthy();
    await u.click(within(dlg).getByRole('button', { name: 'Whole map' }));
    expect(view()).toBe(whole);
    await u.selectOptions(menu, 'CA-AB');
    expect(within(dlg).getByText('Town searches look in Alberta only; the map shows it.')).toBeTruthy();
    expect(view()).not.toBe(whole);
    await u.type(within(dlg).getByRole('textbox', { name: 'Postal code, town, coordinates or grid reference' }), 'T0A 0A0');
    await u.click(within(dlg).getByRole('button', { name: 'Find' }));
    await u.click(await within(dlg).findByRole('button', { name: /Use: T0A 0A0 \(Abee, Alberta, Canada\)/ }));
    expect(await within(dlg).findByRole('heading', { name: 'Where we are' })).toBeTruthy();
    expect(within(dlg).getByText(/31.4 miles \(50.5 km\) east/)).toBeTruthy();
    expect(within(dlg).getByText('14T PL 54227 87570')).toBeTruthy();
    await expectNoA11yViolations('where am I now');
    await u.keyboard('{Escape}');
    expect(screen.queryByRole('dialog', { name: 'Where am I now' })).toBeNull();
  });

  it('Settings changes the home ZIP after a move', async () => {
    const { b, u } = await boot();
    flushSync(() => go('settings'));
    const card = await screen.findByRole('region', { name: 'Where we live' });
    const zip = within(card).getByRole('textbox', { name: 'Home ZIP or postal code' });
    await within(card).findByText('Near Omaha, NE.');
    await u.clear(zip);
    await u.type(zip, '80202');
    await within(card).findByText('Near Denver, CO.');
    await u.click(within(card).getByRole('button', { name: 'Save home ZIP' }));
    expect(await within(card).findByText('Home ZIP saved: 80202.')).toBeTruthy();
    expect(await b.api.homeZip()).toBe('80202');
    await expectNoA11yViolations('where we live');
  });
});

describe('Before you begin, from Settings', () => {
  it('opens again on request, and nothing else changes', async () => {
    const b = useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const dlg = screen.queryByRole('dialog');
    if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    flushSync(() => go('settings'));
    await u.click(await screen.findByRole('button', { name: 'Read the understandings again' }));
    await screen.findByRole('heading', { name: 'Before you begin', level: 1 });
    for (const box of screen.getAllByRole('checkbox')) await u.click(box);
    await u.click(screen.getByRole('button', { name: 'I understand: continue' }));
    expect((await b.api.acknowledgments()).needed).toBe(false);
  });
});

describe('Terms of Use', () => {
  it('are in About for later reference, the same statements as the opening agreement, by heading', async () => {
    const b = useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const dlg = screen.queryByRole('dialog');
    if (dlg) await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    flushSync(() => go('about'));
    const terms = await screen.findByRole('region', { name: 'Terms of Use' });
    await within(terms).findByRole('heading', { name: 'Safety', level: 3 });
    for (const h of ['What Adjuvandum is', 'Safety', 'Law', 'Knowledge and data', 'My data']) expect(within(terms).getByRole('heading', { name: h, level: 3 })).toBeTruthy();
    const a = await b.api.acknowledgments();
    expect(within(terms).getAllByRole('listitem')).toHaveLength(a.understandings.length);
    expect(within(terms).getByText(/provided as is, without warranty/)).toBeTruthy();
    await expectNoA11yViolations('terms of use');
  });
});
