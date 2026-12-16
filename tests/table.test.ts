/**
 * The Table's own window (docs/features/exchange-table.md, §11 as revised in §12): the five
 * regions; locks greyed with the reason; a gift under the floor asks for a reason; requests;
 * propose with a head ticked (Ctrl+Enter); their proposal accepted; the closing number; handed
 * over; Seal and part; an altered message shown; keyboard only; the emergency text view; large
 * text stacks the regions. The protocol, ledgers, floor, locks and preview are tested in Rust.
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import TableWindow from '../src/lib/screens/TableWindow.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { FAKE_PEER_WORDS } from './communityFake';
import { setTextScale } from '../src/lib/stores/prefs.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

type TableTest = {
  _tableSeat: () => void;
  _tableTheirPut: (i: { what: string; kind?: string; requested?: boolean }) => void;
  _tableTheirPropose: () => void;
  _tableTheirDivide: (what: string, shares: [string, string], dividerHolds: boolean) => void;
  _tableTheirAccept: () => void;
  _tableRefused: () => void;
  _tableClosed: () => boolean;
  _tableCalls: () => string[];
  announceEmergencyMode: (on: boolean) => Promise<void>;
};

async function seated() {
  const b = useBackend('unlocked');
  const john = await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
  const mary = await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
  await b.api.communityCreate('Smith, Elm St.', null);
  const p = await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
  await b.api.tableOpen(p.id);
  const t = b.api as never as TableTest;
  const u = userEvent.setup();
  render(TableWindow);
  expect(await screen.findByText(/Looking for Jones, Oak Ave\./)).toBeTruthy();
  t._tableSeat();
  await screen.findByRole('button', { name: /Ask for 1 cord Firewood/ });
  return { b, t, u, john, mary };
}

beforeEach(() => setTextScale(100));
afterEach(() => setTextScale(100));

describe('The Table', () => {
  it('shows the five regions: what they have, their card, what we have, and both sides of the table', async () => {
    await seated();
    for (const h of ['They have', 'You have', 'They offer', 'You offer']) expect(screen.getByRole('heading', { name: h })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Jones, Oak Ave.', level: 1 })).toBeTruthy();
    expect(screen.getByText('● VERIFIED')).toBeTruthy();
    // Which way the computers are joined (for the Bluetooth test, 2026-12-01).
    expect(screen.getByText('Connected by Bluetooth')).toBeTruthy();
    expect(screen.getByText('Draft')).toBeTruthy();
    // Their needs, marked with ▲; their shared offers and skills.
    expect(screen.getAllByText(/▲ Water/).length).toBeGreaterThan(0);
    expect(screen.getByRole('button', { name: 'Ask for Firewood' })).toBeTruthy();
    // Ours: the cue, the reserve, and a lock with its reason.
    const beans = screen.getByRole('button', { name: /^Beans, 10 can, OK, reserve/ });
    expect(within(beans).getByText('RESERVE')).toBeTruthy();
    const rx = screen.getByRole('button', { name: /Lisinopril.*locked: Prescription items cannot be exchanged\./ }) as HTMLButtonElement;
    expect(rx.disabled).toBe(true);
    expect(screen.getByText('Prescription items cannot be exchanged.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Lend Extension ladder' })).toBeTruthy();
    await expectNoA11yViolations('table: seated');
  });

  it('a gift under the floor asks why, and the reason goes with it; the impact preview follows', async () => {
    const { t, u } = await seated();
    await u.click(screen.getByRole('button', { name: /^Beans, 10 can/ }));
    expect(screen.getByRole('heading', { name: 'Put on the table' })).toBeTruthy();
    await u.clear(screen.getByLabelText(/How many/));
    await u.type(screen.getByLabelText(/How many/), '4');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    expect((await screen.findAllByText(/takes the household below its 3-month supply/)).length).toBeGreaterThan(0);
    const why = screen.getByLabelText(/Why give it anyway\?/);
    expect(document.activeElement).toBe(why);
    await u.type(why, 'Their pantry flooded');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    const mine = await screen.findByRole('region', { name: 'You offer' });
    expect(await within(mine).findByText(/4 can Beans/)).toBeTruthy();
    expect(t._tableCalls()).toContain('reason:Their pantry flooded');
    // Before and after, with the status cue.
    expect(await screen.findByText(/day 21 → day 18/)).toBeTruthy();
    expect(within(screen.getByLabelText('Impact preview')).getByText('LOW')).toBeTruthy();
  });

  it('a loan needs a date due back; a request shows REQUESTED until they say yes', async () => {
    const { u } = await seated();
    await u.click(screen.getByRole('button', { name: 'Lend Extension ladder' }));
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    // The browser asks for the date first (required); with it, the loan goes down.
    await u.type(screen.getByLabelText('Due back'), '2026-12-13');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    expect(await within(screen.getByRole('region', { name: 'You offer' })).findByText(/back by 2026-12-13/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: /Ask for 1 cord Firewood/ }));
    expect(screen.getByRole('heading', { name: 'Ask them for' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Ask for it' }));
    const theirs = screen.getByRole('region', { name: 'They offer' });
    expect(await within(theirs).findByText('REQUESTED')).toBeTruthy();
  });

  it('propose needs a head ticked (Ctrl+Enter); their counter and proposal; accept shows the same number; handed over; Seal and part', async () => {
    const { t, u } = await seated();
    await u.click(screen.getByRole('button', { name: 'Lend Extension ladder' }));
    await u.type(screen.getByLabelText('Due back'), '2026-12-13');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    await within(screen.getByRole('region', { name: 'You offer' })).findByText(/Extension ladder/);
    await u.keyboard('{Control>}{Enter}{/Control}');
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/Tick your name first/));
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('John agrees'));
    await u.keyboard('{Control>}{Enter}{/Control}');
    expect(await screen.findByText('Proposed by you')).toBeTruthy();
    // They change something: the proposal is withdrawn.
    t._tableTheirPut({ what: 'Help split firewood', kind: 'service' });
    expect(await screen.findByText('Countered')).toBeTruthy();
    const theirs = screen.getByRole('region', { name: 'They offer' });
    await u.click(within(theirs).getByRole('button', { name: 'Yes' }));
    expect(await within(theirs).findByText('YES')).toBeTruthy();
    // They propose; we accept.
    t._tableTheirPropose();
    expect(await screen.findByText('Proposed by them')).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Accept' }));
    expect(await screen.findByLabelText('Agreed. The closing number is 482 913')).toBeTruthy();
    expect(screen.getByText('Agreed')).toBeTruthy();
    await expectNoA11yViolations('table: agreed');
    // Seal and part (author, 2026-11-30): one step, and the terms are shown first.
    expect(within(screen.getByRole('region', { name: 'You offer' })).queryByRole('button', { name: 'Handed over' })).toBeNull();
    await u.click(screen.getByRole('button', { name: 'Seal and part' }));
    const seal = await screen.findByRole('dialog', { name: 'Seal and part with Jones, Oak Ave.' });
    const now = within(seal).getByRole('region', { name: 'Handed over today' });
    expect(now.textContent).toMatch(/You give, and it leaves your inventory now:.*1 Extension ladder/);
    const later = within(seal).getByRole('region', { name: 'Owed later: the terms of this arrangement' });
    expect(later.textContent).toMatch(/Lent by you: 1 Extension ladder, comes back to you by 2026-12-13/);
    expect(later.textContent).toMatch(/They owe: Help split firewood, date to agree/);
    await expectNoA11yViolations('table: seal and part');
    // "Not yet" goes back to the table; then seal for real.
    await u.click(within(seal).getByRole('button', { name: 'Not yet' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(t._tableClosed()).toBe(false);
    await u.click(screen.getByRole('button', { name: 'Seal and part' }));
    await u.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Seal and part' }));
    expect(t._tableCalls()).toContain('seal:true');
    expect(t._tableClosed()).toBe(true);
    expect(t._tableCalls()).toContain('leave');
  });

  it('their proposal arriving shows the names to tick and Accept at once, even with a lay-down form open (hand-test 2026-11-29, step 5)', async () => {
    const { b, t, u } = await seated();
    const calls = vi.spyOn(b.api, 'community');
    // We are half-way through laying something down when their proposal comes in.
    await u.click(screen.getByRole('button', { name: 'Lend Extension ladder' }));
    expect(screen.getByRole('button', { name: 'Put it on the table' })).toBeTruthy();
    t._tableTheirPropose();
    expect(await screen.findByText('Proposed by them')).toBeTruthy();
    // Without doing anything: the box with both names, and Accept.
    const box = await screen.findByRole('group', { name: 'We both agree' });
    expect(within(box).getByLabelText('John agrees')).toBeTruthy();
    expect(within(box).getByLabelText('Mary agrees')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Accept' })).toBeTruthy();
    // Who may decide is read again when the proposal arrives, not only when the window opened.
    expect(calls).toHaveBeenCalled();
    // Accept without ticking says so; ticking one head is enough for this table.
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(screen.getByRole('button', { name: 'Accept' }));
    expect(await screen.findByLabelText(/^Agreed\. The closing number is/)).toBeTruthy();
  });

  it('a line can be changed before agreeing, and an agreed table reopened before sealing (hand-test 2026-11-30)', async () => {
    const { t, u } = await seated();
    await u.click(screen.getByRole('button', { name: 'Lend Extension ladder' }));
    await u.type(screen.getByLabelText('Due back'), '2026-12-13');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    const yours = screen.getByRole('region', { name: 'You offer' });
    await within(yours).findByText(/Extension ladder/);
    // Meant to say something else: Change opens the same line, filled in.
    await u.click(within(yours).getByRole('button', { name: 'Change Extension ladder' }));
    expect(screen.getByRole('heading', { name: 'Change Extension ladder' })).toBeTruthy();
    expect((screen.getByLabelText('Due back') as HTMLInputElement).value).toBe('2026-12-13');
    await u.clear(screen.getByLabelText('Due back'));
    await u.type(screen.getByLabelText('Due back'), '2026-12-20');
    await u.click(screen.getByRole('button', { name: 'Save the change' }));
    expect(await within(yours).findByText(/back by 2026-12-20/)).toBeTruthy();
    expect(within(yours).getAllByRole('button', { name: /Change/ })).toHaveLength(1);
    // Agreed, then reopened before sealing: the table is open again.
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('John agrees'));
    await u.keyboard('{Control>}{Enter}{/Control}');
    t._tableTheirAccept();
    expect(await screen.findByLabelText(/^Agreed\. The closing number is/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Reopen to change something…' }));
    await u.type(screen.getByLabelText(/What needs changing/), 'the date');
    await u.click(screen.getByRole('button', { name: 'Reopen the table' }));
    expect(await screen.findByText('Countered')).toBeTruthy();
    expect(within(yours).getByRole('button', { name: 'Change Extension ladder' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Take back everything we offer' })).toHaveProperty('disabled', false);
    await expectNoA11yViolations('table: reopened');
  });

  it('shows the actions that fit the moment, the rest under More; the prepared list goes down in one press (author, 2026-11-30)', async () => {
    const { t, u } = await seated();
    const actions = () => within(screen.getByRole('list', { name: 'Actions' })).getAllByRole('button').map((b) => b.textContent);
    expect(actions()).toEqual(['Propose this exchange (Ctrl+Enter)', 'Leave without sealing']);
    expect(screen.getByText('Put something on the table, or ask for something of theirs.')).toBeTruthy();
    // The whole prepared list at once; each line is then marked as on the table.
    const have = screen.getByRole('region', { name: 'You have' });
    await u.click(within(have).getByRole('button', { name: 'Lay down the whole list (3)' }));
    expect(await screen.findByText(/3 things from your list laid down/)).toBeTruthy();
    expect(within(have).getByRole('button', { name: /Two dozen eggs ON THE TABLE/ })).toHaveProperty('disabled', true);
    expect(within(have).queryByRole('button', { name: /Lay down the whole list/ })).toBeNull();
    // Teaching goes down as a skill, not goods (hand-test 2026-11-30).
    expect(within(screen.getByRole('region', { name: 'You offer' })).getByRole('button', { name: (n) => n.startsWith('Skills (teaching): Teach canning') })).toBeTruthy();
    // With something down, the rarer choices wait under More.
    expect(actions()).toEqual(['Propose this exchange (Ctrl+Enter)']);
    await u.click(screen.getByText('More'));
    expect(within(screen.getByRole('list', { name: 'More actions' })).getAllByRole('button').map((b) => b.textContent)).toEqual([
      'Ask what they need for this', 'Make it a gift', 'Save as draft', 'Leave without sealing',
    ]);
    // Proposed by us: only withdrawing it is offered.
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('John agrees'));
    await u.keyboard('{Control>}{Enter}{/Control}');
    expect(await screen.findByText('Waiting for Jones, Oak Ave. to accept.')).toBeTruthy();
    expect(actions()).toEqual(['Withdraw my proposal']);
    // Theirs: Accept, Counter, Decline.
    t._tableTheirPropose();
    expect(await screen.findByText('They proposed. Tick your name, then Accept, Counter or Decline.')).toBeTruthy();
    expect(actions()).toEqual(['Accept', 'Counter', 'Decline']);
    await expectNoA11yViolations('table: actions by the moment');
  });

  it('a lesson typed under Goods becomes a skill, chosen from ours, with who will teach (hand-test 2026-11-30)', async () => {
    const { u } = await seated();
    await u.click(screen.getByRole('button', { name: 'Offer work…' }));
    await u.selectOptions(screen.getByLabelText('Kind'), 'good');
    await u.type(screen.getByLabelText('What'), 'Teach canning');
    expect(await screen.findByLabelText('Skill to teach')).toBeTruthy();
    expect((screen.getByLabelText('Kind') as HTMLSelectElement).value).toBe('skill');
    await u.selectOptions(screen.getByLabelText('Skill to teach'), 'Teach canning');
    await u.selectOptions(screen.getByLabelText(/Who will teach/), 'Mary');
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    const yours = screen.getByRole('region', { name: 'You offer' });
    expect(await within(yours).findByText('Taught by Mary.')).toBeTruthy();
    expect(within(yours).getByRole('button', { name: (n) => n.startsWith('Skills (teaching): Teach canning') })).toBeTruthy();
  });

  it('by keyboard alone: arrows move within a panel, Enter lays it down, Delete takes it back', async () => {
    const { u } = await seated();
    const first = screen.getByRole('button', { name: /^Two dozen eggs|24 each Two dozen eggs/ });
    first.focus();
    await u.keyboard('{ArrowDown}');
    expect(document.activeElement?.textContent).toMatch(/Help with the roof/);
    await u.keyboard('{ArrowDown}{ArrowDown}');
    expect(document.activeElement?.textContent).toMatch(/Beans/);
    await u.keyboard('{ArrowUp}{ArrowUp}{ArrowUp}{Enter}');
    // The form opens with the button ready: Enter again puts it down.
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Put it on the table' }));
    await u.keyboard('{Enter}');
    const line = await within(screen.getByRole('region', { name: 'You offer' })).findByRole('button', { name: /Two dozen eggs\. Delete to take it back\./ });
    line.focus();
    await u.keyboard('{Delete}');
    expect(await within(screen.getByRole('region', { name: 'You offer' })).findByText('Nothing yet.')).toBeTruthy();
  });

  it('cut and choose: we divide a shared lot for them; they divide one and we choose, and it becomes a line (author, 2026-12-01)', async () => {
    const { t, u } = await seated();
    const region = screen.getByRole('region', { name: 'Something we share: cut and choose' });
    await u.click(within(region).getByRole('button', { name: 'Divide something we share…' }));
    expect(document.activeElement).toBe(screen.getByLabelText('What you share'));
    await u.type(screen.getByLabelText('What you share'), 'the cord of oak');
    await u.type(screen.getByLabelText('Share 1'), 'the split half');
    await u.type(screen.getByLabelText('Share 2'), 'the rounds');
    await u.click(screen.getByLabelText(/They do/));
    await u.click(screen.getByRole('button', { name: 'Divide for them to choose' }));
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/Tick your name first/));
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('John agrees'));
    await u.click(screen.getByRole('button', { name: 'Divide for them to choose' }));
    expect(await within(region).findByText(/Waiting for Jones, Oak Ave\. to choose/)).toBeTruthy();
    // We withdraw it.
    await u.click(within(region).getByRole('button', { name: 'Withdraw the division' }));
    expect(await within(region).findByText(/one household divides, the other chooses/)).toBeTruthy();

    // They divide the buck they have hanging; we choose first.
    t._tableTheirDivide('the buck we took together', ['the hindquarters', 'the forequarters and backstrap'], true);
    await within(region).findByText(/You choose first/);
    // Proposing before the choice is refused.
    await u.keyboard('{Control>}{Enter}{/Control}');
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/no share is chosen yet/));
    await u.click(within(region).getByRole('button', { name: 'Take share 1: the hindquarters' }));
    expect(await within(region).findByText(/John chose share 1/)).toBeTruthy();
    // It is a line they give us, already a yes, with the note; not changed, only withdrawn.
    const theirs = screen.getByRole('region', { name: 'They offer' });
    expect(within(theirs).getByText(/Cut and choose: Tom divided the buck we took together, and John chose\./)).toBeTruthy();
    expect(within(theirs).getByRole('button', { name: /Withdraw the division/ })).toBeTruthy();
    expect(within(theirs).queryByRole('button', { name: 'Yes' })).toBeNull();
    await expectNoA11yViolations('table: cut and choose');
  });

  it('seats: several households at one table; "They have" shows whose; a drop-down chooses whose when two have it; Who goes? (author, 2026-12-01)', async () => {
    const b = useBackend('unlocked');
    const john = await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
    const mary = await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
    await b.api.communityCreate('Smith, Elm St.', null);
    const p = await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await b.api.tableOpen(p.id);
    const t = b.api as never as TableTest & { _tableSeveral: () => void; _tableTheirGoes: (e: string) => void };
    t._tableSeveral();
    const u = userEvent.setup();
    render(TableWindow);
    t._tableSeat();
    const strip = await screen.findByRole('navigation', { name: 'Households at the table' });
    expect(within(strip).getByRole('button', { name: /Jones, Oak Ave\./ }).getAttribute('aria-pressed')).toBe('true');
    expect(within(strip).getByRole('button', { name: /Brown, Pine Rd\./ })).toBeTruthy();
    expect((within(strip).getByRole('button', { name: /White, Ash Ln\..*not here yet/ }) as HTMLButtonElement).disabled).toBe(true);
    // Everyone's offers, with whose: firewood from both Jones and Brown, so choose whose to ask.
    const has = screen.getByRole('region', { name: 'They have' });
    await within(has).findByText('Seed potatoes');
    const fire = within(has).getByText(/Firewood/).closest('li')!;
    await u.selectOptions(within(fire).getByLabelText('From'), 'p-brown');
    await u.click(within(fire).getByRole('button', { name: /Ask the chosen household for/ }));
    expect(t._tableCalls()).toContain('focus:p-brown');
    expect(await screen.findByRole('heading', { name: 'Ask them for' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Brown, Pine Rd.', level: 1 })).toBeTruthy();
    // Who goes?: nobody yet; we will go; then another household says it will go on another errand.
    const go = screen.getByRole('region', { name: 'Who goes?' });
    const outage = within(go).getByText(/Report the outage/).closest('li')!;
    expect(outage.textContent).toMatch(/no one yet/);
    await u.click(within(outage).getByRole('button', { name: "We'll go" }));
    expect(t._tableCalls()).toContain('goes:Report the outage (power, water or gas) to the utility:true');
    await vi.waitFor(() => expect(within(go).getByText(/Report the outage/).closest('li')!.textContent).toMatch(/You will go\./));
    t._tableTheirGoes('Go to the fire station or shelter for news');
    await vi.waitFor(() => expect(within(go).getByText(/fire station/).closest('li')!.textContent).toMatch(/Brown, Pine Rd\. will go\./));
    await expectNoA11yViolations('table: seats');
  });

  it('an altered message is shown as refused', async () => {
    const { t } = await seated();
    t._tableRefused();
    expect((await screen.findAllByText(/was altered or not really from them\. It was refused\./)).length).toBeGreaterThan(0);
  });

  it('in emergency mode it is a text screen with numbered actions', async () => {
    const { t, u } = await seated();
    await t.announceEmergencyMode(true);
    expect(await screen.findByRole('main', { name: 'The Table with Jones, Oak Ave., text view' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Actions' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '1. Propose this exchange' })).toBeTruthy();
    expect(document.documentElement.dataset.emergency).toBe('on');
    await u.click(screen.getByRole('button', { name: /bring: 24 each Two dozen eggs/ }));
    await u.click(screen.getByRole('button', { name: 'Put it on the table' }));
    await screen.findByText(/Goods: 24 each Two dozen eggs/);
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('Mary agrees'));
    screen.getByRole('heading', { name: 'Actions' }).focus();
    await u.keyboard('1');
    expect(await screen.findByText(/Proposed by you/)).toBeTruthy();
    await expectNoA11yViolations('table: emergency');
    await t.announceEmergencyMode(false);
    expect(await screen.findByRole('main', { name: 'The Table with Jones, Oak Ave.' })).toBeTruthy();
  });

  it('at large text sizes the regions stack in one column', async () => {
    await seated();
    expect(screen.getByRole('main').classList.contains('stack')).toBe(false);
    setTextScale(175);
    await vi.waitFor(() => expect(screen.getByRole('main').classList.contains('stack')).toBe(true));
  });
});

describe('Exchanges at the Table (Village › Records › Exchanges)', () => {
  it('the receipt, and what is still owed: ours marked done here; theirs waits in Just received; cancel needs a reason', async () => {
    const { b } = await seated();
    const t = b.api as never as { _exchangeRecord: () => void; _tableCalls: () => string[] };
    t._exchangeRecord();
    document.body.innerHTML = '';
    const u = userEvent.setup();
    const { default: ExchangeRecords } = await import('../src/lib/components/ExchangeRecords.svelte');
    render(ExchangeRecords);
    const rec = await screen.findByRole('article', { name: /Jones, Oak Ave., 2026-11-29 482 913 Agreed/ });
    expect(within(rec).getByText(/We give: Help split firewood, on 2026-12-02/)).toBeTruthy();
    // Still owed, at the top: our work, with Done.
    const owed = screen.getByRole('region', { name: 'Still owed' });
    expect(within(owed).getByText(/You owe Jones, Oak Ave.: Help split firewood, on 2026-12-02/)).toBeTruthy();
    // Theirs came and is not put away yet: it waits in Inventory › Just received.
    expect(within(rec).getByText('waiting in Inventory › Just received')).toBeTruthy();
    expect(within(rec).getByRole('button', { name: 'Put it away' })).toBeTruthy();
    expect(within(rec).queryByRole('button', { name: 'Add to our inventory?' })).toBeNull();
    // Cancelling needs a reason.
    await u.click(within(await screen.findByRole('article')).getByRole('button', { name: 'Cancel this exchange…' }));
    await u.click(screen.getByRole('button', { name: 'Cancel the exchange' }));
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/Say why it is cancelled/));
    await u.click(screen.getByRole('button', { name: 'Never mind' }));
    // Our work done after parting: completed, and nothing is owed.
    await u.click(within(screen.getByRole('region', { name: 'Still owed' })).getByRole('button', { name: 'Done' }));
    expect(await screen.findByRole('article', { name: /Completed/ })).toBeTruthy();
    expect(screen.getByLabelText(/After-action note/)).toBeTruthy();
    expect(screen.getByText('Nothing: everything agreed has been handed over.')).toBeTruthy();
    await expectNoA11yViolations('exchanges');
  });
});

describe('Inventory › Just received (author, 2026-11-30)', () => {
  it('goods from the Table wait with a banner until each is checked and put away', async () => {
    const b = useBackend('unlocked');
    const t = b.api as never as { _received: (r: { what: string; quantity?: number; details?: string }) => void; _tableCalls: () => string[] };
    const pantry = await b.api.createLocation(null, 'Pantry', 'place');
    t._received({ what: 'Honey', quantity: 2, details: 'Raw, from our hives; good for a year.' });
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    // Inside the page's main landmark, as in the app.
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    const banner = await screen.findByText(/1 thing from the Table waits to be put away/);
    expect(banner).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Put them away' }));
    const card = await screen.findByRole('article', { name: /Honey from Jones, Oak Ave\./ });
    expect(within(card).getByText(/good for a year/)).toBeTruthy();
    // Category and place are asked for; "Just received" is not a place to choose.
    expect(within(card).queryByRole('option', { name: /Just received/ })).toBeNull();
    await u.clear(within(card).getByLabelText('Name'));
    await u.type(within(card).getByLabelText('Name'), 'Wildflower honey');
    await u.selectOptions(within(card).getByLabelText('Category'), within(card).getAllByRole('option')[1]);
    await u.selectOptions(within(card).getByLabelText('Where we keep it'), pantry);
    await u.click(within(card).getByRole('button', { name: 'Put away' }));
    expect(await screen.findByText('Everything is put away.')).toBeTruthy();
    expect(t._tableCalls()).toContain(`put:Wildflower honey:${pantry}`);
    await expectNoA11yViolations('inventory: just received');
  });
});
