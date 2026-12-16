/**
 * Phase 2 screens: Dashboard, Readiness (supply, lifelines, pathways,
 * dependencies), Goals and Skills. The figures themselves are computed and
 * hand-checked in the Rust backend; these tests check the screens show them,
 * work by keyboard, and pass the accessibility scan.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { cleanup, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import AsideWindow from '../src/lib/screens/AsideWindow.svelte';
import { useBackend, backend, expectNoA11yViolations } from './helpers';
import { go, resetNav, type ScreenId } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function open(id: ScreenId, title: string) {
  useBackend('unlocked');
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  if (id !== 'dashboard') flushSync(() => go(id));
  await screen.findByRole('heading', { name: title, level: 1 });
  return u;
}

describe('dashboard', () => {
  it('shows purpose, lifelines with word cues, top actions and pathways', async () => {
    const u = await open('dashboard', 'Dashboard');
    // Audit A2: days and ways in one table, a row per lifeline.
    const lifelines = await screen.findByRole('region', { name: 'How long, and how many ways' });
    const row = (name: string) => within(lifelines).getByRole('rowheader', { name: new RegExp(name) }).closest('tr')?.textContent?.replace(/\s+/g, ' ');
    // Color plus symbol plus word: each status is readable as a word.
    expect(row('Energy')).toMatch(/2 days?.*OUT.*Light: \d+ ways?/);
    expect(row('Health and Medical')).toMatch(/21.*OK.*Medicine:/);
    expect(row('Communications')).toMatch(/NOT MEASURED/);
    expect(row('Food, Water, Shelter')).toMatch(/Water: .*Heat: .*Food: /);

    const actions = screen.getByRole('region', { name: "This week's top actions" });
    const items = within(actions).getAllByRole('listitem');
    expect(items.length).toBeLessThanOrEqual(7);
    expect(items[0].textContent).toMatch(/Energy: under 72 hours/);
    await expectNoA11yViolations('dashboard');

    // Purpose statement, by keyboard.
    await u.click(screen.getByRole('button', { name: 'Write a purpose statement' }));
    await u.type(screen.getByLabelText('Purpose statement'), 'Keep our family fed, warm and generous.');
    await u.keyboard('{Tab}{Enter}'); // Tab to Save
    expect(await screen.findByText('Keep our family fed, warm and generous.')).toBeTruthy();
  });
});

describe('readiness', () => {
  it('flags a need on a single pathway, and clears it with a second', async () => {
    const u = await open('readiness', 'Readiness');
    await expectNoA11yViolations('readiness: supply');
    expect(screen.getByRole('table', { name: /Food days/ }).textContent).toMatch(/Calories/);

    await u.click(screen.getByRole('button', { name: 'Pathways' }));
    const water = () => screen.getByRole('region', { name: 'Water' });
    expect(within(water()).getByText('NO PATHWAY')).toBeTruthy();

    await u.selectOptions(screen.getByLabelText('Need'), 'water');
    await u.selectOptions(screen.getByLabelText("How it's met"), 'grid');
    await u.type(screen.getByLabelText('Description'), 'City water');
    await u.click(screen.getByRole('button', { name: 'Add pathway' }));
    await vi.waitFor(() => expect(within(water()).getByText('GRID ONLY')).toBeTruthy());

    await u.selectOptions(screen.getByLabelText("How it's met"), 'produced');
    await u.type(screen.getByLabelText('Description'), 'Rain barrel');
    await u.click(screen.getByRole('button', { name: 'Add pathway' }));
    await vi.waitFor(() => expect(within(water()).getByText('SINGLE PATHWAY')).toBeTruthy());

    await u.selectOptions(screen.getByLabelText("How it's met"), 'community');
    await u.type(screen.getByLabelText('Description'), "Neighbor's well");
    await u.click(screen.getByRole('button', { name: 'Add pathway' }));
    await vi.waitFor(() => expect(within(water()).getByText('TWO PATHWAYS')).toBeTruthy());
    await expectNoA11yViolations('readiness: pathways');

    await u.click(screen.getByRole('button', { name: 'Lifelines' }));
    expect(await screen.findByRole('table', { name: 'Items serving Health and Medical' })).toBeTruthy();
    await expectNoA11yViolations('readiness: lifelines');
  });

  it('outside dependencies: risk, backup, and removal kept as progress', async () => {
    const u = await open('readiness', 'Readiness');
    await u.click(screen.getByRole('button', { name: 'Outside dependencies' }));
    await u.selectOptions(await screen.findByLabelText('Risk: Grid power'), 'high');
    await vi.waitFor(() => expect(backend.current.api.dependencies().then((d) => d[0].risk)).resolves.toBe('high'));
    await u.type(screen.getByLabelText('Backup: Grid power'), 'Generator and solar{Tab}');
    await u.click(screen.getByRole('button', { name: 'Mark Grid power removed' }));
    await vi.waitFor(() => expect(screen.getByRole('rowheader', { name: /Grid power.*removed/ })).toBeTruthy());
    await expectNoA11yViolations('readiness: dependencies');
  });
});

describe('who goes? (author, 2026-12-01)', () => {
  it('names who goes and a backup for each errand; the backup must be someone else; errands can be added and removed', async () => {
    const u = await open('readiness', 'Readiness');
    await u.click(screen.getByRole('button', { name: 'Who goes?' }));
    expect(await screen.findByRole('heading', { name: 'Who goes?', level: 2 })).toBeTruthy();
    expect(screen.getByText(/No one is named for 5 of 5/)).toBeTruthy();
    const goer = screen.getByLabelText('Who goes: Report the outage (power, water or gas) to the utility');
    await u.type(goer, 'John{Tab}');
    await vi.waitFor(() => expect(backend.current.api.errands().then((e) => e[0].goer)).resolves.toBe('John'));
    expect(await screen.findByText(/No one is named for 4 of 5/)).toBeTruthy();
    // The same person as backup is refused, with the reason.
    await u.type(screen.getByLabelText('Backup: Report the outage (power, water or gas) to the utility'), 'john{Tab}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/The backup is someone else/);
    await u.type(screen.getByLabelText('Another errand'), 'Shut the gas main if it leaks');
    await u.click(screen.getByRole('button', { name: 'Add' }));
    expect(await screen.findByRole('rowheader', { name: 'Shut the gas main if it leaks' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Remove Gather neighbors to clear the road' }));
    await vi.waitFor(() => expect(screen.queryByRole('rowheader', { name: 'Gather neighbors to clear the road' })).toBeNull());
    await expectNoA11yViolations('readiness: who goes');
  });
});

describe('goals', () => {
  it('sets the target rung and adds a goal with resources', async () => {
    const u = await open('goals', 'Goals');
    expect(await screen.findByRole('table', { name: /What the target rung needs/ })).toBeTruthy();
    await expectNoA11yViolations('goals');

    await u.click(screen.getByRole('button', { name: 'Make 3 months the target' }));
    await vi.waitFor(() => expect(backend.current.api.settings().then((s) => s.targetRungDays)).resolves.toBe(90));

    await u.click(screen.getByRole('button', { name: 'Add a goal' }));
    await u.type(screen.getByLabelText('Goal'), 'Two weeks of water');
    await u.type(screen.getByLabelText('Target date'), '2027-05-17');
    // One line per resource, each in its own unit: no separate unit box.
    await u.type(screen.getByLabelText('Money (US dollars)'), '120');
    await u.type(screen.getByLabelText('Time and labor (hours)'), '6');
    expect(screen.getByLabelText('Materials (parts)')).toBeTruthy();
    expect(screen.queryByLabelText('Unit')).toBeNull();
    // The form reads back what it will save, in plain words.
    expect(screen.getByText(/Summary:/).closest('p')?.textContent).toMatch(/“Two weeks of water” for the whole household, by 2027-05-17\. It needs \$120\.00, 6 hours of time and labor in all\./);
    // Each step is a labeled group.
    expect(screen.getByRole('group', { name: /What do you want to achieve/ })).toBeTruthy();
    expect(screen.getByRole('group', { name: /What it will take/ })).toBeTruthy();
    // Skill families follow the name as it is typed, and the reading list follows them.
    const fams = screen.getByRole('group', { name: 'Skill families it draws on' });
    await vi.waitFor(() => expect(within(fams).getByRole('button', { name: 'Remove family Water' })).toBeTruthy());
    expect(await screen.findByRole('list', { name: 'Reading for Two weeks of water' })).toBeTruthy();
    // A family added by hand stays, and stops the automatic guess.
    await u.selectOptions(screen.getByLabelText('Add a skill family'), 'Fire, Heat and Light');
    expect(within(fams).getByText(/Chosen by hand/)).toBeTruthy();
    await u.click(within(fams).getByRole('button', { name: 'Remove family Fire, Heat and Light' }));
    await expectNoA11yViolations('goal form');
    await u.click(screen.getByRole('button', { name: 'Add goal' }));

    const list = (await screen.findAllByText('Two weeks of water')).find((e) => e.closest('li'))!;
    const li = list.closest('li')!;
    expect(li.textContent).toMatch(/ON PACE/);
    // The saved goal keeps its families, and its "Read" list opens a guide in the Library.
    expect((await backend.current.api.goals()).find((g) => g.title === 'Two weeks of water')?.families).toEqual(['Water']);
    await within(li).findByRole('button', { name: 'Open Make water safe in an emergency in the Library' });
    await expectNoA11yViolations('goal with reading');
    expect(li.textContent).toMatch(/Money: \$20\.00 a month/);

    // Check-ins: one rhythm for every goal; a due check-in is cleared by "Checked in".
    expect(li.textContent).toMatch(/CHECK-IN DUE/);
    await u.click(screen.getByRole('button', { name: 'Mark goal Two weeks of water checked in today' }));
    await vi.waitFor(() => expect(screen.getAllByText('Two weeks of water').find((e) => e.closest('li'))!.closest('li')!.textContent).toMatch(/Next check-in 2026-12-01\..*Last checked in 2026-11-17/));
    await u.click(screen.getByRole('radio', { name: 'Monthly' }));
    await vi.waitFor(() => expect(backend.current.api.settings().then((s) => s.checkinDays)).resolves.toBe(30));
    await vi.waitFor(() => expect(screen.getAllByText('Two weeks of water').find((e) => e.closest('li'))!.closest('li')!.textContent).toMatch(/Next check-in 2026-12-17/));
    await expectNoA11yViolations('goals with check-ins');
    await u.click(screen.getByRole('button', { name: 'Open Make water safe in an emergency in the Library' }));
    expect(await screen.findByRole('heading', { name: 'Make water safe in an emergency' })).toBeTruthy();
  });
});

describe('skills', () => {
  it('records a skill and a certification; a practiced skill becomes a pathway', async () => {
    useBackend('unlocked');
    await backend.current.api.savePerson(null, { name: 'Adult' });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('skills'));
    await screen.findByRole('heading', { name: 'Skills', level: 1 });

    await u.selectOptions(await screen.findByLabelText('Person', { selector: '#sk-person' }), 'Adult');
    await u.type(screen.getByLabelText('Skill'), 'Water purification');
    // The suggestion fills in the need it serves.
    await vi.waitFor(() => expect((screen.getByLabelText('Pathway for') as HTMLSelectElement).value).toBe('water'));
    await u.click(screen.getByRole('button', { name: 'Save skill' }));
    expect(await screen.findByRole('heading', { name: /Water purification/ })).toBeTruthy();
    await u.selectOptions(screen.getByLabelText("Adult's level in Water purification"), 'Can teach');

    await u.selectOptions(screen.getByLabelText('Person', { selector: '#ct-person' }), 'Adult');
    await u.selectOptions(screen.getByLabelText('Type'), 'cpr');
    await u.type(screen.getByLabelText('Expires'), '2026-12-31');
    await u.click(screen.getByRole('button', { name: 'Save certification' }));
    const row = (await screen.findByRole('rowheader', { name: 'CPR' })).closest('tr')!;
    expect(row.textContent).toMatch(/RENEW SOON/);
    await expectNoA11yViolations('skills');

    const d = await backend.current.api.dashboard();
    expect(d.needs.find((n) => n.need === 'water')?.pathways.some((p) => p.kind === 'skill')).toBe(true);
  });
});

describe('planning is easy to find', () => {
  it('a dashboard action opens the product at its use rate; pills count, not bottles', async () => {
    const b = useBackend('unlocked');
    const id = await b.api.createEntry(
      // "each" is the default unit; it must never read "each each" or "eachs".
      { name: 'Ibuprofen', categoryId: 'cat2', unit: 'each', critical: true },
      { quantity: 5, acquiredOn: '2026-11-01', expiresOn: null, dateType: 'none' } as never,
      [],
    );
    const u = userEvent.setup();
    render(App);
    const actions = await screen.findByRole('region', { name: "This week's top actions" });
    // The action names the product and opens it directly.
    await u.click(within(actions).getByRole('button', { name: 'Set use for Ibuprofen' }));
    await screen.findByRole('heading', { name: 'Inventory', level: 1 });
    const rate = await screen.findByLabelText('How much do you use in a week? (containers)');
    await vi.waitFor(() => expect(document.activeElement).toBe(rate));

    // The action opens the one Edit form at Planning; one Save covers details, planning and weight.
    const planning = screen.getByRole('region', { name: 'Planning' });
    expect(planning.textContent).not.toMatch(/each each|eachs/i);
    expect(within(planning).getByLabelText('Is this critical?')).toHaveProperty('checked', true);
    expect(within(planning).getByLabelText('How many containers do you want to keep?')).toBeTruthy();
    await u.type(within(planning).getByLabelText('Container'), 'bottle');
    await u.type(within(planning).getByLabelText('How many in each bottle'), '60');
    await u.type(within(planning).getByLabelText("What's inside, one at a time"), 'pill');
    expect(within(planning).getByLabelText('How many bottles do you want to keep?')).toBeTruthy();
    // The rate's label follows the unit.
    await u.type(within(planning).getByLabelText('How much do you use in a week? (pills)'), '14');
    // The folds sit right under the card and follow what is typed there: critical, so 2 bottles at least.
    const when = screen.getByText('When to buy more').closest('details')!;
    expect(planning.compareDocumentPosition(when) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(when).getByRole('status').textContent).toBe("You'll be told to buy more when you have fewer than 2 bottles.");
    await u.type(within(when).getByLabelText('How many days to get more?'), '60');
    // 14 pills a week ÷ 60 a bottle × 60 days ÷ 7 = 2 bottles; keeping 3 raises the point to 3.
    await u.type(within(planning).getByLabelText('How many bottles do you want to keep?'), '3');
    expect(within(when).getByRole('status').textContent).toBe("You'll be told to buy more when you have fewer than 3 bottles.");
    await u.click(screen.getByRole('button', { name: 'Save changes' }));
    await screen.findByRole('heading', { name: 'At a glance' });
    expect(screen.queryByRole('region', { name: 'Planning' })).toBeNull();

    const p = (await b.api.productDetail(id)).flow;
    expect([p.unitsPerPackage, p.onHandUnits, p.daysOfCoverage]).toEqual([60, 300, 150]);
    const flows = screen.getByRole('region', { name: 'At a glance' });
    expect(flows.textContent).toMatch(/5 bottles \(300 pills\)/);
    expect(flows.textContent).toMatch(/14 pills \(estimate/);

    // Take from stock starts in pills, the unit actually used.
    const spy = vi.spyOn(b.api, 'takeStock');
    await u.click(screen.getByRole('button', { name: 'Take' }));
    const take = await screen.findByRole('dialog', { name: /^Take/ });
    // Asking for more whole bottles than exist explains the choice instead of failing.
    await u.selectOptions(await within(take).findByLabelText('Counted in'), 'container');
    await u.type(within(take).getByLabelText('How many (bottles)'), '30');
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/Only 5 bottles at No place set\. To take pills, choose “pills” under Counted in\./);
    expect(spy).not.toHaveBeenCalled();
    await u.selectOptions(within(take).getByLabelText('Counted in'), 'inner');
    await u.clear(within(take).getByLabelText('How many (pills)'));
    await u.type(within(take).getByLabelText('How many (pills)'), '30');
    await u.selectOptions(within(take).getByLabelText('Why'), 'used');
    await u.click(within(take).getByRole('button', { name: 'Record' }));
    await vi.waitFor(() => expect(spy).toHaveBeenCalled());
    expect(spy.mock.calls[0][1]).toBe(0.5);
    await expectNoA11yViolations('product with planning');
  });
});

describe('dashboard actions beyond the top 7', () => {
  it('are one click away', async () => {
    const b = useBackend('unlocked');
    const real = b.api.dashboard;
    b.api.dashboard = async () => {
      const d = await real();
      const extra = { leverage: 50, maslowTier: 1, cue: 'info' as const, title: 'Fill in food nutrition', detail: 'Food days undercount.', screen: 'inventory', products: [], focus: null };
      return { ...d, later: [extra], moreActions: 1 };
    };
    const u = userEvent.setup();
    render(App);
    const actions = await screen.findByRole('region', { name: "This week's top actions" });
    expect(within(actions).queryByText('Fill in food nutrition')).toBeNull();
    await u.click(within(actions).getByRole('button', { name: /Show all \d+ actions/ }));
    expect(within(actions).getByText('Fill in food nutrition')).toBeTruthy();
  });
});

describe('goals: purpose, anti-vision, S.M.A.R.T. and capacity (batch D)', () => {
  it('counts a stock goal from Inventory, flags a stretch, and shows the anti-vision when it slips', async () => {
    const u = await open('goals', 'Goals');
    await u.click(await screen.findByRole('button', { name: 'Add a goal' }));
    await u.type(screen.getByLabelText('Goal'), 'Water');
    await u.type(screen.getByLabelText('Target date'), '2027-05-17');
    // The checklist is live and advisory: one word is not specific; no amount is not measurable.
    const sm = screen.getByRole('region', { name: /S.M.A.R.T. checklist/ });
    expect(sm.textContent).toMatch(/NOT YET S Specific/);
    expect(sm.textContent).toMatch(/NOT YET M Measurable/);
    await u.type(screen.getByLabelText('Goal'), ' for the whole family');
    expect(sm.textContent).toMatch(/YES S Specific/);
    // A stock goal counts from a stock target: the unit is set, the amount suggested, progress counted.
    await u.selectOptions(screen.getByLabelText('Count progress from'), 'target:Water');
    expect((screen.getByLabelText('Counted in') as HTMLInputElement).value).toBe('gal');
    expect((screen.getByLabelText('Target amount') as HTMLInputElement).value).toBe('56');
    expect(screen.getByText(/36%, counted from Inventory/)).toBeTruthy();
    expect(sm.textContent).toMatch(/YES M Measurable: Target: 56 gal/);
    await u.type(screen.getByLabelText('Why (in your own words)'), 'So the children have clean water');
    await u.type(screen.getByLabelText('If this fails (anti-vision)'), 'Boiling creek water by day 3');
    await u.type(screen.getByLabelText('Money (US dollars)'), '600');
    expect(sm.textContent).toMatch(/NOT YET A Achievable: can’t be checked yet\. Enter the household’s monthly capacity/);
    // The words "monthly capacity" take you to the capacity box.
    await u.click(within(sm).getByRole('button', { name: 'monthly capacity' }));
    expect(document.activeElement).toBe(screen.getByLabelText('Money a month (US dollars)'));
    await expectNoA11yViolations('goal form with checklist');
    await u.click(screen.getByRole('button', { name: 'Add goal' }));

    const li = ((await screen.findAllByText('Water for the whole family')).find((e) => e.closest('li'))!).closest('li')!;
    expect(li.textContent).toMatch(/Why: So the children have clean water/);
    expect(li.textContent).toMatch(/36% done \(20 of 56 gal on hand, counted from Water \(stock target\)\)/);
    // A check-in is due (the fake's rule), so the goal is slipping: its anti-vision shows.
    expect(li.textContent).toMatch(/If this fails: Boiling creek water by day 3/);
    expect(li.textContent).not.toMatch(/STRETCH/);

    // Capacity: $50 a month is less than this goal asks, so it is a stretch.
    await u.type(screen.getByLabelText('Money a month (US dollars)'), '50');
    await u.click(screen.getByRole('button', { name: 'Save capacity' }));
    await vi.waitFor(() => expect(screen.getAllByText('Water for the whole family').find((e) => e.closest('li'))!.closest('li')!.textContent).toMatch(/STRETCH/));
    expect((await backend.current.api.goalCapacity()).money).toBe(50);
    // Where the monthly amounts come from: each goal's share.
    expect(screen.getByText('Where these monthly amounts come from').closest('details')!.textContent).toMatch(/Water for the whole family/);
    // The list starts under an "Active goals" heading.
    expect(screen.getByRole('heading', { name: 'Active goals', level: 3 })).toBeTruthy();
    // The Stretch note also links to the capacity box.
    const li2 = screen.getAllByText('Water for the whole family').find((e) => e.closest('li'))!.closest('li')!;
    expect(li2.querySelector('details.smart')!.textContent).toMatch(/Stretch: .*monthly capacity/);
    await u.click(within(li2.querySelector('details.smart') as HTMLElement).getByRole('button', { name: 'monthly capacity' }));
    expect(document.activeElement).toBe(screen.getByLabelText('Money a month (US dollars)'));
    await expectNoA11yViolations('goals with capacity');
  });

  it('prompts for a why on a goal without one, and opens the form on it', async () => {
    const u = await open('goals', 'Goals');
    await backend.current.api.saveGoal(null, { title: 'Meet the three nearest neighbors', targetDate: '2027-03-01', resources: [] });
    flushSync(() => go('dashboard'));
    flushSync(() => go('goals'));
    await u.click(await screen.findByRole('button', { name: 'Add a why to goal Meet the three nearest neighbors' }));
    expect(document.activeElement).toBe(screen.getByLabelText('Why (in your own words)'));
  });

  it('asks only what, for whom and by when in Emergency mode', async () => {
    const u = await open('goals', 'Goals');
    const { emergency } = await import('../src/lib/stores/emergency.svelte');
    emergency.open = true;
    try {
      flushSync(() => go('goals'));
      await u.click(await screen.findByRole('button', { name: 'Add a goal' }));
      expect(screen.getByLabelText('Goal')).toBeTruthy();
      expect(screen.getByLabelText('Target date')).toBeTruthy();
      expect(screen.queryByLabelText('Why (in your own words)')).toBeNull();
      expect(screen.queryByRole('group', { name: /What it will take/ })).toBeNull();
      await u.click(screen.getByRole('button', { name: 'Show every step' }));
      expect(screen.getByLabelText('Why (in your own words)')).toBeTruthy();
    } finally {
      emergency.open = false;
    }
  });
});

describe('whose goal', () => {
  it('is a checklist of household members; none checked means the whole household', async () => {
    const b = useBackend('unlocked');
    await b.api.savePerson(null, { name: 'Pat' } as never);
    await b.api.savePerson(null, { name: 'Sam' } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('goals'));
    await u.click(await screen.findByRole('button', { name: 'Add a goal' }));
    const who = screen.getByRole('group', { name: 'Whose goal' });
    await u.click(within(who).getByLabelText('Pat'));
    await u.click(within(who).getByLabelText('Sam'));
    await u.type(screen.getByLabelText('Goal'), 'CPR for both');
    await u.type(screen.getByLabelText('Target date'), '2027-03-01');
    expect(screen.getByText(/Summary:/).closest('p')?.textContent).toMatch(/“CPR for both” for Pat and Sam, by 2027-03-01\./);
    await expectNoA11yViolations('goal people');
    await u.click(screen.getByRole('button', { name: 'Add goal' }));
    expect((await screen.findByText('CPR for both')).closest('li')?.textContent).toMatch(/Pat, Sam/);
  });
});

describe('Reports (Phase 8)', () => {
  it('lists 54 reports in eight groups, opens with what needs action and a trend, and saves as PDF or CSV', async () => {
    const u = await open('reports', 'Reports');
    const picker = screen.getByRole('navigation', { name: 'Choose a report' });
    // Each report has its button and its favorite star (batch G).
    await vi.waitFor(() => expect(within(picker).getAllByRole('button', { name: /^(?!Favorite:)/ })).toHaveLength(54));
    expect(within(picker).getAllByRole('button', { name: /^Favorite:/ })).toHaveLength(54);
    expect(within(picker).getByRole('button', { name: 'Defense and security readiness' })).toBeTruthy();
    expect(within(picker).getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual(['Favorites', 'Household', 'Village', 'Readiness', 'Complexity', 'Planning', 'Stewardship', 'Game theory', 'Principles']);
    const rep = await screen.findByRole('article', { name: 'Readiness dashboard' });
    // Every report carries a How to read this.
    expect(within(rep).getByText('How to read this').closest('details')!.textContent).toMatch(/What it shows/);
    // Exceptions first, then the trend, with its figures as a table for screen readers.
    const needs = within(rep).getByRole('region', { name: 'Needs action' });
    expect(needs.textContent).toMatch(/Water: 2\.0 days, under the 2 weeks target/);
    // Batch R: recommendations sit with Needs action; each opens where it's done, and a goal can be created.
    const recs = within(needs).getByRole('region', { name: 'Recommendations' });
    expect(within(recs).getAllByRole('listitem').map((li) => li.textContent!.trim())).toEqual([
      expect.stringMatching(/^Raise Water to the 2 weeks target.*Open Readiness.*Create Goal$/),
      expect.stringMatching(/^Do this month's check-in together\..*Open Dashboard$/),
    ]);
    await u.click(within(recs).getByRole('button', { name: 'Create Goal: Water: reach 2 weeks' }));
    expect((await within(recs).findByRole('status')).textContent).toMatch(/Goal created: Water: reach 2 weeks, due in 90 days/);
    expect(within(recs).queryByRole('button', { name: 'Create Goal: Water: reach 2 weeks' })).toBeNull();
    expect(within(recs).getByRole('button', { name: 'Open the goal: Water: reach 2 weeks' })).toBeTruthy();
    const made = (await backend.current.api.goals()).find((g) => g.title === 'Water: reach 2 weeks')!;
    expect([made.kind, made.maslowTier, made.antiVision]).toEqual(['stock', 1, 'If nothing changes: Water: 2.0 days, under the 2 weeks target.']);
    expect(within(rep).getByRole('img', { name: /Days covered, month by month: line chart/ })).toBeTruthy();
    expect(within(rep).getByText(/\+2\.5 days since last month/)).toBeTruthy();
    await expectNoA11yViolations('reports');
    await u.click(screen.getByRole('button', { name: 'Save as PDF' }));
    await u.click(screen.getByRole('button', { name: 'Save as CSV' }));
    const saved = (backend.current.api as unknown as { exportedReports: () => { key: string; path: string; format: string }[] }).exportedReports();
    await vi.waitFor(() => expect(saved.map((x) => [x.key, x.format, x.path.split(String.fromCharCode(92)).pop()])).toEqual([
      ['readiness', 'pdf', 'adjuvandum-readiness-2026-11-21.pdf'], ['readiness', 'csv', 'adjuvandum-readiness-2026-11-21.csv'],
    ]));
    await u.click(within(picker).getByRole('button', { name: 'Expiry and rotation' }));
    expect(await screen.findByRole('article', { name: 'Expiry and rotation' })).toBeTruthy();
    expect(within(picker).getByRole('button', { name: 'Expiry and rotation' }).getAttribute('aria-pressed')).toBe('true');
    // Nothing to act on: the author's wording.
    expect(within(screen.getByRole('region', { name: 'Needs action' })).getByText(/All is well\. Maintain current discipline\./)).toBeTruthy();
    // Kinds of situation: "The household has" links to where the figure comes from.
    await u.click(within(picker).getByRole('button', { name: 'Kinds of situation' }));
    await screen.findByRole('article', { name: 'Kinds of situation' });
    await u.click(screen.getByRole('button', { name: '2 of 4 plans have written steps. (open Emergency Plans)' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Emergency Plans' })).toBeTruthy();
  });
  it('changes a threshold in Settings, within its range (batch A)', async () => {
    const u = await open('settings', 'Settings');
    const card = await screen.findByRole('region', { name: 'Thresholds' });
    const box = await within(card).findByLabelText('Backups for a vital duty or need (backups)');
    expect(within(card).queryByLabelText(/Reduced rations/)).toBeNull();
    await u.clear(box);
    await u.type(box, '9');
    await u.click(within(card).getByRole('button', { name: 'Save Backups for a vital duty or need' }));
    expect((await within(card).findByRole('alert')).textContent).toMatch(/choose from 1 to 5/);
    await u.clear(box);
    await u.type(box, '3');
    await u.click(within(card).getByRole('button', { name: 'Save Backups for a vital duty or need' }));
    expect(await within(card).findByRole('button', { name: 'Back to the default for Backups for a vital duty or need' })).toBeTruthy();
    await expectNoA11yViolations('thresholds');
  });
});

describe('What matters (Phase 8)', () => {
  it('shows trap alerts and takes the monthly check-in on the Dashboard', async () => {
    useBackend('unlocked');
    (backend.current.api as unknown as { addTrap: (t: object) => void }).addTrap({
      key: 'rule_beating', name: 'Rule beating', text: '1 reminder has been snoozed more than once.', remedy: 'Do it, or decide it does not matter.',
    });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const traps = await screen.findByRole('region', { name: 'Trap alerts' });
    expect(traps.textContent).toMatch(/Rule beating\. 1 reminder has been snoozed more than once/);
    const ck = screen.getByRole('region', { name: 'Monthly check-in' });
    expect(await within(ck).findByText(/This month's check-in isn't done yet/)).toBeTruthy();
    await u.click(within(ck).getByRole('button', { name: 'Check in for this month' }));
    await u.click(within(ck).getByRole('button', { name: 'Save the check-in' }));
    expect((await within(ck).findByRole('alert')).textContent).toMatch(/at least one/);
    const morale = within(ck).getByRole('group', { name: 'Morale' });
    await u.selectOptions(within(morale).getByLabelText(/How it is going/), '4');
    const faith = within(ck).getByRole('group', { name: 'Faith or meaning' });
    await u.type(within(faith).getByLabelText('Note'), 'Rosary nightly');
    await expectNoA11yViolations('check-in form');
    await u.click(within(ck).getByRole('button', { name: 'Save the check-in' }));
    // The month the check-in is for is this month (the test once hard-coded 2026-11 and failed on December 1).
    const d = new Date();
    const month = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;
    expect(await within(ck).findByText(new RegExp(`Checked in for ${month}`))).toBeTruthy();
    expect(ck.textContent).toMatch(/Morale: 4\/5/);
    expect(ck.textContent).toMatch(/Faith or meaning: Rosary nightly/);
  });
});

describe('money in the household currency (author, 2026-11-30 and 2026-12-01)', () => {
  it('Settings chooses the currency; goals and costs follow it; one entry may be in another; money spent sits beside money planned', async () => {
    const u = await open('settings', 'Settings');
    const card = screen.getByRole('region', { name: 'Currency' });
    await within(card).findByRole('option', { name: /Canadian dollar/ });
    await u.selectOptions(within(card).getByLabelText("This household's currency"), 'CAD');
    await vi.waitFor(() => expect(backend.current.api.currencies().then((c) => c.household)).resolves.toBe('CAD'));
    expect(card.textContent).toMatch(/Used in: Canada\./);
    await expectNoA11yViolations('settings: currency');

    flushSync(() => go('goals'));
    await screen.findByRole('heading', { name: 'Goals', level: 1 });
    expect(await screen.findByLabelText('Money a month (Canadian dollars)')).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Add a goal' }));
    await u.type(screen.getByLabelText('Goal'), 'A rain barrel');
    // Money spent appears only once money is planned.
    expect(screen.queryByLabelText(/Spent so far/)).toBeNull();
    await u.type(screen.getByLabelText('Money (Canadian dollars)'), '150');
    await u.type(screen.getByLabelText('Spent so far (optional, Canadian dollars)'), '40');
    // Hours put in so far appears beside the hours planned (the time-and-labor budget).
    expect(screen.queryByLabelText('Hours put in so far (optional)')).toBeNull();
    await u.type(screen.getByLabelText('Time and labor (hours)'), '12');
    await u.type(screen.getByLabelText('Hours put in so far (optional)'), '3');
    expect(screen.getByText(/Summary:/).closest('p')?.textContent).toMatch(/\$150\.00/);
  });

  it('a cost box is folded away until wanted, in the household currency, and one entry can be paid in another', async () => {
    useBackend('unlocked');
    await backend.current.api.setCurrency('CAD');
    const { default: CostBox } = await import('../src/lib/components/CostBox.svelte');
    const u = userEvent.setup();
    render(CostBox, { props: { id: 't', label: 'Total cost', amount: '', currency: '' } });
    const box = screen.getByText('Total cost (optional)').closest('details')!;
    expect(box.open).toBe(false);
    await u.click(screen.getByText('Total cost (optional)'));
    expect(await screen.findByLabelText('Total cost (Canadian dollars)')).toBeTruthy();
    await screen.findByRole('option', { name: 'Euro (EUR)' });
    await u.selectOptions(screen.getByLabelText('Paid in'), 'EUR');
    expect(screen.getByLabelText('Total cost (euros)')).toBeTruthy();
    await expectNoA11yViolations('cost box');
  });
});

/** Audit A1 (author, 2026-12-11): a short line on Readiness acts through a second, movable window. */
describe('Readiness acts through the second window', () => {
  it('Make it a goal and Add to shopping trip open the second window, which makes them', async () => {
    const u = await open('readiness', 'Readiness');
    const b = backend.current.api;
    const spy = vi.spyOn(b, 'asideOpen');
    // Days of supply: food (10 days) and cooking fuel (2 days) are short of the target; water (15) is not.
    const food = await screen.findByRole('region', { name: 'Food, in days' });
    expect(within(screen.getByRole('region', { name: 'Water' })).queryByRole('button', { name: 'Make it a goal ›' })).toBeNull();
    await u.click(within(food).getByRole('button', { name: 'Make it a goal ›' }));
    expect(spy.mock.calls[0][0]).toMatchObject({ kind: 'goal', title: 'Make it a goal: Food', goal: { title: 'Food: reach 14 days', lifeline: 'food_water_shelter' } });
    await expectNoA11yViolations('readiness with actions');
    // Lifelines: a short lifeline has both.
    await u.click(screen.getByRole('button', { name: 'Lifelines' }));
    await u.click(await screen.findByRole('button', { name: 'Make Energy a goal' }));
    expect(spy.mock.calls[1][0]).toMatchObject({ kind: 'goal', goal: { lifeline: 'energy' } });
    expect(screen.queryByRole('button', { name: 'Make Health and Medical a goal' })).toBeNull();
    cleanup();

    // The second window, as it opens: the goal, ready to make.
    resetNav();
    render(AsideWindow);
    expect(await screen.findByRole('heading', { name: 'Make it a goal: Energy', level: 1 })).toBeTruthy();
    expect((screen.getByLabelText('Goal') as HTMLInputElement).value).toBe('Energy: reach 14 days');
    await expectNoA11yViolations('the second window: a goal');
    await u.click(screen.getByRole('button', { name: 'Make the goal' }));
    expect(await screen.findByText(/^Goal made: Energy: reach 14 days/, { selector: 'p.success' })).toBeTruthy();
    expect((await b.goals()).some((g: { title: string }) => g.title === 'Energy: reach 14 days')).toBe(true);
    cleanup();

    // Add to shopping trip: what to get, and how much.
    await b.asideOpen({ kind: 'shop', title: 'Add to shopping trip: Food', why: 'Readiness: food lasts 10 days', items: [{ productId: null, name: 'Rice', unit: 'bag', amount: 2 }] });
    render(AsideWindow);
    await screen.findByRole('heading', { name: 'Add to shopping trip: Food', level: 1 });
    await u.clear(screen.getByLabelText('How much Rice, in bag'));
    await u.type(screen.getByLabelText('How much Rice, in bag'), '3');
    await u.click(screen.getByRole('button', { name: 'Add to the trip' }));
    expect(await screen.findByText('Added to the shopping trip: Rice.', { selector: 'p.success' })).toBeTruthy();
    const added = (await b.shoppingList()).lines.find((l: { kind: string }) => l.kind === 'added');
    expect(added).toMatchObject({ title: 'Rice', amount: 3, why: 'Added by hand, from Readiness: food lasts 10 days.' });
    await expectNoA11yViolations('the second window: shopping');
  });
});

describe('the Dashboard lifeline table (audit A2)', () => {
  it('opens Readiness at the lifeline chosen', async () => {
    const u = await open('dashboard', 'Dashboard');
    await u.click(await screen.findByRole('button', { name: 'Energy: open it on Readiness' }));
    await screen.findByRole('heading', { name: 'Readiness', level: 1 });
    await vi.waitFor(() => expect(document.activeElement?.textContent).toBe('Energy'));
    expect(screen.getByRole('button', { name: 'Lifelines' }).getAttribute('aria-pressed')).toBe('true');
  });
});
