/**
 * Phase 3 screens: the opening digest on the Dashboard, snoozing with a
 * reason, Tasks and Giving. The rules themselves (rotation, seasons, the
 * 3-month floor, approval) are checked in src-tauri (rhythm/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav, type ScreenId } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function start(id: ScreenId = 'dashboard', title = 'Dashboard', setup?: (b: ReturnType<typeof useBackend>) => Promise<void>) {
  const b = useBackend('unlocked');
  if (setup) await setup(b);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  if (id !== 'dashboard') flushSync(() => go(id));
  await screen.findByRole('heading', { name: title, level: 1 });
  return { u, b };
}

describe('the opening digest', () => {
  it('lists critical first, snoozes with a reason, and marks reviews done', async () => {
    const { u } = await start();
    const digest = await screen.findByRole('region', { name: 'Today' });
    const items = () => within(digest).getAllByRole('listitem').filter((li) => li.classList.contains('reminder'));
    await vi.waitFor(() => expect(items().length).toBeGreaterThan(0));
    expect(items()[0].textContent).toMatch(/CRITICAL.*Expired: Ibuprofen/);
    expect(within(digest).getByText(/This week's category:/, { selector: 'p' }).textContent).toMatch(/1\. Food and Water/);
    await expectNoA11yViolations('digest');

    // Critical: the snooze offers no more than 3 days, and needs a reason.
    await u.click(within(digest).getByRole('button', { name: 'Snooze: Expired: Ibuprofen' }));
    const days = within(digest).getByLabelText('For how long') as HTMLSelectElement;
    expect([...days.options].map((o) => o.value)).toEqual(['1', '2', '3']);
    await u.click(within(digest).getByRole('button', { name: 'Snooze' }));
    expect((await within(digest).findByRole('alert')).textContent).toMatch(/short reason/);
    await u.type(within(digest).getByLabelText('Why (a few words)'), 'pharmacy closed');
    await u.click(within(digest).getByRole('button', { name: 'Snooze' }));
    await vi.waitFor(() => expect(within(digest).queryByText('Expired: Ibuprofen', { selector: 'strong' })).toBeNull());
    // Still listed, as snoozed.
    expect(within(digest).getByText(/Snoozed \(1\)/)).toBeTruthy();
    expect(within(digest).getByText(/Expired: Ibuprofen: until 2026-11-21 \(pharmacy closed\)/)).toBeTruthy();

    // A review can be marked done; a condition can't.
    expect(within(digest).queryByRole('button', { name: 'Mark done: Restock: Rice' })).toBeNull();
    await u.click(within(digest).getByRole('button', { name: "Mark done: This week's category: 1. Food and Water" }));
    await vi.waitFor(() => expect(within(digest).getByText(/category review is done/)).toBeTruthy());
  });

  it('a repeated snooze appears in Reports', async () => {
    const { b } = await start('dashboard', 'Dashboard', async (b) => {
      await b.api.snoozeReminder('reorder:p-y', 2, 'payday Friday');
      await b.api.snoozeReminder('reorder:p-y', 5, 'still waiting');
    });
    void b;
    flushSync(() => go('reports'));
    await screen.findByRole('heading', { name: 'Reports', level: 1 });
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Snoozes and lowered targets' }));
    const rep = await screen.findByRole('article', { name: 'Snoozes and lowered targets' });
    // Needs action first: the repeated snooze.
    await vi.waitFor(() => expect(within(rep).getByText(/"Restock: Rice" has been snoozed 2 times/)).toBeTruthy());
    const row = within(rep).getByText(/Restock: Rice/, { selector: 'th' }).closest('tr')!;
    expect(row.textContent).toMatch(/2026-11-18: still waiting; 2026-11-18: payday Friday/);
    await expectNoA11yViolations('reports');
  });

  it('a report can be starred in the menu or on the report, and favorites come first (batch G)', async () => {
    const { u } = await start('reports', 'Reports');
    const menu = screen.getByRole('navigation', { name: 'Choose a report' });
    expect(within(menu).getByText(/Star a report to keep it here/)).toBeTruthy();
    // On the report itself.
    const rep = await screen.findByRole('article', { name: 'Readiness dashboard' });
    const onReport = within(rep).getByRole('button', { name: 'Favorite: Readiness dashboard' });
    expect(onReport.getAttribute('aria-pressed')).toBe('false');
    await u.click(onReport);
    await vi.waitFor(() => expect(onReport.getAttribute('aria-pressed')).toBe('true'));
    const favs = within(menu).getByRole('list', { name: 'Favorites' });
    expect(within(favs).getByRole('button', { name: 'Readiness dashboard' })).toBeTruthy();
    // In the menu: star another; it joins the favorites in the order starred.
    const snooze = within(menu).getAllByRole('button', { name: 'Favorite: Snoozes and lowered targets' });
    await u.click(snooze[0]);
    await vi.waitFor(() => expect(within(favs).getAllByRole('button', { name: /^Favorite:/ })).toHaveLength(2));
    expect(within(favs).getAllByRole('button', { name: /^(?!Favorite)/ }).map((b) => b.textContent)).toEqual(['Readiness dashboard', 'Snoozes and lowered targets']);
    await expectNoA11yViolations('reports with favorites');
    // Unstar from the favorites list.
    await u.click(within(favs).getByRole('button', { name: 'Favorite: Readiness dashboard' }));
    await vi.waitFor(() => expect(within(favs).queryByRole('button', { name: 'Readiness dashboard' })).toBeNull());
    expect(onReport.getAttribute('aria-pressed')).toBe('false');
  });
});

describe('tasks', () => {
  it('a task is built, run with actual amounts, and its history shows the difference', async () => {
    const { u, b } = await start('tasks', 'Tasks', async (b) => {
      await b.api.createEntry({ name: 'Gasoline', categoryId: 'cat2', unit: 'gal' }, { quantity: 10, acquiredOn: '2026-11-01' } as never, []);
    });
    await u.click(await screen.findByRole('button', { name: 'Add a task' }));
    await u.type(screen.getByLabelText('Task'), 'Monthly generator test');
    // A skill family chosen by hand brings its reading list.
    await u.selectOptions(screen.getByLabelText('Add a skill family'), 'Fire, Heat and Light');
    expect(await screen.findByRole('button', { name: 'Open Carbon monoxide: never indoors in the Library' })).toBeTruthy();
    await u.click(screen.getByLabelText('Repeats on a schedule'));
    expect(screen.getByLabelText('Every (days)')).toBeTruthy();
    await u.clear(screen.getByLabelText('Next due'));
    await u.type(screen.getByLabelText('Next due'), '2026-11-15');
    await u.click(screen.getByRole('button', { name: 'Add a consumable it depletes' }));
    await u.clear(screen.getByLabelText('Planned amount'));
    await u.type(screen.getByLabelText('Planned amount'), '0.5');
    await u.type(screen.getByLabelText("If it isn't done (anti-vision)"), 'A dead generator the night the power fails');
    await expectNoA11yViolations('task form');
    await u.click(screen.getByRole('button', { name: 'Add task' }));

    const t = (await screen.findByText('Monthly generator test')).closest('li')!;
    // Due, so what failure looks like shows beside it.
    expect(t.textContent).toMatch(/If it isn't done: A dead generator the night the power fails/);
    expect(t.textContent).toMatch(/Depletes 0.5 containers · Gasoline/);
    expect(await within(t).findByRole('list', { name: 'Reading for Monthly generator test' })).toBeTruthy();
    await u.click(within(t).getByRole('button', { name: 'Run Monthly generator test' }));
    const actual = within(t).getByLabelText('Gasoline: depleted (containers)') as HTMLInputElement;
    expect(actual.value).toBe('0.5');
    await u.clear(actual);
    await u.type(actual, '0.75');
    await u.click(within(t).getByRole('button', { name: 'Post what was used' }));
    await vi.waitFor(async () => expect((await b.api.productDetail((await b.api.products())[0].id)).flow.onHand).toBe(9.25));

    const t2 = (await screen.findByText('Monthly generator test')).closest('li')!;
    expect(t2.textContent).toMatch(/Depletes 0.75 containers/); // the plan learned
    await u.click(within(t2).getByRole('button', { name: 'History of Monthly generator test' }));
    const hist = await within(t2).findByRole('table');
    expect(hist.textContent).toMatch(/0\.5.*0\.75.*\+0\.25/);
    await expectNoA11yViolations('tasks');
  });
});

describe('giving', () => {
  it('a gift from surplus waits for a head of household', async () => {
    const { u } = await start('giving', 'Giving', async (b) => {
      await b.api.savePerson(null, { name: 'Pat', headOfHousehold: true } as never);
      await b.api.createEntry({ name: 'Candles', categoryId: 'cat2' }, { quantity: 120, acquiredOn: '2026-11-01' } as never, []);
    });
    const floor = await screen.findByRole('region', { name: 'The 3-month floor' });
    expect(floor.textContent).toMatch(/Food on hand: 120 days/);
    await expectNoA11yViolations('giving');

    await u.click(screen.getByRole('button', { name: 'Give Candles from surplus' }));
    await u.type(screen.getByLabelText('Their name'), 'The Novaks');
    await u.clear(screen.getByLabelText(/How many/));
    await u.type(screen.getByLabelText(/How many/), '30');
    await u.click(screen.getByRole('button', { name: 'Record gift' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/below the 3-month floor/);
    await u.clear(screen.getByLabelText(/How many/));
    await u.type(screen.getByLabelText(/How many/), '20');
    await u.click(screen.getByRole('button', { name: 'Record gift' }));

    const pending = await screen.findByRole('region', { name: 'Waiting for approval' });
    expect((within(pending).getByLabelText('Approving as') as HTMLSelectElement).selectedOptions[0].textContent).toBe('Pat');
    await u.click(within(pending).getByRole('button', { name: /Approve: .* to The Novaks/ }));
    const rec = await screen.findByRole('region', { name: 'Giving record' });
    await vi.waitFor(() => expect(within(rec).getByText('Approved by Pat')).toBeTruthy());
  });

  it('a household member can be marked head of household', async () => {
    const { u } = await start('household', 'Household');
    await u.click(await screen.findByRole('button', { name: /Add a (household )?member/ }));
    expect(screen.getByLabelText('Head of household')).toBeTruthy();
  });
});

describe('household relationships', () => {
  it('one entry fills in both sides; adopted and care are noted', async () => {
    const { u } = await start('household', 'Household', async (b) => {
      await b.api.savePerson(null, { name: 'Kaia', sex: 'female' } as never);
      await b.api.savePerson(null, { name: 'Felix', sex: 'male' } as never);
      await b.api.savePerson(null, { name: 'Clara', sex: 'female' } as never);
      await b.api.savePerson(null, { name: 'Grandma', sex: 'female' } as never);
    });
    await u.click(await screen.findByRole('button', { name: 'Add a household member' }));
    await u.type(screen.getByLabelText('Name'), 'Jacob');
    await u.selectOptions(screen.getByLabelText('Sex'), 'male');
    await u.selectOptions(screen.getByLabelText('Jacob is … to Kaia'), 'husband');
    await u.selectOptions(screen.getByLabelText('Jacob is … to Felix'), 'father');
    await u.selectOptions(screen.getByLabelText('Jacob is … to Clara'), 'father');
    const clara = screen.getByRole('group', { name: 'Relationship to Clara' });
    await u.click(within(clara).getByLabelText('Adopted'));
    await u.selectOptions(screen.getByLabelText('Jacob is … to Grandma'), 'son');
    await expectNoA11yViolations('relationships');
    await u.click(screen.getByRole('button', { name: 'Save' }));

    const jacob = (await screen.findByRole('heading', { name: 'Jacob', level: 2 })).closest('section')!;
    await vi.waitFor(() => expect(jacob.textContent).toMatch(/Husband to Kaia · Father to Felix, Clara \(adopted\) · Son to Grandma/));
    const kaia = screen.getByRole('heading', { name: 'Kaia', level: 2 }).closest('section')!;
    expect(kaia.textContent).toMatch(/Wife to Jacob/);
    const aureliaCard = screen.getByRole('heading', { name: 'Clara', level: 2 }).closest('section')!;
    expect(aureliaCard.textContent).toMatch(/Daughter to Jacob \(adopted\)/);
    const grandma = screen.getByRole('heading', { name: 'Grandma', level: 2 }).closest('section')!;
    expect(grandma.textContent).toMatch(/Mother to Jacob/);

    // Needs ongoing care.
    await u.click(within(grandma).getByRole('button', { name: 'Edit profile' }));
    await u.click(screen.getByLabelText('Needs ongoing care'));
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(screen.getByRole('heading', { name: 'Grandma', level: 2 }).closest('section')!.textContent).toMatch(/Needs ongoing care/));
  });
});

describe('parents (walk-through F29, author, 2026-12-08)', () => {
  it('a child with no parent recorded is asked, and ticking the parents fills in both sides', async () => {
    const { u } = await start('household', 'Household', async (b) => {
      await b.api.savePerson(null, { name: 'Kaia', sex: 'female' } as never);
      await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
      const felix = await b.api.savePerson(null, { name: 'Felix', sex: 'male', birthDate: '2018-04-01' } as never);
      (b.api as unknown as { setAge: (id: string, y: number) => void }).setAge(felix as string, 8);
    });
    const card = (await screen.findByRole('heading', { name: 'Felix', level: 2 })).closest('section')!;
    expect(within(card).getByText(/Who are Felix's parents?/)).toBeTruthy();
    await u.click(within(card).getByRole('button', { name: 'Edit Felix' }));
    const q = screen.getByRole('group', { name: "Who are Felix's parents?" });
    await u.click(within(q).getByLabelText('Kaia'));
    await u.click(within(q).getByLabelText('Jacob'));
    expect((screen.getByLabelText('Felix is … to Jacob') as HTMLSelectElement).value).toBe('son');
    await expectNoA11yViolations('parents');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    const after = (await screen.findByRole('heading', { name: 'Felix', level: 2 })).closest('section')!;
    await vi.waitFor(() => expect(after.textContent).toMatch(/Son to Kaia, Jacob/));
    expect(after.textContent).not.toMatch(/Who are Felix's parents/);
  });
});

describe('profile tags and skills', () => {
  it('tags are entered with commas, suggest what is used, and catch near-duplicates', async () => {
    const { u, b } = await start('household', 'Household', async (b) => {
      await b.api.savePerson(null, { name: 'Kaia', allergies: 'Peanuts' } as never);
    });
    await u.click(await screen.findByRole('button', { name: 'Add a household member' }));
    await u.type(screen.getByLabelText('Name'), 'Jacob');
    const allergies = screen.getByLabelText('Allergies (food and drug)');
    // The note under the field.
    expect(document.getElementById('p-all-h')!.textContent).toMatch(/Separate tags with commas\. Use tags as needed, and choose an existing tag when one fits/);
    // "peanut" looks like the "Peanuts" Kaia already has: the field asks.
    await u.type(allergies, 'peanut,');
    const ask = await screen.findByRole('alert');
    expect(ask.textContent).toMatch(/“peanut” looks like “Peanuts”/);
    await u.click(within(ask).getByRole('button', { name: 'Use “Peanuts”' }));
    // A starter suggestion, by click.
    await u.type(allergies, 'ses');
    await u.click(screen.getByRole('button', { name: 'Add tag Sesame' }));
    // A genuinely new tag.
    await u.type(allergies, 'Kiwi{Enter}');
    expect(screen.getByRole('list', { name: 'Allergies (food and drug): current tags' }).textContent).toMatch(/Peanuts.*Sesame.*Kiwi/);
    await u.click(screen.getByRole('button', { name: 'Remove tag Kiwi' }));
    await u.type(screen.getByLabelText('Hobbies'), 'Fishing, Knitting,');
    await expectNoA11yViolations('tags');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(async () => expect((await b.api.household()).find((p) => p.name === 'Jacob')?.allergies).toBe('Peanuts, Sesame'));
    const jacob = (await screen.findByRole('heading', { name: 'Jacob', level: 2 })).closest('section')!;
    expect(jacob.textContent).toMatch(/Allergies:\s*Peanuts\s*Sesame/);
    expect(jacob.textContent).toMatch(/Hobbies:\s*Fishing\s*Knitting/);

    // Skills live on the Skills screen; the profile links there (audit P2).
    expect(within(jacob).getByRole('button', { name: 'Skills: 0 for Jacob on the Skills screen. Open it.' })).toBeTruthy();

    // Reports: strengths from hobbies.
    flushSync(() => go('reports'));
    const rep = await screen.findByRole('region', { name: 'Household strengths' });
    await vi.waitFor(() => expect(within(rep).getByText('Foraging and fieldcraft').closest('tr')!.textContent).toMatch(/Jacob/));
    expect(rep.textContent).toMatch(/Nobody brings yet:.*Power and machines/);
  });

  it('the skills library can be browsed and filtered for review', async () => {
    const { u } = await start('skills', 'Skills');
    const lib = await screen.findByRole('region', { name: 'Skills and hobbies library' });
    await vi.waitFor(() => expect(lib.textContent).toMatch(/Draft, needs review/));
    await u.selectOptions(within(lib).getByLabelText('Kind'), 'hobby');
    await u.selectOptions(within(lib).getByLabelText('Way of thinking'), 'N');
    const rows = within(lib).getAllByRole('row').slice(1);
    expect(rows.map((r) => r.querySelector('th')!.textContent)).toEqual(['Fishing']);
    await expectNoA11yViolations('library');
  });

  it('each skill says what it is and how to start, and Read opens the book (author, 2026-12-01)', async () => {
    const { u } = await start('skills', 'Skills');
    const lib = await screen.findByRole('region', { name: 'Skills and hobbies library' });
    // The search finds a skill by what it is, not only by its name.
    await u.type(await within(lib).findByLabelText('Search'), 'injuries');
    const row = within(lib).getAllByRole('row')[1];
    expect(row.textContent).toMatch(/First aid.*Treating injuries and sudden illness until help arrives./);
    await u.click(within(row).getByText('How to start'));
    expect(row.textContent).toMatch(/Take a Red Cross or community first aid course/);
    await u.click(within(row).getByRole('button', { name: 'FM 4-25.11 First Aid' }));
    expect(await screen.findByRole('heading', { name: 'Library', level: 1 })).toBeTruthy();
  });
});
