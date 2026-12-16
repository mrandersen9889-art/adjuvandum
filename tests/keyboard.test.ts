/**
 * Phase 0 "done when": every screen works by keyboard alone.
 * These tests drive the interface with Tab, Enter, arrows and shortcuts only:
 * no mouse clicks anywhere.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { expectNoA11yViolations, useBackend } from './helpers';
import { resetNav } from '../src/lib/stores/nav.svelte';
import { setTextScale } from '../src/lib/stores/prefs.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

const user = () => userEvent.setup();

/** Press Tab until `target` has focus (fails if it never does). */
async function tabTo(u: ReturnType<typeof userEvent.setup>, target: HTMLElement, max = 120) {
  for (let i = 0; i < max && document.activeElement !== target; i++) await u.tab();
  expect(document.activeElement, `could not Tab to ${target.textContent || target.id}`).toBe(target);
}

beforeEach(() => {
  resetNav();
  setTextScale(100);
});

describe('first-time setup by keyboard', () => {
  it('completes setup, confirms the recovery key and lands on About', async () => {
    const b = useBackend('setup');
    const u = user();
    render(App);

    await tabTo(u, await screen.findByRole('button', { name: 'Start setup' }));
    await u.keyboard('{Enter}');

    // PIN field is focused automatically; letters and symbols are allowed.
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('PIN')));
    await u.keyboard('Bread & Salt 2026');
    await tabTo(u, screen.getByLabelText('PIN again'));
    await u.keyboard('Bread & Salt 2026{Enter}');

    await screen.findByRole('heading', { name: 'Save your recovery key' });
    await tabTo(u, screen.getByRole('checkbox', { name: /printed or written down/ }));
    await u.keyboard(' ');
    await tabTo(u, screen.getByRole('button', { name: 'Continue' }));
    await u.keyboard('{Enter}');

    // Type back the two groups asked for, as read from their labels.
    const groups = b.state.recovery.split('-');
    const inputs = await screen.findAllByLabelText(/^Group \d$/);
    for (const input of inputs) {
      const n = Number(document.querySelector(`label[for="${input.id}"]`)!.textContent!.match(/\d/)![0]);
      await tabTo(u, input);
      await u.keyboard(groups[n - 1].toLowerCase());
    }
    await u.keyboard('{Enter}');

    // Before you begin: tick each understanding by keyboard, then go on.
    await screen.findByRole('heading', { name: 'Before you begin' });
    const go = screen.getByRole('button', { name: 'I understand: continue' }) as HTMLButtonElement;
    expect(go.disabled).toBe(true);
    for (const box of screen.getAllByRole('checkbox')) {
      await tabTo(u, box);
      await u.keyboard(' ');
    }
    expect(go.disabled).toBe(false);
    await tabTo(u, go);
    await u.keyboard('{Enter}');

    expect(await screen.findByRole('heading', { name: 'About Adjuvandum' })).toBeTruthy();
    expect(b.state.pin).toBe('Bread & Salt 2026');
  });

  it('rejects a PIN shorter than 8 characters', async () => {
    useBackend('setup');
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Start setup' }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('PIN')));
    await u.keyboard('short{Tab}{Tab}short{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/at least 8/);
  });
});

describe('unlocking by keyboard', () => {
  it('unlocks with the PIN and focuses the dashboard heading', async () => {
    useBackend('locked');
    const u = user();
    render(App);
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('PIN')));
    await u.keyboard('household-pin{Enter}');
    const h = await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await waitFor(() => expect(document.activeElement).toBe(h));
  });

  it('reports a wrong PIN and how many tries are left', async () => {
    useBackend('locked');
    const u = user();
    render(App);
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('PIN')));
    await u.keyboard('wrong-pin!{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/4 tries left/);
  });

  it('recovers with the recovery key and sets a new PIN', async () => {
    const b = useBackend('locked');
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Forgot PIN?' }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Recovery key')));
    await u.keyboard('abcd efgh ijkl mnop qrst uvwx yz23 4567');
    await tabTo(u, screen.getByLabelText('New PIN'));
    await u.keyboard('new pin 12345');
    await tabTo(u, screen.getByLabelText('New PIN again'));
    await u.keyboard('new pin 12345{Enter}');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(b.state.pin).toBe('new pin 12345');
  });
});

