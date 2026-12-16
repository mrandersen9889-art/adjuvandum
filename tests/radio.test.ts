/** Inventory › Radio (author, 2026-11-30): download on request, the county's SAME code, our radios, what we can hear and talk on. */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('Inventory › Radio', () => {
  it('downloads only when pressed, sets the SAME code, and marks what our radios hear and talk on', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Radio' }));
    expect(await screen.findByText(/Not downloaded yet\./)).toBeTruthy();
    expect(screen.queryByRole('cell', { name: 'KIH61 Omaha' })).toBeNull();
    await u.click(screen.getByRole('button', { name: 'Download radio data for this address' }));
    expect(await screen.findByRole('cell', { name: 'KIH61 Omaha' })).toBeTruthy();
    // AM and FM stations near home, AM in kHz as the dial reads; marked from the state's EAS plan (2026-12-01).
    const kfab = (await screen.findByRole('cell', { name: 'KFAB' })).closest('tr')!;
    expect(kfab.textContent).toMatch(/1110 kHz/);
    expect(kfab.textContent).toMatch(/carries hundreds of miles at night/);
    expect(screen.getByRole('cell', { name: 'KIWR' }).closest('tr')!.textContent).toMatch(/89\.7 MHz/);
    await u.selectOptions(within(kfab).getByLabelText('Emergency Alert System role of KFAB'), 'LP-1');
    expect(await within(screen.getByRole('cell', { name: 'KFAB' }).closest('tr')!).findByText(/EAS: Local Primary 1/)).toBeTruthy();
    await u.selectOptions(screen.getByLabelText(/Your county/), '031055');
    expect(await screen.findByText(/SAME 031055/)).toBeTruthy();

    // A GMRS handheld talks on GMRS and FRS; the weather radio hears NOAA.
    const add = screen.getByRole('form', { name: 'Add a radio' });
    await u.type(within(add).getByLabelText('Radio'), 'Kitchen weather radio');
    await u.click(within(add).getByLabelText('NOAA Weather Radio: hears'));
    await u.click(within(add).getByRole('button', { name: 'Add the radio' }));
    await u.type(within(add).getByLabelText('Radio'), 'GMRS handhelds');
    await u.click(within(add).getByLabelText('FRS: talks'));
    await u.click(within(add).getByRole('button', { name: 'Add the radio' }));
    expect(await screen.findByText('GMRS handhelds')).toBeTruthy();

    await u.selectOptions(screen.getByLabelText('Show'), 'talk');
    const table = screen.getByRole('table', { name: 'Frequencies' });
    expect(within(table).getByRole('cell', { name: '20' })).toBeTruthy();
    expect(within(table).queryByRole('cell', { name: 'KIH61 Omaha' })).toBeNull();
    await u.selectOptions(screen.getByLabelText('Show'), 'hear');
    expect(within(table).getByRole('cell', { name: 'KIH61 Omaha' })).toBeTruthy();

    // A repeater we know.
    const own = screen.getByRole('form', { name: 'Add a frequency we know' });
    await u.type(within(own).getByLabelText('MHz'), '146.94');
    await u.type(within(own).getByLabelText('What it is'), 'County ARES repeater');
    await u.click(within(own).getByRole('button', { name: 'Add a frequency we know' }));
    await u.selectOptions(screen.getByLabelText('Show'), 'all');
    expect(await within(table).findByText('County ARES repeater')).toBeTruthy();
    await expectNoA11yViolations('inventory: radio');
  });
});

describe('Inventory › Radio › How radio works', () => {
  it('explains bands, antennas, repeaters, terms, licenses, tips and safety, and comes back', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Radio' }));
    await u.click(await screen.findByRole('button', { name: /How radio works/ }));
    for (const h of ['Frequencies and bands', 'Antennas', 'Repeaters', 'Other words', 'Licenses', 'On the air', 'Tips', 'Safety', 'Being found by radio (direction finding)'])
      expect(screen.getByRole('heading', { name: h })).toBeTruthy();
    expect(screen.getByText(/Power lines:/)).toBeTruthy();
    await expectNoA11yViolations('radio: how radio works');
    await u.click(screen.getByRole('button', { name: 'Back to Radio' }));
    expect(await screen.findByRole('button', { name: 'Download radio data for this address' })).toBeTruthy();
  });
});

describe('Inventory › Radio by stick (author, 2026-12-04)', () => {
  it('saves the files to a stick on a connected computer and loads them on one without internet', async () => {
    const fake = useBackend('unlocked');
    fake.api.chooseFolder = async () => 'E:\\';
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Radio' }));
    await u.click(await screen.findByText('No internet on this computer? Bring the radio files on a stick'));
    await u.click(screen.getByRole('button', { name: 'Save radio files to a stick' }));
    expect(await screen.findByText(/Saved the radio files .* to E:\\Adjuvandum radio files/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Load radio files from a stick' }));
    expect(await screen.findByRole('cell', { name: 'KIH61 Omaha' })).toBeTruthy();
    expect(screen.getByText(/Loaded from a stick about 26 MB/)).toBeTruthy();
    await expectNoA11yViolations('radio by stick');
  });
});
