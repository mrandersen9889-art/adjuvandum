/**
 * Batch B: the opening window and the "!" buttons with live counts.
 * The rules (what is critical, what is a caution) are checked in
 * src-tauri attention/tests.rs; here: the window on unlock, both lists with
 * Open links, "All is well", the counts refreshing after a save, and Emergency
 * mode skipping the window but keeping the buttons.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { resetNav, nav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { api, type Alert, type Attention } from '../src/lib/api';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
});

const line = (key: string, kind: Alert['kind'], title: string, screen: string, extra: Partial<Alert> = {}): Alert => ({
  key, kind, title, detail: `${title} detail.`, screen, productId: null, goalId: null, personId: null, reconfirm: false, ...extra,
});

function withAttention(lists: { critical: Alert[]; caution: Alert[] }) {
  const b = useBackend('unlocked');
  let calls = 0;
  (b.api as unknown as { attention: () => Promise<Attention> }).attention = async () => {
    calls++;
    return { today: '2026-11-24', critical: [...lists.critical], caution: [...lists.caution] };
  };
  return { b, lists, calls: () => calls };
}

describe('Opening window', () => {
  it('opens on unlock with critical first, each line with Open, and continues to the Dashboard', async () => {
    withAttention({
      critical: [line('task:1', 'task', 'Overdue task: Generator test', 'tasks'), line('goal:g1', 'goal', 'Goal slipping: Water', 'goals', { goalId: 'g1' })],
      caution: [line('tie:p1', 'tie', 'Tie untested for a year: Ruth', 'relationships', { personId: 'p1' })],
    });
    const u = userEvent.setup();
    render(App);
    const dlg = await screen.findByRole('dialog', { name: 'Before you begin' });
    const heads = within(dlg).getAllByRole('heading', { level: 3 }).map((h) => h.textContent?.trim());
    expect(heads).toEqual(['! Critical (2)', '! Caution (1)']);
    expect(within(dlg).getByRole('button', { name: 'Open: Overdue task: Generator test' })).toBeTruthy();
    await expectNoA11yViolations('the opening window');

    await u.click(within(dlg).getByRole('button', { name: 'Continue to the Dashboard' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    // The buttons carry the counts, and either one opens the lists again.
    const red = screen.getByRole('button', { name: '2 critical items: open the list' });
    expect(screen.getByRole('button', { name: '1 caution item: open the list' })).toBeTruthy();
    await u.click(red);
    const again = await screen.findByRole('dialog', { name: 'Needs attention' });
    await u.click(within(again).getByRole('button', { name: 'Open: Tie untested for a year: Ruth' }));
    expect(nav.current).toBe('relationships');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('says all is well when both lists are empty, and Escape closes it', async () => {
    withAttention({ critical: [], caution: [] });
    const u = userEvent.setup();
    render(App);
    const dlg = await screen.findByRole('dialog', { name: 'Before you begin' });
    expect(within(dlg).getByText('All is well. Maintain current discipline.')).toBeTruthy();
    await u.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.getByRole('button', { name: '0 critical items: open the list' })).toBeTruthy();
  });

  it('refreshes the counts after a save, with no polling', async () => {
    const { lists, calls } = withAttention({ critical: [], caution: [] });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('dialog', { name: 'Before you begin' });
    await u.keyboard('{Escape}');
    const before = calls();
    lists.critical.push(line('task:2', 'task', 'Overdue task: Filters', 'tasks'));
    // A read does not ask again; a save does.
    await api.household();
    await new Promise((r) => setTimeout(r, 5));
    expect(calls()).toBe(before);
    await api.savePerson(null, { name: 'Ann' } as never);
    await waitFor(() => expect(screen.getByRole('button', { name: '1 critical item: open the list' })).toBeTruthy());
  });

  it('is skipped when the app reopens in Emergency mode; the buttons stay on Emergency home', async () => {
    const { b } = withAttention({ critical: [line('emergency', 'emergency', 'Emergency declared: Tornado', 'emergency')], caution: [] });
    await b.api.setEmergencyMode(true);
    render(App);
    await screen.findByRole('heading', { name: 'Emergency home', level: 1 });
    await waitFor(() => expect(screen.getByRole('button', { name: '1 critical item: open the list' })).toBeTruthy());
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

describe('Stale ties', () => {
  it('shows "counts as unsure" on the contact, and Reconfirmed clears it', async () => {
    const b = useBackend('unlocked');
    const api8 = b.api as unknown as { markStale: (id: string) => void; trustState: (id: string) => Promise<{ stale: boolean }> };
    const options = await b.api.peopleOptions();
    const ruth = await b.api.saveContact(null, { name: 'Ruth', circleId: options.circles[0].key, sex: 'female', consent: true, contactKind: 'person', trust: 'yes', orgKind: null } as never);
    api8.markStale(ruth);
    const { default: ContactView } = await import('../src/lib/components/ContactView.svelte');
    const u = userEvent.setup();
    render(ContactView, { id: ruth, options, household: [], onclose: () => {} });
    expect(await screen.findByText(/Not confirmed or tested since 2025-10-01/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Reconfirmed with them today' }));
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Reconfirmed with them today' })).toBeNull());
    expect((await api8.trustState(ruth)).stale).toBe(false);
  });
});