describe('backups by keyboard (Phase 10)', () => {
  it('a new computer restores from a backup file instead of setting up', async () => {
    const b = useBackend('setup');
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Restore from a backup' }));
    await u.keyboard('{Enter}');
    await screen.findByRole('heading', { name: 'Restore from a backup' });
    await tabTo(u, screen.getByRole('button', { name: /Choose the backup file/ }));
    await u.keyboard('{Enter}');
    expect(await screen.findByText(/Adjuvandum backup 2026-12-02\.adjbackup/)).toBeTruthy();
    await tabTo(u, screen.getByLabelText('Recovery key'));
    await u.keyboard('abcd efgh ijkl mnop qrst uvwx yz23 4567');
    await tabTo(u, screen.getByLabelText('New PIN'));
    await u.keyboard('restored-pin-1');
    await tabTo(u, screen.getByLabelText('New PIN again'));
    await u.keyboard('restored-pin-1{Enter}');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(b.state.restoredFrom).toMatch(/\.adjbackup$/);
    expect(b.state.pin).toBe('restored-pin-1');
  });

  it('the unlock screen offers restoring, and says nothing is lost', async () => {
    useBackend('locked');
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Restore from a backup' }));
    await u.keyboard('{Enter}');
    expect(await screen.findByText(/set aside, not deleted/)).toBeTruthy();
    await tabTo(u, screen.getByLabelText('Recovery key'));
    await u.keyboard('WRONG-WRONG-WRONG-WRONG-WRONG-WRONG-WRONG-WRONG');
    await tabTo(u, screen.getByLabelText('New PIN'));
    await u.keyboard('restored-pin-1');
    await tabTo(u, screen.getByLabelText('New PIN again'));
    await u.keyboard('restored-pin-1{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/Choose the backup file first/);
  });

  it('the unlock screen names the backup and asks before replacing the household (2026-12-03)', async () => {
    const b = useBackend('locked');
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Restore from a backup' }));
    await u.keyboard('{Enter}');
    await tabTo(u, screen.getByRole('button', { name: /Choose the backup file/ }));
    await u.keyboard('{Enter}');
    await screen.findByText(/Adjuvandum backup 2026-12-02\.adjbackup/);
    await tabTo(u, screen.getByLabelText('Recovery key'));
    await u.keyboard(b.state.recovery);
    await tabTo(u, screen.getByLabelText('New PIN'));
    await u.keyboard('restored-pin-1');
    await tabTo(u, screen.getByLabelText('New PIN again'));
    await u.keyboard('restored-pin-1{Enter}');
    expect(await screen.findByRole('heading', { name: 'Replace the household on this computer?' })).toBeTruthy();
    expect(screen.getByText('Miller Household')).toBeTruthy();
    expect(b.state.restoredFrom).toBe('');
    await tabTo(u, screen.getByRole('button', { name: 'Yes, replace it with Miller Household' }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(b.state.restoredFrom).toMatch(/\.adjbackup$/));
  });

  it('the unlock screen brings back data a restore set aside, with its old PIN (2026-12-03)', async () => {
    const b = useBackend('locked');
    b.state.kept = ['2026-12-03T15-00-00Z'];
    const u = user();
    render(App);
    await tabTo(u, await screen.findByRole('button', { name: 'Bring back replaced data' }));
    await u.keyboard('{Enter}');
    await tabTo(u, await screen.findByRole('button', { name: 'Choose' }));
    await u.keyboard('{Enter}');
    await tabTo(u, screen.getByLabelText('Its old PIN or recovery key'));
    await u.keyboard('wrong-pin-1{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/does not open this copy/);
    await tabTo(u, screen.getByLabelText('Its old PIN or recovery key'));
    await u.keyboard('{Control>}a{/Control}testy-pin-1{Enter}');
    expect(await screen.findByText('Testy Family')).toBeTruthy();
    await tabTo(u, screen.getByRole('button', { name: 'Bring back Testy Family' }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(b.state.broughtBack).toBe('2026-12-03T15-00-00Z'));
    expect(b.state.kept).toEqual(['2026-12-03T16-00-00Z']);
  });

  it('Settings: make a backup to a stick, then check it with the recovery key', async () => {
    const b = useBackend('unlocked');
    const u = user();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await u.keyboard('{Control>}k{/Control}');
    await u.keyboard('settings{Enter}');
    await screen.findByRole('heading', { name: 'Settings', level: 1 });
    expect(await screen.findByText(/No backup file made yet/)).toBeTruthy();
    await tabTo(u, screen.getByRole('button', { name: 'Make a backup…' }));
    await u.keyboard('{Enter}');
    expect((await screen.findByText(/Backup saved:/, { selector: 'p' })).textContent).toMatch(/E:\\Adjuvandum backup \d{4}-\d{2}-\d{2}\.adjbackup/);
    expect(b.state.backupPlace).toMatch(/^E:/);

    await tabTo(u, screen.getByRole('button', { name: /Choose the backup file/ }));
    await u.keyboard('{Enter}');
    await tabTo(u, screen.getByRole('textbox', { name: 'Recovery key' }));
    await u.keyboard('wrong key{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/does not open this backup/);
    await u.clear(screen.getByRole('textbox', { name: 'Recovery key' }));
    await u.keyboard('ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23-4567{Enter}');
    expect(await screen.findByText(/passed every check/, { selector: 'p' })).toBeTruthy();
    expect(screen.getByText(/2 people, 3 items with 4 lots/)).toBeTruthy();
    expect(await screen.findByText(/Last checked 2026-12-02/)).toBeTruthy();
  });
});

describe('newer public data by keyboard (Phase 10)', () => {
  async function settings(reply: 'updated' | 'format_changed') {
    const b = useBackend('unlocked');
    b.state.usdaReply = reply;
    const u = user();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await u.keyboard('{Control>}k{/Control}');
    await u.keyboard('settings{Enter}');
    await screen.findByRole('heading', { name: 'Settings', level: 1 });
    expect(await screen.findByText(/Foundation Foods 2026-04-30 \(built in\)/)).toBeTruthy();
    await tabTo(u, screen.getByRole('button', { name: 'Check for newer data' }));
    await u.keyboard('{Enter}');
    return { b };
  }

  it('a newer release is reported with how our items move, and waits for the next start', async () => {
    const { b } = await settings('updated');
    expect(await screen.findByText(/6 new, 1 removed, 12 with changed values/, { selector: 'p' })).toBeTruthy();
    const table = screen.getByRole('table', { name: /How your own items' estimates move/ });
    expect(table.textContent).toMatch(/Pinto beans.*347 kcal.*352 kcal.*iron, vitamin b12/);
    expect(screen.getByText(/Foundation Foods 2026-10-29: close and reopen/)).toBeTruthy();
    expect(screen.getByRole('table', { name: 'Every check, newest first' }).textContent).toMatch(/USDA foods.*Updated/);
    expect(b.state.usdaChecked).toBe(new Date().toLocaleDateString('en-CA') /* the household's own date, not UTC */);
    await expectNoA11yViolations('Settings › Newer public data');
  });

  it('a changed layout keeps the old data and says so plainly', async () => {
    await settings('format_changed');
    expect((await screen.findByText(/Kept the data you have/)).parentElement!.textContent).toMatch(/food\.csv is missing.*stays in use/);
    expect(screen.queryByText(/close and reopen/)).toBeNull();
    expect(screen.getByRole('table', { name: 'Every check, newest first' }).textContent).toMatch(/Not used: incomplete or changed layout; old data kept/);
  });
});

describe('main shell by keyboard', () => {
  async function unlocked() {
    useBackend('unlocked');
    const u = user();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    return u;
  }

  it('reaches every sidebar section with Tab and opens it with Enter', async () => {
    const u = await unlocked();
    const nav = screen.getByRole('navigation', { name: 'Sections' });
    const names = ['Household', 'Inventory', 'Skills', 'Goals', 'Library', 'Relationships', 'Emergency Plans', 'Hunker-Down Test', 'Reports', 'Settings', 'Dashboard'];
    for (const name of names) {
      const btn = [...nav.querySelectorAll('button')].find((b) => b.textContent!.trim() === name)!;
      await tabTo(u, btn, 200); // from a screen it walks every control there, then wraps to the sidebar
      await u.keyboard('{Enter}');
      const h = await screen.findByRole('heading', { name: name === 'Settings' ? 'Settings' : name, level: 1 });
      await waitFor(() => expect(document.activeElement).toBe(h));
      expect(btn.getAttribute('aria-current')).toBe('page');
    }
  }, 40_000); // Tab walks every control on each screen, so this grows with the app.

  it('first Tab reaches the skip link, which jumps to the main content', async () => {
    const u = await unlocked();
    (document.activeElement as HTMLElement)?.blur();
    await u.tab();
    expect(document.activeElement?.textContent).toBe('Skip to main content');
  });

  it('Ctrl+K opens search; typing, arrows and Enter navigate; Esc closes', async () => {
    const u = await unlocked();
    await u.keyboard('{Control>}k{/Control}');
    const box = await screen.findByRole('combobox', { name: 'Search screens and actions' });
    expect(document.activeElement).toBe(box);
    await u.keyboard('relat');
    expect(within(screen.getByRole('listbox', { name: 'Results' })).getAllByRole('option')[0].textContent).toMatch(/Relationships/);
    await u.keyboard('{Enter}');
    await screen.findByRole('heading', { name: 'Relationships', level: 1 });
    expect(screen.queryByRole('combobox', { name: 'Search screens and actions' })).toBeNull();

    await u.keyboard('{Control>}k{/Control}');
    await screen.findByRole('combobox', { name: 'Search screens and actions' });
    await u.keyboard('{ArrowDown}{ArrowDown}');
    const opts = within(screen.getByRole('listbox', { name: 'Results' })).getAllByRole('option');
    expect(opts[2].getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('combobox', { name: 'Search screens and actions' }).getAttribute('aria-activedescendant')).toBe(opts[2].id);
    await u.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('combobox', { name: 'Search screens and actions' })).toBeNull());
  });

  it('Ctrl+L locks the app', async () => {
    const u = await unlocked();
    await u.keyboard('{Control>}l{/Control}');
    expect(await screen.findByRole('heading', { name: 'Unlock' })).toBeTruthy();
  });

  it('locks when Windows sleeps or is locked (Windows key + L)', async () => {
    const b = useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    (b.api as unknown as { _systemLock: () => void })._systemLock();
    expect(await screen.findByRole('heading', { name: 'Unlock' })).toBeTruthy();
  });

  it('Ctrl+= and Ctrl+- change text size between 100% and 200%', async () => {
    const u = await unlocked();
    for (let i = 0; i < 15; i++) await u.keyboard('{Control>}={/Control}');
    expect(document.documentElement.style.fontSize).toBe('200%');
    await u.keyboard('{Control>}-{/Control}');
    expect(document.documentElement.style.fontSize).toBe('190%');
    await u.keyboard('{Control>}0{/Control}');
    expect(document.documentElement.style.fontSize).toBe('100%');
  });

  it('Settings: the text-size slider is reachable by Tab and resizes the app', async () => {
    const u = await unlocked();
    await u.keyboard('{Control>}k{/Control}');
    await u.keyboard('settings{Enter}');
    const slider = await screen.findByRole('slider', { name: /Text size/ });
    await tabTo(u, slider);
    // jsdom does not move range inputs on arrow keys (a real window does), so set it as the browser would.
    (slider as HTMLInputElement).value = '150';
    slider.dispatchEvent(new Event('input', { bubbles: true }));
    expect(document.documentElement.style.fontSize).toBe('150%');
  });

  it('Settings: change PIN and export the change history by keyboard', async () => {
    const b = await (async () => {
      const be = useBackend('unlocked');
      be.state.pin = 'old-pin-123';
      return be;
    })();
    const u = user();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await u.keyboard('{Control>}k{/Control}');
    await u.keyboard('settings{Enter}');
    await screen.findByRole('heading', { name: 'Settings', level: 1 });

    await tabTo(u, screen.getByLabelText('Current PIN'));
    await u.keyboard('old-pin-123');
    await tabTo(u, screen.getByLabelText('New PIN'));
    await u.keyboard('new-pin-456');
    await tabTo(u, screen.getByLabelText('New PIN again'));
    await u.keyboard('new-pin-456{Enter}');
    expect(await screen.findByText(/PIN changed\. Use the new PIN/)).toBeTruthy();
    expect(b.state.pin).toBe('new-pin-456');

    await tabTo(u, screen.getByRole('button', { name: 'Export change history (CSV)' }));
    await u.keyboard('{Enter}');
    expect((await screen.findByText(/Exported \d+ rows?/)).textContent).toMatch(/adjuvandum-change-history-\d{4}-\d{2}-\d{2}\.csv/);
    expect(b.state.exports).toHaveLength(1);
  });

  it('Settings: make a new recovery key by keyboard', async () => {
    const b = useBackend('unlocked');
    const u = user();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await u.keyboard('{Control>}k{/Control}');
    await u.keyboard('new recovery{Enter}');
    await tabTo(u, await screen.findByRole('button', { name: 'Make a new recovery key' }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Enter your PIN to continue')));
    await u.keyboard('household-pin{Enter}');
    await tabTo(u, await screen.findByRole('checkbox', { name: /printed or written down/ }));
    await u.keyboard(' ');
    await tabTo(u, screen.getByRole('button', { name: 'Continue' }));
    await u.keyboard('{Enter}');
    const groups = b.state.pendingRecovery.split('-');
    for (const input of await screen.findAllByLabelText(/^Group \d$/)) {
      const n = Number(document.querySelector(`label[for="${input.id}"]`)!.textContent!.match(/\d/)![0]);
      await tabTo(u, input);
      await u.keyboard(groups[n - 1]);
    }
    await u.keyboard('{Enter}');
    expect(await screen.findByText(/New recovery key saved/, { selector: 'p' })).toBeTruthy();
    expect(b.state.recovery).toBe('ZZZZ-YYYY-XXXX-WWWW-VVVV-UUUU-TTTT-SSSS');
  });
});

describe('the sidebar follows the flow of data', () => {
  it('groups screens as Parameters, Assessment and Planning, with reference and action in the corner', async () => {
    useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const nav = screen.getByRole('navigation', { name: 'Sections' });
    const names = (group: string) => within(within(nav).getByRole('group', { name: group })).getAllByRole('button').map((b) => b.textContent!.trim());
    expect(names('Parameters')).toEqual(['Household', "Kids' corner", 'Medicines', 'Relationships', 'Village and Barter', 'Inventory', 'Shopping trip', 'Kits', 'Fuel & Heating', 'Locations']);
    expect(names('Assessment')).toEqual(['Readiness', 'Hunker-Down Test', 'Risk', 'Bug-Out Test', 'Network', 'Social Map', 'Reports']);
    expect(names('Planning')).toEqual(['Emergency Plans', 'Tasks', 'Skills', 'Goals', 'Giving']);
    // In order: Parameters, Assessment, Planning.
    expect(within(nav).getAllByRole('group').map((g) => g.getAttribute('aria-label')).slice(1, 4)).toEqual(['Parameters', 'Assessment', 'Planning']);
    expect(names('Reference and action')).toEqual(['Library', 'Calculator', 'Bug out', 'Where am I now', 'Declare emergency Ctrl+E']);
    // Declare emergency opens Emergency mode.
    await userEvent.setup().click(within(nav).getByRole('button', { name: /Declare emergency/ }));
    expect(await screen.findByRole('heading', { name: 'Emergency home', level: 1 })).toBeTruthy();
    expect(within(nav).getByRole('button', { name: /Emergency home/ })).toBeTruthy();
    (await import('../src/lib/stores/emergency.svelte')).emergency.open = false;
    delete document.documentElement.dataset.emergency;
  });
});
