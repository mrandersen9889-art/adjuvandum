/**
 * Several households on one computer (author, 2026-12-10: "it should show the last household to use the app ...
 * but also a list of other households that you could try to log into"). The list file, folders and names are
 * tested in Rust (src-tauri/src/households.rs); here: the sign-in screen and Settings, with Narrator labels.
 */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('Sign-in › households', () => {
  it('shows the household, adds another with its own setup, and goes back to sign-in', async () => {
    const b = useBackend('locked');
    const u = userEvent.setup();
    render(App);
    const group = await screen.findByRole('group', { name: 'Household: Household 1' });
    await expectNoA11yViolations('sign-in: households');
    await u.click(within(group).getByRole('button', { name: 'Add a household on this computer…' }));
    await u.type(within(group).getByLabelText('Name to show at sign-in'), 'Grandma');
    await u.click(within(group).getByRole('checkbox', { name: /Show it on this list/ }));
    await u.click(within(group).getByRole('button', { name: 'Add and set it up' }));
    // Its own setup, with a way back.
    expect(await screen.findByRole('heading', { name: 'Set up Grandma', level: 1 })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Back to sign-in' }));
    expect(await screen.findByRole('group', { name: 'Household: Household 1' })).toBeTruthy();
    // A name not set up is never found by typing it.
    await u.click(screen.getByRole('button', { name: 'Another household, not on the list…' }));
    await u.type(screen.getByLabelText('Its name, as it chose to be shown'), 'Grandma');
    await u.click(screen.getByRole('button', { name: 'Find it' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/No household by that name/);
    void b;
  });

  it('a household names itself in Settings, and the sign-in screen shows that name', async () => {
    useBackend('locked');
    const u = userEvent.setup();
    render(App);
    await waitFor(() => expect(screen.getByLabelText('PIN')).toBeTruthy());
    await u.type(screen.getByLabelText('PIN'), 'household-pin{Enter}');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const { go } = await import('../src/lib/stores/nav.svelte');
    const { flushSync } = await import('svelte');
    flushSync(() => go('settings'));
    const card = await screen.findByRole('region', { name: 'This household on this computer' });
    const name = within(card).getByLabelText('Name shown at sign-in') as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe('Household 1'));
    await u.clear(name);
    await u.type(name, 'The Millers');
    await u.click(within(card).getByRole('button', { name: 'Save' }));
    await u.keyboard('{Control>}l{/Control}');
    expect(await screen.findByRole('group', { name: 'Household: The Millers' })).toBeTruthy();
  });
});

/** Author, 2026-12-10: "Upload Data from Old Device", by Bluetooth, Wi-Fi or USB stick; the old device asks whether to keep its copy. */
describe('Moving to a new device', () => {
  it('the new computer shows a code, receives the household, and opens it beside its own with the old PIN', async () => {
    useBackend('locked');
    const u = userEvent.setup();
    render(App);
    await u.click(await screen.findByRole('button', { name: 'Upload Data from Old Device' }));
    expect(await screen.findByRole('heading', { name: 'Upload Data from Old Device', level: 1 })).toBeTruthy();
    await u.click(screen.getByRole('radio', { name: /Bluetooth/ }));
    await u.click(screen.getByRole('button', { name: 'Start' }));
    expect(await screen.findByLabelText('Code 1 2 3 4 5 6')).toBeTruthy();
    const pin = await screen.findByLabelText("The household's PIN from the old device");
    await expectNoA11yViolations('move: receive');
    await u.type(pin, 'wrong-pin-1');
    await u.click(screen.getByRole('button', { name: 'Open it' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/not correct/);
    await u.clear(pin);
    await u.type(pin, 'old-device-pin');
    await u.click(screen.getByRole('button', { name: 'Open it' }));
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    // Beside the household already here: both on the list at sign-in.
    await u.keyboard('{Control>}l{/Control}');
    const group = await screen.findByRole('group', { name: 'Household: The Okafors' });
    const pick = within(group).getByLabelText('Sign in to') as HTMLSelectElement;
    expect([...pick.options].map((o) => o.text)).toEqual(['The Okafors', 'Household 1']);
  });

  it('the old computer sends with the code, then keeps a copy by default, or removes it with its PIN', async () => {
    useBackend('locked');
    const u = userEvent.setup();
    render(App);
    await u.type(await screen.findByLabelText('PIN'), 'household-pin{Enter}');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const { go } = await import('../src/lib/stores/nav.svelte');
    const { flushSync } = await import('svelte');
    flushSync(() => go('settings'));
    const card = await screen.findByRole('region', { name: 'Move to a new device' });
    await u.click(within(card).getByRole('button', { name: 'Send' }));
    expect((await within(card).findByRole('alert')).textContent).toMatch(/6-digit code/);
    await u.type(within(card).getByLabelText('Code shown on the new computer'), '123 456');
    await u.click(within(card).getByRole('button', { name: 'Send' }));

    const ask = await within(card).findByRole('alertdialog', { name: 'Keep a copy on this computer?' });
    await waitFor(() => expect(document.activeElement).toBe(within(ask).getByRole('button', { name: 'Keep a copy' })));
    await expectNoA11yViolations('move: keep a copy?');
    await u.click(within(ask).getByRole('button', { name: 'Remove it from this computer…' }));
    await u.type(within(ask).getByLabelText("This household's PIN, to remove it"), 'household-pin');
    await u.click(within(ask).getByRole('button', { name: 'Remove it from this computer' }));
    // Nothing left on this computer: first-launch setup.
    expect(await screen.findByRole('heading', { name: 'Welcome to Adjuvandum', level: 1 })).toBeTruthy();
  });
});
