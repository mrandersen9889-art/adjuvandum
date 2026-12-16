/**
 * Batch H screens: What depends on what (Readiness), triggers (Emergency Plans,
 * and beside the plan in Emergency mode), and the optional Cynefin choice on
 * reviews. The cascade rules and the reports are checked in src-tauri
 * (complexity/tests.rs); these check the screens, keyboard use and accessibility.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
});

async function boot() {
  const b = useBackend('unlocked');
  await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  return { u, b };
}

async function dependsOn() {
  const { u } = await boot();
  flushSync(() => go('readiness'));
  await screen.findByRole('heading', { name: 'Readiness', level: 1 });
  await u.click(screen.getByRole('button', { name: 'What depends on what' }));
  const list = await screen.findByRole('region', { name: 'What depends on what' });
  await within(list).findByRole('rowheader', { name: /Cell phones/ });
  return { u, list };
}

const details = (label: RegExp) => within(screen.getByRole('region', { name: 'If this fails' })).getByText(label).closest('details')!;

describe('What depends on what (Readiness)', () => {
  it('lists systems, follows a failure round by round, and a backup breaks the chain', async () => {
    const { u, list } = await dependsOn();
    const phones = within(list).getByRole('rowheader', { name: /Cell phones/ });
    expect(phones.closest('tr')!.textContent).toMatch(/Cell service, Phone charging/);
    expect(phones.textContent).toMatch(/VITAL/);
    await vi.waitFor(() => expect(details(/Grid power/).textContent).toMatch(/3 systems down, in 2 rounds, including vital ones/));
    expect(details(/Grid power/).textContent).toMatch(/Round 2:\s*Cell phones \(vital\) \(it needs Phone charging\)/);
    await expectNoA11yViolations('what depends on what');

    // Add a system that needs a person.
    await u.click(within(list).getByRole('button', { name: 'Add a system' }));
    const form = within(list).getByRole('form', { name: 'A new system' });
    expect(document.activeElement).toBe(within(form).getByLabelText('Name'));
    await u.keyboard('Sump pump watch');
    await u.click(within(form).getByRole('checkbox', { name: 'Jacob' }));
    await u.click(within(form).getByRole('button', { name: 'Save' }));
    expect(await within(list).findByRole('rowheader', { name: 'Sump pump watch' })).toBeTruthy();
    await vi.waitFor(() => expect(details(/^Jacob$/).textContent).toMatch(/1 system down/));

    // A backup with a note keeps phone charging running: the chain stops at round 1.
    await u.click(within(list).getByRole('button', { name: 'Edit Phone charging' }));
    const edit = within(list).getByRole('form', { name: 'Edit Phone charging' });
    await u.click(within(edit).getByRole('button', { name: 'Add a backup' }));
    await u.type(within(edit).getByLabelText('Note'), 'Hand-crank radio charger');
    await u.click(within(edit).getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(details(/Grid power/).textContent).toMatch(/1 system down.*1 kept running by a backup/));
    expect(screen.getByText(/Phone charging keeps running on Hand-crank radio charger/)).toBeTruthy();
  });

  it('asks for a name', async () => {
    const { u, list } = await dependsOn();
    await u.click(within(list).getByRole('button', { name: 'Add a system' }));
    await u.click(within(list).getByRole('button', { name: 'Save' }));
    expect((await within(list).findByRole('alert')).textContent).toMatch(/Name the system/);
  });
});

describe('Triggers and the kind of situation', () => {
  it('sets a trigger on Emergency Plans and shows it beside its plan in Emergency mode', async () => {
    const { u } = await boot();
    flushSync(() => go('plans'));
    await screen.findByRole('heading', { name: 'Emergency Plans', level: 1 });
    const card = await screen.findByRole('region', { name: 'Triggers: when to act before it hits' });
    await vi.waitFor(() => expect(within(card).getAllByText('LINE NOT SET')).toHaveLength(2));
    await u.click(within(card).getByRole('button', { name: 'Edit trigger: High wind' }));
    const form = within(card).getByRole('form', { name: 'Edit trigger: High wind' });
    expect(document.activeElement).toBe(within(form).getByLabelText('The line'));
    await u.keyboard('A tornado warning for our county');
    await u.type(within(form).getByLabelText('What we do before it hits'), 'Everyone to the basement');
    await u.selectOptions(within(form).getByLabelText('Plan it opens'), 'Tornado');
    await u.click(within(form).getByRole('button', { name: 'Save the trigger' }));
    await vi.waitFor(() => expect(within(card).getAllByText('LINE NOT SET')).toHaveLength(1));
    expect(within(card).getByText(/opens the Tornado plan/)).toBeTruthy();
    await expectNoA11yViolations('triggers');

    // The drill log asks, optionally, what kind of situation it was.
    await u.click(screen.getAllByRole('button', { name: /Log .* as practiced/ })[0]);
    const kind = screen.getByRole('group', { name: /What kind of situation was it\?/ });
    expect(within(kind).getAllByRole('radio')).toHaveLength(5);
    expect((within(kind).getByRole('radio', { name: 'Not sure, or skip' }) as HTMLInputElement).checked).toBe(true);
    expect(within(kind).getByText(/Act, sense, respond/)).toBeTruthy();

    // Emergency mode: the trigger stands beside the Tornado plan.
    flushSync(() => go('emergency'));
    await screen.findByRole('heading', { name: 'Emergency home', level: 1 });
    const plan = await screen.findByRole('region', { name: '[3] Plan' });
    await u.selectOptions(within(plan).getByLabelText('Plan'), 'Tornado');
    const tg = await within(plan).findByRole('list', { name: 'Triggers for this plan' });
    expect(tg.textContent).toMatch(/High wind: watch National Weather Service wind advisories and warnings; at A tornado warning for our county, Everyone to the basement/);
  });
});
