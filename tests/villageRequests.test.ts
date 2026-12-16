/**
 * Phase 9, stage 2: Village › Requests. Posting a need to a chosen household (both
 * deciders agree), seeing who can fill it, answering another household's urgent need,
 * and closing our own. Signatures, matching and the group relay are tested in Rust
 * (src-tauri/src/community/tests.rs).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, villagePart } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { FAKE_PEER_WORDS } from './communityFake';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function setUp() {
  const b = useBackend('unlocked');
  const john = await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
  const mary = await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
  await b.api.communityCreate('Smith, Elm St.', null);
  await b.api.communityPair('E:\their card', FAKE_PEER_WORDS, [john, mary] as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('community'));
  await screen.findByRole('heading', { name: 'Village and Barter', level: 1 });
  await villagePart(u, 'Requests');
  await screen.findByRole('heading', { name: 'Post a need or an offer' });
  return { b, u };
}

describe('Village requests', () => {
  it('posts a need to a chosen household only when both agree, then shows the match', async () => {
    const { b, u } = await setUp();
    await u.type(screen.getByLabelText('What we need'), 'Water for 4 people, 3 days');
    await u.selectOptions(screen.getByLabelText('Lifeline it touches (for matching)'), 'food_water_shelter');
    await u.click(screen.getByLabelText('Urgent'));
    await u.click(screen.getByLabelText('Jones, Oak Ave.'));
    const box = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(screen.getByRole('button', { name: 'Post it' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/Both John and Mary need to agree/);
    await u.click(within(box).getByLabelText('Mary agrees'));
    await u.click(screen.getByRole('button', { name: 'Post it' }));
    expect((await screen.findAllByText(/goes to that household with your next Swap news/)).length).toBeGreaterThan(0);
    const ours = screen.getByRole('region', { name: 'Ours' });
    expect(within(ours).getByText(/Water for 4 people, 3 days/)).toBeTruthy();
    expect(within(ours).getByText(/To Jones, Oak Ave\./)).toBeTruthy();

    // News arrives: Jones needs something, and said they can help with ours.
    (b.api as never as { _theirNeed: (w: string) => void })._theirNeed('Insulin cooler');
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await villagePart(u, 'Requests');
    const theirs = await screen.findByRole('region', { name: 'From other households' });
    expect(within(theirs).getByText('Urgent')).toBeTruthy();
    expect(within(theirs).getByText(/is sound \(20 days\)/)).toBeTruthy();
    await u.click(within(theirs).getByRole('button', { name: 'We can help' }));
    expect(await within(theirs).findByText(/You said you can help/)).toBeTruthy();
    const ours2 = screen.getByRole('region', { name: 'Ours' });
    expect(within(ours2).getByRole('cell', { name: 'Said so' })).toBeTruthy();
    await expectNoA11yViolations('village requests');

    await u.click(within(ours2).getByRole('button', { name: 'It is filled: close it' }));
    expect(await within(screen.getByRole('region', { name: 'Ours' })).findByText(/Closed 2026-11-25/)).toBeTruthy();
  });
});
