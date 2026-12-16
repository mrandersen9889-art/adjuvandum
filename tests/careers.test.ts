/**
 * Careers and Welcome and Orientation (2026-11-23): a career from the O*NET
 * search leads to roles, transferable skills (suggested, with Add), goals and
 * tasks; a household member takes up a role; specialties are shared; ages 4
 * and 5 get chores; contacts get the same career fields. The matching itself
 * is checked in src-tauri (careers/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

describe('Career and work, and what they bring', () => {
  it('a nurse is a medic: take it up, add a transferable skill, create a goal and a task, share a specialty', async () => {
    const b = useBackend('unlocked');
    const kaia = await b.api.savePerson(null, { name: 'Kaia', sex: 'female', birthDate: '1990-06-01' } as never);
    await b.api.savePerson(null, { name: 'Felix', sex: 'male', birthDate: '2021-06-01' } as never);
    await b.api.savePerson(null, { name: 'Baby', sex: 'female', birthDate: '2024-06-01' } as never);
    await b.api.savePersonSkill({ personId: kaia, skill: 'Water purification', level: 3 });
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('household'));
    await screen.findByRole('heading', { name: 'Household', level: 1 });

    // Search O*NET by an alternate title; choose; add.
    const cw = await screen.findByRole('region', { name: 'Kaia: career and work' });
    await u.type(within(cw).getByLabelText('Career or job title'), 'rn');
    await u.click(await within(cw).findByRole('button', { name: 'Registered Nurses (as "RN")' }));
    await u.click(within(cw).getByRole('button', { name: 'Add' }));
    expect(await within(cw).findByText('Registered Nurses')).toBeTruthy();
    expect(within(cw).getByText(/current · interests Social, Investigative, Conventional/)).toBeTruthy();
    // No organizations yet: the employer field says where to add one.
    expect(within(cw).getByText(/No organizations yet/)).toBeTruthy();

    // What she brings: the medic role, with why.
    const wb = await screen.findByRole('region', { name: 'What Kaia brings' });
    expect(await within(wb).findByText('Medic', { selector: 'strong' })).toBeTruthy();
    expect(within(wb).getByText(/From Registered Nurses: patient, nurse, health/)).toBeTruthy();
    expect(within(wb).getByText('Social, Investigative, Conventional')).toBeTruthy();
    await u.click(within(wb).getByRole('button', { name: 'Take up the role of Medic for Kaia' }));
    const wb2 = await screen.findByRole('region', { name: 'What Kaia brings' });
    expect(await within(wb2).findByText('Taken up')).toBeTruthy();
    // Goal (new ground) and task (upkeep).
    await u.click(within(wb2).getByRole('button', { name: 'Create Goal: Earn or renew a first aid and CPR certificate' }));
    await vi.waitFor(async () => expect((await b.api.goals()).map((g) => g.title)).toContain('Earn or renew a first aid and CPR certificate'));
    const wb3 = await screen.findByRole('region', { name: 'What Kaia brings' });
    await u.click(await within(wb3).findByRole('button', { name: 'Create Task: Monthly: check the first-aid kits and expiry dates' }));
    await vi.waitFor(async () => expect((await b.api.tasks()).map((t) => t.name)).toContain('Monthly: check the first-aid kits and expiry dates'));
    // A transferable skill: suggested, then added at Practiced.
    const wb4 = await screen.findByRole('region', { name: 'What Kaia brings' });
    await u.click(await within(wb4).findByRole('button', { name: 'Add Wound care for Kaia' }));
    await vi.waitFor(async () => expect((await b.api.personSkills()).find((s) => s.skill === 'Wound care')?.level).toBe(2));
    // Share your specialty: a goal that counts itself.
    const wb5 = await screen.findByRole('region', { name: 'What Kaia brings' });
    await u.click(await within(wb5).findByRole('button', { name: 'Create Goal: Share water purification: give 1 other a working knowledge' }));
    await vi.waitFor(async () => {
      const g = (await b.api.goals()).find((x) => x.title.startsWith('Share water purification'));
      expect([g?.measure, g?.targetAmount, g?.targetUnit]).toEqual([`share:Water purification|${kaia}`, 1, 'people']);
    });
    // Felix is 5: chores to encourage, no roles.
    const felix = await screen.findByRole('region', { name: 'What Felix brings' });
    expect(within(felix).getByText(/Chores to encourage/)).toBeTruthy();
    expect(within(felix).queryByRole('button', { name: /Take up/ })).toBeNull();
    // Under 4: the age is shown, so a wrong birth date is easy to spot.
    const baby = await screen.findByRole('region', { name: 'What Baby brings' });
    expect(within(baby).getByText(/Baby is 2: too young for a role/)).toBeTruthy();
    await expectNoA11yViolations('household with careers');
  });

  it('a contact gets a career with an employer (an organization), and roles they could help with', async () => {
    const b = useBackend('unlocked');
    await b.api.savePerson(null, { name: 'Jacob', sex: 'male', birthDate: '1985-01-01' } as never);
    const craig = await b.api.saveContact(null, { name: 'Craig', circleId: 'c7', consent: true } as never);
    await b.api.saveContact(null, { name: 'County Hospital', circleId: 'c4', contactKind: 'organization', consent: true } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('relationships'));
    await u.click(await screen.findByRole('button', { name: /^Craig/ }));
    const cw = await screen.findByRole('region', { name: 'Craig: career and work' });
    await u.type(within(cw).getByLabelText('Career or job title'), 'nurse');
    await u.click(await within(cw).findByRole('button', { name: 'Registered Nurses' }));
    await u.selectOptions(within(cw).getByLabelText('Employer (an organization)'), 'County Hospital');
    await u.click(within(cw).getByRole('button', { name: 'Add' }));
    expect(await within(cw).findByText(/at County Hospital/)).toBeTruthy();
    // A contact's roles show what they could help with; no "Take up" (roles are taken by the household).
    const wb = await screen.findByRole('region', { name: 'What Craig brings' });
    expect(await within(wb).findByText('Medic', { selector: 'strong' })).toBeTruthy();
    expect(within(wb).queryByRole('button', { name: /Take up/ })).toBeNull();
    // Free text is kept in their own words.
    await u.type(within(cw).getByLabelText('Career or job title'), 'Beekeeper');
    await u.click(within(cw).getByRole('button', { name: 'Add in my own words' }));
    expect(await within(cw).findByText(/in their own words/)).toBeTruthy();
    expect((await b.api.whatTheyBring(craig)).careers.map((c) => c.title)).toEqual(['Registered Nurses', 'Beekeeper']);
    await expectNoA11yViolations('contact with careers');
  });

  it("the Social Map links to the Welcome and Orientation report", async () => {
    useBackend("unlocked");
    const u = userEvent.setup();
    render(App);
    await screen.findByRole("heading", { name: "Dashboard", level: 1 });
    flushSync(() => go("socialmap"));
    await u.click(await screen.findByRole("button", { name: "Welcome and Orientation report" }));
    expect(await screen.findByRole("article", { name: "Welcome and Orientation" })).toBeTruthy();
  });
});
