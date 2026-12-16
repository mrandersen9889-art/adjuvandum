/**
 * Phase 5 screen: Relationships. Done when searching a skill lists every
 * person who has it, and availability changes by scenario. The rules
 * themselves are checked in src-tauri (people/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within, fireEvent } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function start() {
  const b = useBackend('unlocked');
  const jacob = await b.api.savePerson(null, { name: 'Jacob', sex: 'male' } as never);
  const kaia = await b.api.savePerson(null, { name: 'Kaia', sex: 'female' } as never);
  await b.api.savePersonSkill({ personId: kaia, skill: 'First aid', level: 2 });
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('relationships'));
  await screen.findByRole('heading', { name: 'Relationships', level: 1 });
  return { u, b, jacob, kaia };
}

describe('Relationships', () => {
  it('adds a neighbor with skills, tools, a relationship and help, all by keyboard-reachable controls', async () => {
    const { u } = await start();
    await screen.findByText(/No one yet/);
    await expectNoA11yViolations('relationships, empty');

    await u.click(screen.getByRole('button', { name: 'Add a person' }));
    await screen.findByRole('heading', { name: 'Add a person', level: 2 });
    await u.click(screen.getByRole('button', { name: 'Add person' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/needs a name/);
    await u.type(screen.getByLabelText('Name'), 'Ruth');
    await u.selectOptions(screen.getByLabelText('Tier (closest first)'), 'Neighbors');
    await u.type(screen.getByLabelText('Distance (miles)'), '1.5');
    await u.type(screen.getByLabelText('Radio (call sign or channel)'), 'GMRS 17');
    await u.click(screen.getByRole('button', { name: 'Add person' }));
    await screen.findByRole('heading', { name: 'Ruth', level: 2 });
    // Travel time is estimated from the distance until it's entered.
    expect(screen.getByText(/About 38 min \(estimate, 2\.4 mph\)/)).toBeTruthy();
    expect(screen.getByText(/Until they agree, keep no more than their name/)).toBeTruthy();
    expect(screen.getByText(/May we keep your contact details/)).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Take Ruth in' })).toBeTruthy();

    // Neighbor to everyone; a family role needs one person.
    await u.selectOptions(screen.getByLabelText('Ruth is'), 'Uncle');
    expect(screen.getByText(/A family relationship belongs to one person/)).toBeTruthy();
    await u.selectOptions(screen.getByLabelText('Ruth is'), 'Neighbor');
    await u.click(screen.getByRole('button', { name: 'Set relationship' }));
    const rel = screen.getByRole('region', { name: 'How we know them' });
    await vi.waitFor(() => expect(within(rel).getAllByRole('listitem').map((li) => li.textContent)).toEqual([
      expect.stringMatching(/Ruth is neighbor to Jacob/), expect.stringMatching(/Ruth is neighbor to Kaia/),
    ]));

    await u.type(screen.getByLabelText('Skill'), 'First aid');
    await u.selectOptions(screen.getByLabelText('Level'), 'Can teach');
    await u.click(screen.getByRole('button', { name: 'Add skill' }));
    await screen.findByText(/First aid: Can teach/);

    await u.type(screen.getByLabelText('Tool or resource'), 'Hand-pump well');
    await u.click(screen.getByRole('checkbox', { name: 'Water' }));
    await u.click(screen.getByRole('button', { name: 'Add tool or resource' }));
    await screen.findByText(/serves water/);

    await u.type(screen.getByLabelText('What'), 'Firewood');
    // Hours is a number field: logging with hours once failed with "v.trim is not a function".
    await u.type(screen.getByLabelText('Hours (optional)'), '2');
    await u.click(screen.getByRole('button', { name: 'Log help' }));
    await screen.findByText(/We gave Firewood \(2 h\)/);
    expect(screen.getByRole('group', { name: 'Consent' })).toBeTruthy();
    await expectNoA11yViolations('a contact');
    expectAllControlsFocusable();

    await u.click(screen.getByRole('button', { name: 'Back to the list' }));
    const list = await screen.findByRole('region', { name: 'People outside the household' });
    expect(within(list).getByRole('heading', { name: 'Neighbors', level: 3 })).toBeTruthy();
    expect(within(list).getByText(/1.5 mi · 38 min on foot · 3 min by car/)).toBeTruthy();
  });

  it('searching a skill lists every person who has it, best level first; a need finds tools that serve it', async () => {
    const { u, b } = await start();
    const ruth = await b.api.saveContact(null, { name: 'Ruth', circleId: 'c3', consent: true });
    await b.api.savePersonSkill({ personId: ruth, skill: 'First aid', level: 4 });
    await b.api.saveResource(null, { personId: ruth, name: 'Hand-pump well', serves: ['water'] });
    // Re-render the list with the new contact.
    flushSync(() => go('dashboard'));
    flushSync(() => go('relationships'));
    await screen.findByRole('heading', { name: 'Relationships', level: 1 });

    await u.type(await screen.findByLabelText(/Name, trade, skill, tool/), 'first aid');
    await u.click(screen.getByRole('button', { name: 'Find' }));
    const found = await screen.findByRole('list', { name: 'People found' });
    const items = within(found).getAllByRole('listitem').map((li) => li.textContent ?? '');
    expect(items).toHaveLength(2);
    expect(items[0]).toMatch(/Ruth.*Neighbors.*Skill: First aid \(Can teach\)/);
    expect(items[1]).toMatch(/Kaia.*Household.*Skill: First aid \(Practiced\)/);

    await u.clear(screen.getByLabelText(/Name, trade, skill, tool/));
    await u.type(screen.getByLabelText(/Name, trade, skill, tool/), 'water');
    await u.click(screen.getByRole('button', { name: 'Find' }));
    await vi.waitFor(() => expect(within(screen.getByRole('list', { name: 'People found' })).getByText(/Has: Hand-pump well/)).toBeTruthy());
  });

  it('availability changes by scenario, and only "likely" is counted on', async () => {
    const { u, b, jacob } = await start();
    const ann = await b.api.saveContact(null, { name: 'Ann', circleId: 'c2', trade: 'Nurse', consent: true });
    await b.api.setAvailability(ann, 'default', 'likely', null);
    await b.api.setAvailability(ann, 'pandemic', 'no', 'on hospital duty');
    await b.api.setAvailability(jacob, 'default', 'likely', null);
    flushSync(() => go('dashboard'));
    flushSync(() => go('relationships'));
    await screen.findByRole('heading', { name: 'Relationships', level: 1 });

    const region = await screen.findByRole('region', { name: 'Who is available' });
    await vi.waitFor(() => expect(within(region).getByRole('status').textContent).toMatch(/counts on 2 people.*Jacob.*Ann|counts on 2 people.*Ann.*Jacob/));
    await u.selectOptions(within(region).getByLabelText('Scenario'), 'Pandemic');
    await vi.waitFor(() => expect(within(region).getByRole('status').textContent).toMatch(/counts on 1 person in this scenario: Jacob/));
    expect(within(region).getByText('on hospital duty')).toBeTruthy();
    expect(within(region).getByText(/nurse or doctor may be on hospital duty/)).toBeTruthy();

    // Rating Kaia "likely" here counts her; "unsure" does not (one scale with Would they show up?, F24).
    await u.selectOptions(within(region).getByLabelText("Kaia's availability"), 'Likely');
    await vi.waitFor(() => expect(within(region).getByRole('status').textContent).toMatch(/counts on 2 people/));
    await u.selectOptions(within(region).getByLabelText("Kaia's availability"), 'Unsure');
    await vi.waitFor(() => expect(within(region).getByRole('status').textContent).toMatch(/counts on 1 person/));
    await expectNoA11yViolations('availability');
  });
});

describe('the network on a contact (Phase 8)', () => {
  it('records trust, a person or an organization, groups and who they know', async () => {
    const { u, b } = await start();
    const tom = await b.api.saveContact(null, { name: 'Tom', circleId: 'c4', consent: true });
    // Back to the list, so it shows Tom too.
    flushSync(() => go('dashboard'));
    flushSync(() => go('relationships'));
    await u.click(await screen.findByRole('button', { name: 'Add a person' }));
    await u.type(screen.getByLabelText('Name'), 'Douglas County Emergency Management');
    await u.selectOptions(screen.getByLabelText('A person or an organization'), 'An organization');
    // An organization has a kind, not a sex.
    expect(screen.queryByLabelText('Sex (words relationships)')).toBeNull();
    await u.selectOptions(screen.getByLabelText('Kind of organization'), 'Emergency services (fire, police, EMS, emergency management)');
    await u.selectOptions(screen.getByLabelText('Would they show up in a crisis?'), 'Likely');
    await u.click(screen.getByRole('button', { name: 'Add person' }));
    await screen.findByRole('heading', { name: 'Douglas County Emergency Management', level: 2 });
    const saved = (await b.api.contacts()).find((c) => c.name.startsWith('Douglas'))!;
    expect([saved.contactKind, saved.orgKind, saved.trust]).toEqual(['organization', 'emergency_services', 'likely']);

    // A new group, made and joined in one step; then a single "knows" link.
    const net = screen.getByRole('region', { name: 'Groups and who they know' });
    await u.type(within(net).getByLabelText('Or a new group'), 'Douglas County CERT');
    await u.click(within(net).getByRole('button', { name: 'Create and add' }));
    expect(await within(net).findByRole('list', { name: /groups$/ })).toBeTruthy();
    expect(within(net).getByText(/Douglas County CERT/)).toBeTruthy();
    await u.selectOptions(within(net).getByLabelText(/also knows/), 'Tom');
    expect(await within(net).findByText(/Knows Tom/)).toBeTruthy();
    expect((await b.api.personDetail(tom)).knows.map((k) => k.name)).toEqual(['Douglas County Emergency Management']);
    await expectNoA11yViolations('contact network fields');
    await u.click(within(net).getByRole('button', { name: /Remove the link between .* and Tom/ }));
    await vi.waitFor(() => expect(within(net).queryByText(/Knows Tom/)).toBeNull());
    // Someone not listed: a lighter entry, in the outer tier, linked to this contact (batch A).
    await u.click(within(net).getByRole('button', { name: /knows someone not listed/ }));
    const q = within(net).getByRole('group', { name: /knows someone not listed/ });
    await u.type(within(q).getByLabelText('Name'), 'Bob the welder');
    await u.type(within(q).getByLabelText('Trade or profession'), 'Welder');
    await u.type(within(q).getByLabelText('Skills (separate with commas)'), 'Welding, Small engine repair');
    await u.click(within(q).getByRole('button', { name: 'Add them' }));
    expect(await within(net).findByText(/Knows Bob the welder/)).toBeTruthy();
    const bob = (await b.api.contacts()).find((c) => c.name === 'Bob the welder')!;
    expect([bob.circle, bob.trade, bob.skills.map((x) => x.skill)]).toEqual(['Parish, town and civic', 'Welder', ['Welding', 'Small engine repair']]);
  });
});

describe('the Social Map (2026-11-23)', () => {
  it('draws the tiers as rings, hides indirect ties behind a toggle, turns back time, remembers places and opens profiles', async () => {
    const { u, b } = await start();
    const ann = await b.api.saveContact(null, { name: 'Ann', circleId: 'c7', trust: 'yes', consent: true } as never);
    await b.api.saveContact(null, { name: "St. Mary's", circleId: 'c4', trust: 'likely', contactKind: 'organization', consent: true } as never);
    await b.api.quickContact({ name: 'Bob', metThrough: ann });
    const fake = b.api as unknown as {
      setTierHistory: (id: string, s: { circleId: string; fromOn: string }[]) => void; mapPositions: () => Record<string, [number, number]>; markDied: (id: string, on: string) => void;
    };
    fake.setTierHistory(ann, [{ circleId: 'c4', fromOn: '2026-09-01' }, { circleId: 'c7', fromOn: '2026-11-10' }]);
    // A friend of the whole household: his tie is drawn to each member.
    const craig = await b.api.saveContact(null, { name: 'Craig', circleId: 'c6', trust: 'likely', consent: true } as never);
    await b.api.setContactRelation(craig, null, 'friend');
    // Grandpa died on 2026-11-05; he knew Ann.
    const gramps = await b.api.saveContact(null, { name: 'Grandpa', circleId: 'c2', consent: true } as never);
    await b.api.setKnows(gramps, ann, true);
    fake.markDied(gramps, '2026-11-05');
    flushSync(() => go('dashboard'));
    flushSync(() => go('relationships'));
    await u.click(await screen.findByRole('button', { name: 'Open the Social Map' }));
    await screen.findByRole('heading', { name: 'Social Map', level: 1 });
    const map = await screen.findByRole('group', { name: /^The circles as of/ });
    expect(within(map).getByRole('button', { name: /^Ann, Close friends; would they show up: yes/ })).toBeTruthy();
    expect(within(map).getByRole('button', { name: /^St\. Mary's, organization, Parish, town and civic/ })).toBeTruthy();
    expect(within(map).getByRole('button', { name: 'Jacob, Household' })).toBeTruthy();
    expect(within(map).getByText(/Microsystem: the home and the people of daily life/)).toBeTruthy();
    // Indirect ties wait behind the toggle.
    expect(within(map).queryByRole('button', { name: /^Bob,/ })).toBeNull();
    await u.click(screen.getByLabelText(/Show people known only through someone/));
    expect(within(map).getByRole('button', { name: /^Bob, .*known through someone/ })).toBeTruthy();
    await expectNoA11yViolations('social map');

    // Pointing to someone lights them and everyone they know, and the card lists who they know.
    await u.hover(within(map).getByRole('button', { name: /^Ann, Close friends/ }));
    const card = screen.getByRole('complementary', { name: 'About this person' });
    expect(within(card).getByRole('heading', { name: 'Ann' })).toBeTruthy();
    expect(card.textContent).toMatch(/Knows: Bob/);
    expect(within(map).getByRole('button', { name: /^St\. Mary's/ }).getAttribute('class')).toMatch(/\bdim\b/);
    expect(within(map).getByRole('button', { name: /^Bob,/ }).getAttribute('class')).not.toMatch(/\bdim\b/);
    await u.unhover(within(map).getByRole('button', { name: /^Ann, Close friends/ }));
    // Craig's tie runs to Jacob and to Kaia, not to the center; the card names them.
    expect(map.querySelectorAll('line.tie').length).toBe(4); // Ann, St. Mary's, and Craig twice
    await u.hover(within(map).getByRole('button', { name: /^Craig, Friends/ }));
    expect(card.textContent).toMatch(/In the household: Jacob, Kaia/);
    // Connect Craig to Ann from the card, then remove it.
    await u.selectOptions(within(card).getByLabelText('Craig also knows'), 'Ann');
    await u.click(within(card).getByRole('button', { name: 'Connect' }));
    await vi.waitFor(async () => expect((await b.api.personDetail(craig)).knows.map((k) => k.name)).toEqual(['Ann']));
    await u.click(await within(card).findByRole('button', { name: 'Remove the link between Craig and Ann' }));
    await vi.waitFor(async () => expect((await b.api.personDetail(craig)).knows).toEqual([]));
    // Grandpa has died: gone today, there before his death date.
    expect(within(map).queryByRole('button', { name: /^Grandpa/ })).toBeNull();

    // The chronosystem: back to the first day recorded, Ann was in the outer tier, and the others weren't known yet.
    const slider = screen.getByLabelText(/Chronosystem: the circles as of/) as HTMLInputElement;
    await fireEvent.input(slider, { target: { value: '0' } });
    expect(slider.getAttribute('aria-valuetext')).toBe('2026-09-01');
    expect(within(map).getByRole('button', { name: /^Ann, Parish, town and civic/ })).toBeTruthy();
    expect(within(map).queryByRole('button', { name: 'Jacob, Household' })).toBeNull();
    // 2026-11-03 (63 days on): Grandpa is still with us.
    await fireEvent.input(slider, { target: { value: '63' } });
    expect(slider.getAttribute('aria-valuetext')).toBe('2026-11-03');
    expect(within(map).getByRole('button', { name: /^Grandpa, Extended family.*died 2026-11-05/ })).toBeTruthy();
    within(map).getByRole('button', { name: /^Grandpa/ }).focus();
    expect(await within(card).findByText(/Died 2026-11-05/)).toBeTruthy();
    expect(card.textContent).toMatch(/Knows: Ann/);
    await fireEvent.input(slider, { target: { value: slider.max } });

    // Move Ann by keyboard; the place is remembered until Tidy up.
    const annNode = within(map).getByRole('button', { name: /^Ann, Close friends/ });
    annNode.focus();
    await u.keyboard('{ArrowRight}');
    await vi.waitFor(() => expect(fake.mapPositions()[ann]).toBeTruthy());
    await u.click(screen.getByRole('button', { name: 'Tidy up' }));
    await vi.waitFor(() => expect(fake.mapPositions()[ann]).toBeUndefined());

    // Enter opens the profile.
    within(await screen.findByRole('group', { name: /^The circles as of/ })).getByRole('button', { name: /^Ann, Close friends/ }).focus();
    await u.keyboard('{Enter}');
    await screen.findByRole('heading', { name: 'Relationships', level: 1 });
    expect(await screen.findByRole('heading', { name: 'Ann', level: 2 })).toBeTruthy();
  });
});
