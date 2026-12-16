/**
 * Phase 7 screens: Emergency Plans and Emergency mode. Done when Emergency
 * mode switches in one keystroke and back, is dark only, shows the plan,
 * contacts and rations, and the household confirms a suggested ration level.
 * The arithmetic (rations, escalation, drill dates) is checked in
 * src-tauri emergency/tests.rs; here: the screens, by keyboard, with Narrator
 * labels and an accessibility scan.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';
import { prefs, applyPrefs } from '../src/lib/stores/prefs.svelte';
import { stamp } from '../src/lib/api';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
});

async function start(where: 'plans' | 'dashboard' = 'plans') {
  const b = useBackend('unlocked');
  const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
  const kaia = await b.api.savePerson(null, { name: 'Kaia', sex: 'female' } as never);
  const felix = await b.api.savePerson(null, { name: 'Felix', sex: 'male' } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  if (where === 'plans') {
    flushSync(() => go('plans'));
    await screen.findByRole('heading', { name: 'Emergency Plans', level: 1 });
    await screen.findByRole('heading', { name: 'Tornado', level: 3 });
  }
  return { u, b, jacob, kaia, felix };
}

describe('Emergency Plans', () => {
  it('starts from the Ready.gov plans and fills in places, roles, contacts, pickup, shutoffs and drills', { timeout: 20_000 }, async () => {
    const { u, b } = await start();
    await b.api.saveContact(null, { name: 'Aunt Mae', circleId: 'c2', consent: true });
    await b.api.saveContact(null, { name: 'Ned', circleId: 'c3', consent: true });
    flushSync(() => go('dashboard'));
    flushSync(() => go('plans'));
    await screen.findByRole('heading', { name: 'Tornado', level: 3 });
    const plans = screen.getByRole('region', { name: 'Plans by event' });
    for (const t of ['Tornado', 'Home fire', 'Evacuation', 'Shelter in place']) expect(within(plans).getByRole('heading', { name: t, level: 3 })).toBeTruthy();
    expect(within(plans).getAllByText('NOT SET').length).toBeGreaterThan(0);
    // Each plan has two phases: when it hits, and afterward.
    expect(within(plans).getAllByRole('heading', { name: 'When it hits', level: 4 })).toHaveLength(6);
    // Plans that leave home link to Kits and Bug out; staying-home plans do not (flowchart gap, 2026-12-15).
    const card = (t: string) => within(within(plans).getByRole('heading', { name: t, level: 3 }).closest('li')!);
    for (const t of ['Home fire', 'Evacuation']) expect(card(t).getByRole('button', { name: 'Bug out ›' })).toBeTruthy();
    for (const t of ['Tornado', 'Shelter in place']) expect(card(t).queryByRole('button', { name: 'Kits ›' })).toBeNull();
    expect(within(plans).getAllByRole('heading', { name: 'Afterward', level: 4 })).toHaveLength(6);
    await expectNoA11yViolations('emergency plans');
    expectAllControlsFocusable();

    // Name the tornado shelter spot.
    await u.click(within(plans).getByRole('button', { name: 'Edit the Tornado plan' }));
    const form = screen.getByRole('form', { name: 'Edit the Tornado plan' });
    await u.type(within(form).getByLabelText('Shelter spot'), 'Basement, under the stairs');
    await u.click(within(form).getByRole('button', { name: 'Save the plan' }));
    expect(await within(plans).findByText('Basement, under the stairs')).toBeTruthy();

    // A role for every plan.
    const roles = screen.getByRole('region', { name: 'Who does what' });
    await u.selectOptions(within(roles).getByLabelText('Person'), 'Kaia');
    await u.selectOptions(within(roles).getByLabelText('Duty'), 'Gets the children');
    await u.type(within(roles).getByLabelText('Detail'), 'Felix’s blanket too');
    await u.click(within(roles).getByRole('button', { name: 'Add the role' }));
    expect(await within(roles).findByRole('cell', { name: 'Every plan' })).toBeTruthy();

    // The household has its own order: heads first, then oldest to youngest (batch A).
    const comms = screen.getByRole('form', { name: 'Communications plan' });
    const house = within(comms).getByRole('group', { name: 'The household, in calling order' });
    expect(within(house).getAllByRole('listitem').map((li) => li.textContent?.match(/[A-Za-z]+/)?.[0])).toEqual(['Jacob', 'Kaia', 'Felix']);
    await u.click(within(house).getByRole('button', { name: 'Move Kaia up the household order' }));
    await u.click(within(house).getByRole('button', { name: 'Save the household order' }));
    await screen.findAllByText('Saved the household calling order.');
    expect(within(house).getByRole('button', { name: 'Back to the default order' })).toBeTruthy();
    // The outside calling order and out-of-town contact list only people outside the household.
    expect(within(within(comms).getByLabelText('Out-of-town contact')).queryByRole('option', { name: 'Jacob' })).toBeNull();
    await u.selectOptions(within(comms).getByLabelText('Out-of-town contact'), 'Aunt Mae (Extended family)');
    for (const who of ['Ned (Neighbors)', 'Aunt Mae (Extended family)']) {
      await u.selectOptions(within(comms).getByLabelText('Add to the list'), who);
      await u.click(within(comms).getByRole('button', { name: 'Add' }));
    }
    await u.click(within(comms).getByRole('button', { name: 'Move Aunt Mae (Extended family) up' }));
    await u.click(within(comms).getByRole('button', { name: 'Save the communications plan' }));
    await screen.findAllByText('Saved the communications plan.');
    const order = within(within(comms).getByRole('group', { name: /Calling order: people outside/ })).getByRole('list');
    expect(within(order).getAllByRole('listitem').map((li) => li.textContent?.match(/[A-Za-z]+/)?.[0])).toEqual(['Aunt', 'Ned']);

    // Child pickup with who may pick up.
    const pick = screen.getByRole('region', { name: 'Child pickup' });
    await u.selectOptions(within(pick).getByLabelText('Child'), 'Felix');
    await u.type(within(pick).getByLabelText('School, daycare or center'), 'Therapy center');
    await u.click(within(pick).getByRole('checkbox', { name: 'Kaia' }));
    await u.click(within(pick).getByRole('button', { name: 'Add the arrangement' }));
    expect(await within(pick).findByText(/May pick up: Kaia/)).toBeTruthy();

    // A gas shutoff.
    const shut = screen.getByRole('region', { name: 'Utility shutoffs' });
    await u.type(within(shut).getByLabelText('Exactly where'), 'East wall');
    await u.click(within(shut).getByRole('button', { name: 'Add the shutoff' }));
    expect(await within(shut).findByText('Gas shutoff')).toBeTruthy();

    // Log a drill: the time is kept, shown as YYYY-MM-DD, HH:MM:SS.
    const drills = screen.getByRole('region', { name: 'Drills and practice stressors' });
    await u.click(within(drills).getByRole('button', { name: 'Log Home fire drill as practiced' }));
    await u.type(within(drills).getByLabelText('Time taken (minutes)'), '3.5');
    await u.type(within(drills).getByLabelText('What went wrong'), 'Window screen stuck');
    await u.click(within(drills).getByRole('button', { name: 'Save the log' }));
    expect(await within(drills).findByRole('cell', { name: stamp('2026-11-20T15:04:05Z') })).toBeTruthy();
    expect(within(drills).getByText(/next 2027-05-21/)).toBeTruthy();
    // Sources at the bottom.
    expect(screen.getByRole('region', { name: 'Sources' }).textContent).toMatch(/ready\.gov\/home-fires/);
    await expectNoA11yViolations('emergency plans, filled in');
  });
});

describe('Emergency mode', () => {
  it('switches in one keystroke and back, dark only, and the household confirms reduced rations', async () => {
    prefs.theme = 'light';
    applyPrefs();
    expect(document.documentElement.dataset.theme).toBe('light');
    const { u } = await start('dashboard');

    await u.keyboard('{Control>}e{/Control}');
    const term = await screen.findByRole('region', { name: 'Emergency home' });
    expect(screen.getByRole('heading', { name: 'Emergency home', level: 1 })).toBeTruthy();
    // Dark only, whatever the everyday theme.
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(document.documentElement.dataset.emergency).toBe('on');
    expect(within(term).getByText(/NO EMERGENCY DECLARED/)).toBeTruthy();
    // The whole app stays usable: the sidebar, and a banner over every screen.
    expect(screen.getByRole('navigation', { name: 'Sections' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Emergency mode is on' })).toBeTruthy();
    await expectNoA11yViolations('emergency mode, idle');

    // Declare a power outage.
    await u.selectOptions(within(term).getByLabelText('Event'), 'Extended power outage');
    await u.selectOptions(within(term).getByLabelText('Expected length'), '2 weeks');
    await u.click(within(term).getByRole('button', { name: 'Declare' }));
    expect(await within(term).findByText(/EXTENDED POWER OUTAGE · DAY 1 OF 14/)).toBeTruthy();
    // Warnings raised to critical.
    expect(within(term).getByText(/Water below target/)).toBeTruthy();
    // Rations: a suggestion, confirmed by the household, never applied by itself.
    const rations = within(term).getByRole('region', { name: /Rations: NORMAL/ });
    expect(within(rations).getByText(/Suggested: reduced rations \(2\/3\)/)).toBeTruthy();
    expect(within(rations).getByText(/Water is never rationed/)).toBeTruthy();
    await u.click(within(rations).getByRole('button', { name: 'Confirm reduced rations' }));
    expect(await within(term).findByRole('region', { name: /Rations: REDUCED \(2\/3\)/ })).toBeTruthy();
    // The plan for the event, and its checklist.
    const plan = within(term).getByRole('region', { name: '[3] Plan' });
    await u.click(within(plan).getAllByRole('checkbox')[0]);
    expect((within(plan).getAllByRole('checkbox')[0] as HTMLInputElement).checked).toBe(true);
    await expectNoA11yViolations('emergency mode, declared');
    expectAllControlsFocusable();

    // Respond: Inventory opens inside Emergency mode, still dark, still under the banner.
    await u.click(within(term).getByRole('button', { name: 'Inventory' }));
    expect(await screen.findByRole('heading', { name: 'Inventory', level: 1 })).toBeTruthy();
    const banner = screen.getByRole('region', { name: 'Emergency mode is on' });
    expect(banner.textContent).toMatch(/Extended power outage · aftermath/);
    expect(document.documentElement.dataset.emergency).toBe('on');
    await u.click(within(banner).getByRole('button', { name: 'Emergency home' }));
    expect(await screen.findByRole('heading', { name: 'Emergency home', level: 1 })).toBeTruthy();

    // Back in one keystroke, to where you were; the everyday theme returns.
    await u.keyboard('{Control>}e{/Control}');
    expect(await screen.findByRole('heading', { name: 'Dashboard', level: 1 })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Emergency mode is on' })).toBeNull();
    expect(document.documentElement.dataset.emergency).toBeUndefined();
    expect(document.documentElement.dataset.theme).toBe('light');
    prefs.theme = 'system';
    applyPrefs();
  });

  it('opens in Emergency mode while an emergency is in progress, and ends with a review', async () => {
    const b = useBackend('unlocked');
    await b.api.startEmergency('tornado', 'likely');
    const u = userEvent.setup();
    render(App);
    const term = await screen.findByRole('region', { name: 'Emergency home' });
    // A tornado hits first: minutes, with the plan's "When it hits" steps up front and no day count yet.
    expect(await within(term).findByText(/TORNADO · HAPPENING NOW/)).toBeTruthy();
    expect(within(term).getByText(/Under 10 minutes/)).toBeTruthy();
    // The tornado plan is the one shown for a tornado.
    await waitFor(() => expect((within(term).getByLabelText('Plan') as HTMLSelectElement).selectedOptions[0].textContent).toBe('Tornado'));
    const plan = within(term).getByRole('region', { name: '[3] Plan' });
    expect(within(plan).getByRole('heading', { name: 'When it hits' })).toBeTruthy();
    expect(within(plan).queryByRole('heading', { name: 'Afterward' })).toBeNull();
    expect(within(plan).getByText(/Go at once to the shelter spot/)).toBeTruthy();
    await expectNoA11yViolations('emergency mode, tornado hitting');
    // It has passed: the aftermath begins, day 1 of 7, with the Afterward steps.
    await u.click(within(term).getByRole('button', { name: 'It has passed: start the aftermath' }));
    expect(await within(term).findByText(/TORNADO · DAY 1 OF 7/)).toBeTruthy();
    const after = within(term).getByRole('region', { name: '[3] Plan' });
    expect(within(after).getByRole('heading', { name: 'Afterward' })).toBeTruthy();
    expect(within(after).getByText(/Stay clear of fallen power lines/)).toBeTruthy();
    await u.click(within(after).getByRole('button', { name: /Show the "When it hits" steps/ }));
    // Natural order of events: When it hits, then Afterward.
    expect(within(after).getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual(['When it hits', 'Afterward']);
    await u.click(within(term).getByRole('button', { name: 'End the emergency…' }));
    await u.type(within(term).getByLabelText('What happened'), 'Sheltered 2 hours');
    await u.click(within(term).getByRole('button', { name: 'End the emergency' }));
    // Ending an emergency leaves Emergency mode, back where the household was.
    expect(await screen.findByRole('heading', { level: 1, name: 'Dashboard' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Emergency mode is on' })).toBeNull();
    expect(screen.queryByRole('region', { name: 'An emergency is declared' })).toBeNull();
    expect(await b.api.emergencyMode()).toBe(false);
  });
});

describe('Opening the app during a declared emergency', () => {
  it('reopens in the mode it was left in, with a notice when the mode is off', async () => {
    const b = useBackend('unlocked');
    await b.api.startEmergency('power_outage', 'likely');
    await b.api.setEmergencyMode(false);
    const u = userEvent.setup();
    render(App);
    expect(await screen.findByRole('heading', { level: 1, name: 'Dashboard' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Emergency mode is on' })).toBeNull();
    const notice = await screen.findByRole('region', { name: 'An emergency is declared' });
    expect(notice.textContent).toMatch(/Power outage/i);
    await u.click(within(notice).getByRole('button', { name: /Open Emergency mode/ }));
    expect(await screen.findByRole('region', { name: 'Emergency mode is on' })).toBeTruthy();
    expect(await b.api.emergencyMode()).toBe(true);
    await u.click(screen.getByRole('button', { name: /Leave Emergency mode/ }));
    await waitFor(async () => expect(await b.api.emergencyMode()).toBe(false));
  });
});

describe('Hunker-Down Test and the plan', () => {
  it('walks through the plan for the scenario and names its gaps', async () => {
    const { u } = await start('dashboard');
    flushSync(() => go('testrun'));
    await screen.findByRole('heading', { name: 'Hunker-Down Test', level: 1 });
    await u.click(await screen.findByLabelText(/Tornado/));
    // The lengths count the aftermath; the moment it hits is the plan's job.
    expect(screen.getByRole('group', { name: 'How long the aftermath lasts' })).toBeTruthy();
    expect(screen.getByText(/Under 10 minutes: the tornado passes/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: /Run Tornado, aftermath 1 week/ }));
    const walk = await screen.findByRole('region', { name: 'The plan for this scenario' });
    expect(await within(walk).findByRole('heading', { name: 'Tornado', level: 3 })).toBeTruthy();
    expect(within(walk).getByRole('heading', { name: 'When it hits', level: 4 })).toBeTruthy();
    expect(within(walk).getByRole('heading', { name: 'Afterward', level: 4 })).toBeTruthy();
    const gaps = within(walk).getByRole('list', { name: 'Gaps in the Tornado plan' });
    expect(gaps.textContent).toMatch(/No shelter spot named/);
  });
});

describe('the network in Emergency Plans and Emergency mode (Phase 8)', () => {
  it('keeps routes and who takes charge, calls in tiers, warns until someone outside is reached, and audits the ties', { timeout: 20_000 }, async () => {
    const { u, b, jacob, kaia } = await start();
    const aunt = await b.api.saveContact(null, { name: 'Aunt Rose', circleId: 'c2', consent: true, trust: 'yes' });
    const ruth = await b.api.saveContact(null, { name: 'Ruth', circleId: 'c3', consent: true, trust: 'likely' });
    await b.api.saveComms({ radioChannels: null, checkinTimes: null, outOfTownId: aunt, outOfTownNote: null, callingOrder: [], notes: null });
    flushSync(() => go('dashboard'));
    flushSync(() => go('plans'));
    const succ = await screen.findByRole('region', { name: 'Who takes charge' });
    expect(within(succ).getByText(/Nobody is named/)).toBeTruthy();
    await u.selectOptions(within(succ).getByLabelText('Add to the order'), 'Jacob');
    await u.click(within(succ).getByRole('button', { name: 'Add' }));
    await u.selectOptions(within(succ).getByLabelText('Add to the order'), 'Kaia');
    await u.click(within(succ).getByRole('button', { name: 'Add' }));
    await u.click(within(succ).getByRole('button', { name: 'Save the order' }));
    await vi.waitFor(async () => expect((await b.api.succession()).map((s) => s.id)).toEqual([jacob, kaia]));

    const rt = screen.getByRole('region', { name: 'Routes' });
    await u.type(within(rt).getByLabelText('Route name'), 'North on 72nd');
    await u.selectOptions(within(rt).getByLabelText('How'), 'On foot');
    await u.click(within(rt).getByRole('button', { name: 'Add the route' }));
    expect(await within(rt).findByText(/Only one route to: Meeting point outside the neighborhood/)).toBeTruthy();
    expect(screen.getByRole('checkbox', { name: /Call in tiers during an emergency/ })).toHaveProperty('checked', true);
    await expectNoA11yViolations('plans with routes and succession');

    // Emergency mode: tiers, and the warning until someone outside is reached.
    await b.api.startEmergency('power_outage', 'likely');
    flushSync(() => go('emergency'));
    const term = await screen.findByRole('region', { name: 'Emergency home' });
    const ct = await within(term).findByRole('region', { name: '[4] Contacts' });
    expect(await within(ct).findByText(/No one outside the household has been reached yet/)).toBeTruthy();
    expect(within(ct).getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual([
      '1. The household', '2. Your bridges: the calling order and out-of-town contact', '3. The wider circles',
    ]);
    await u.click(within(ct).getByRole('checkbox', { name: /Kaia/ }));
    expect(within(ct).getByText(/No one outside the household has been reached yet/)).toBeTruthy();
    await u.click(within(ct).getByRole('checkbox', { name: /Aunt Rose/ }));
    await vi.waitFor(() => expect(within(ct).queryByText(/No one outside the household has been reached yet/)).toBeNull());
    await expectNoA11yViolations('tiered calling');

    // The review starts with whoever was reached as "held".
    await u.click(within(term).getByRole('button', { name: 'End the emergency…' }));
    const audit = within(term).getByRole('group', { name: 'Which ties held?' });
    expect((within(audit).getByLabelText('Aunt Rose') as HTMLSelectElement).value).toBe('held');
    await u.selectOptions(within(audit).getByLabelText('Ruth'), 'New tie');
    // Someone not entered before the emergency, added here: a new tie.
    await u.click(within(audit).getByRole('button', { name: 'Add someone not listed' }));
    await u.type(within(audit).getByLabelText('Name'), 'Sam from the shelter');
    await u.click(within(audit).getByRole('button', { name: 'Add them' }));
    expect((await within(audit).findByLabelText('Sam from the shelter') as HTMLSelectElement).value).toBe('new');
    await u.type(within(term).getByLabelText('What happened'), 'Out 2 days');
    await u.click(within(term).getByRole('button', { name: 'End the emergency' }));
    expect(await within(term).findByText(/NO EMERGENCY DECLARED/)).toBeTruthy();
    const r = (b.api as unknown as { endedReviews: () => { tiesHeld: string[]; tiesNew: string[] }[] }).endedReviews()[0];
    const sam = (await b.api.contacts()).find((c) => c.name === 'Sam from the shelter')!.id;
    expect([r.tiesHeld, r.tiesNew]).toEqual([[aunt], [ruth, sam]]);
  });
});

describe('Network (Phase 8)', () => {
  it('lists single points of failure, bridges, ties and balance, and turns a gap into a goal', async () => {
    const b = useBackend('unlocked');
    await b.api.saveContact(null, { name: 'Ruth', circleId: 'c3', consent: true, trust: 'likely' });
    await b.api.saveContact(null, { name: 'Tom', circleId: 'c4', consent: true });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    // It sits under Assessment, after the two tests.
    const nav = screen.getByRole('navigation', { name: 'Sections' });
    expect(within(nav).getByRole('button', { name: 'Network' })).toBeTruthy();
    flushSync(() => go('network'));
    await screen.findByRole('heading', { name: 'Network', level: 1 });
    for (const h of ['1. Single points of failure', '2. Your bridges', '3. Tie quality', '4. Bonding, bridging and linking', '5. Who takes charge', '6. The stages of an emergency', '7. Repair and response times']) {
      expect(await screen.findByRole('heading', { name: h, level: 2 })).toBeTruthy();
    }
    expect(screen.getByRole('heading', { name: 'If your top 2 are unavailable' })).toBeTruthy();
    expect(screen.getByText(/Preparedness/).closest('li')?.textContent).toMatch(/\(now\)/);
    await expectNoA11yViolations('network');
    await u.click(screen.getByRole('button', { name: 'Create Goal: Cross-train a second person in first aid' }));
    expect((await screen.findAllByText(/Goal added: Cross-train a second person in first aid, due in 90 days/)).length).toBeGreaterThan(0);
    const g = (await b.api.goals()).find((x) => x.title === 'Cross-train a second person in first aid')!;
    expect([g.kind, g.maslowTier, g.notes]).toEqual(['skill', 2, 'Only Kaia has first aid at Proficient or higher.']);
    expect(screen.getByText('Planned as a goal.')).toBeTruthy();
    // The message links to the new goal itself.
    await u.click(screen.getByRole('button', { name: 'Open the goal' }));
    await screen.findByRole('heading', { name: 'Goals', level: 1 });
    await vi.waitFor(() => expect(document.activeElement?.id).toBe(`goal-${g.id}`));
  });

  it('moves an emergency through its stages after the event', async () => {
    const b = useBackend('unlocked');
    await b.api.startEmergency('power_outage', 'likely');
    const u = userEvent.setup();
    render(App);
    const term = await screen.findByRole('region', { name: 'Emergency home' });
    expect(await within(term).findByRole('heading', { name: 'Stage: Acute' })).toBeTruthy();
    await u.click(within(term).getByRole('button', { name: 'Move to recovery' }));
    expect(await within(term).findByRole('heading', { name: 'Stage: Recovery' })).toBeTruthy();
    expect(within(term).getByRole('button', { name: 'Move to rebuilding' })).toBeTruthy();
  });
});

describe('Who each child stays with', () => {
  it('defaults to both parents, and the household can choose one', { timeout: 20_000 }, async () => {
    const b = useBackend('unlocked');
    const fake = b.api as unknown as { setAge: (id: string, y: number) => void };
    const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
    const kaia = await b.api.savePerson(null, { name: 'Kaia', sex: 'female' } as never);
    const felix = await b.api.savePerson(null, { name: 'Felix', sex: 'male' } as never);
    fake.setAge(felix, 2);
    await b.api.setRelation(jacob, felix, 'father', null, false);
    await b.api.setRelation(kaia, felix, 'mother', null, false);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('plans'));
    const group = await screen.findByRole('group', { name: 'Who Felix stays with' });
    expect(screen.getByText(/Stays with Jacob and Kaia: their parents/)).toBeTruthy();
    expect((within(group).getByLabelText('Jacob') as HTMLInputElement).checked).toBe(true);
    await u.click(within(group).getByLabelText('Jacob'));
    await screen.findAllByText('Felix stays with Kaia.');
    expect(screen.getByText(/Stays with Kaia: chosen by the household/)).toBeTruthy();
    await u.click(within(screen.getByRole('group', { name: 'Who Felix stays with' })).getByRole('button', { name: 'Back to the default' }));
    expect(await screen.findByText(/Stays with Jacob and Kaia: their parents/)).toBeTruthy();
    await expectNoA11yViolations('Emergency Plans, who a child stays with');
  });
});

/** Author, 2026-12-10: duties a plan needs that nobody holds yet have a home in Household; never forced. */
describe('Household › Undesignated roles', () => {
  it('names the open duty with its plans, and a drop-down gives it for every plan', async () => {
    const { u } = await start('dashboard');
    flushSync(() => go('household'));
    const open = await screen.findByRole('region', { name: 'Undesignated roles' });
    expect(within(open).getByText('Calls the out-of-town contact')).toBeTruthy();
    expect(within(open).getByText(/every plan needs someone to call/).textContent).toMatch(/Tornado/);
    const give = within(open).getByRole('button', { name: 'Give the duty' }) as HTMLButtonElement;
    // Leaving it open is allowed: nothing is chosen until someone is.
    expect(give.disabled).toBe(true);
    await expectNoA11yViolations('household: undesignated roles');
    await u.selectOptions(within(open).getByLabelText('Who might take it: Calls the out-of-town contact'), 'Kaia');
    await u.click(give);
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Undesignated roles' })).toBeNull());
    // Plans shows it under each plan's Who does what.
    flushSync(() => go('plans'));
    await screen.findByRole('heading', { name: 'Tornado', level: 3 });
    const plans = screen.getByRole('region', { name: 'Plans by event' });
    expect(within(plans).getAllByText(/Kaia: Calls the out-of-town contact/).length).toBeGreaterThan(0);
  });
});

/** Audit L1 (author, 2026-12-11): a plan's open duty links to where it is filled. */
describe('Plans › Choose someone', () => {
  it('opens Household › Undesignated roles at that duty', async () => {
    const { u } = await start('dashboard');
    flushSync(() => go('plans'));
    await u.click((await screen.findAllByRole('button', { name: 'Choose someone: Calls the out-of-town contact' }))[0]);
    await screen.findByRole('heading', { name: 'Household', level: 1 });
    await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Who might take it: Calls the out-of-town contact')));
  });
});
