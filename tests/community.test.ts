/**
 * Phase 9, stage 1: the Community screen. Making the household's identity and its
 * six words; pairing only with the right words and both spouses agreeing; what is
 * shared; the courier stick; the aid ledger; and a missing spouse passing the
 * decision on. The cryptography and the rules themselves are tested in Rust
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
import type { NearbyEvent } from '../src/lib/api';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

async function setUp() {
  const b = useBackend('unlocked');
  const john = await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
  const mary = await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('community'));
  await screen.findByRole('heading', { name: 'Village and Barter', level: 1 });
  return { b, u, john, mary };
}

async function makeIdentity(u: ReturnType<typeof userEvent.setup>) {
  await u.type(await screen.findByLabelText('Household name'), 'Smith, Elm St.');
  await u.click(screen.getByRole('button', { name: "Make this household's identity" }));
  // Simple mode opens on "Start here"; the words are under This household.
  await screen.findByRole('heading', { name: 'What would you like to do?' });
  await villagePart(u, 'This household');
  await screen.findByRole('heading', { name: 'Say these words to the other household' });
  return screen.getByText('maple').parentElement!;
}

describe('Community', () => {
  it('makes the household identity and shows its six words', async () => {
    const { u } = await setUp();
    expect(screen.getByText(/Nothing is shared until you turn it on/)).toBeTruthy();
    const words = await makeIdentity(u);
    // Six words, plainly, with no numbers among them.
    expect(words.textContent!.trim().split(/\s+/)).toEqual(['maple', 'river', 'quilt', 'harbor', 'cider', 'lantern']);
    expect(screen.getByText('K7QM-2XRA-9TBC')).toBeTruthy();
    expect(screen.getByText(/John and Mary\. Both spouses agree together\./)).toBeTruthy();
    await expectNoA11yViolations('community: this household');
  });

  it('pairs only with the right words and both names ticked, then shares and sends', async () => {
    const { u } = await setUp();
    await makeIdentity(u);
    await villagePart(u, 'Paired households');
    await u.click(screen.getByRole('button', { name: 'Open their card…' }));
    await u.type(screen.getByLabelText('Their six words'), 'wrong words entirely');
    await u.click(screen.getByRole('button', { name: 'Pair' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/do not match/);

    await u.clear(screen.getByLabelText('Their six words'));
    await u.type(screen.getByLabelText('Their six words'), FAKE_PEER_WORDS);
    const pairBox = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(pairBox).getByLabelText('John agrees'));
    await u.click(screen.getByRole('button', { name: 'Pair' }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/Both John and Mary need to agree/);
    await u.click(within(pairBox).getByLabelText('Mary agrees'));
    await u.click(screen.getByRole('button', { name: 'Pair' }));
    expect((await screen.findAllByText(/Paired with Jones, Oak Ave\. Nothing is shared yet/)).length).toBeGreaterThan(0);

    // The town can't be shared outside a cooperation.
    const peer = await screen.findByRole('region', { name: /Jones, Oak Ave\./ });
    expect((within(peer).getByLabelText('Our town (fellowship only)') as HTMLInputElement).disabled).toBe(true);
    await u.click(within(peer).getByLabelText('Days of coverage per lifeline'));
    const shareBox = within(peer).getAllByRole('group', { name: 'We both agree' })[0];
    await u.click(within(shareBox).getByLabelText('John agrees'));
    await u.click(within(shareBox).getByLabelText('Mary agrees'));
    await u.click(within(peer).getByRole('button', { name: 'Save what we share' }));
    expect((await screen.findAllByText(/Sharing with Jones, Oak Ave\. saved/)).length).toBeGreaterThan(0);

    // The courier: choose the stick, then one Exchange receives and sends.
    await villagePart(u, 'Courier stick');
    expect((screen.getByRole('button', { name: 'Exchange with this stick' }) as HTMLButtonElement).disabled).toBe(true);
    await u.click(screen.getByRole('button', { name: 'Choose the stick…' }));
    await u.click(screen.getByRole('button', { name: 'Exchange with this stick' }));
    const res = await screen.findByRole('region', { name: 'What happened' });
    expect(within(res).getByText(/was altered or is not really from them/)).toBeTruthy();
    expect(within(res).getByText(/2 packages between other households stay on the stick/)).toBeTruthy();
    expect(within(res).getByText(/An old copy you already had was cleared off the stick/)).toBeTruthy();
    expect(within(res).getByText(/eject the stick and take it to Jones, Oak Ave\./)).toBeTruthy();
    await expectNoA11yViolations('community: courier stick');
  });

  it('keeps an aid ledger with loans and return dates', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await villagePart(u, 'Aid ledger');
    await u.selectOptions(await screen.findByLabelText('Household'), 'Jones, Oak Ave.');
    await u.selectOptions(screen.getByLabelText('Kind'), 'loan');
    await u.type(screen.getByLabelText('What'), 'Generator');
    await u.type(screen.getByLabelText('To be returned by'), '2026-11-20');
    await u.click(screen.getByRole('button', { name: 'Add to the ledger' }));
    const row = (await screen.findByText(/We gave: Generator/)).closest('tr')!;
    expect(within(row).getByText('overdue')).toBeTruthy();
    await u.click(within(row).getByRole('button', { name: 'Returned' }));
    await vi.waitFor(() => expect(screen.getByText(/We gave: Generator/).closest('tr')!.textContent).toMatch(/returned \d{4}-\d\d-\d\d/));
    expect(screen.queryByText('overdue')).toBeNull();
    expect(screen.getByText(/There are no balances/)).toBeTruthy();
  });

  it('a missing spouse passes the decision to the other', async () => {
    const { u } = await setUp();
    await makeIdentity(u);
    flushSync(() => go('household'));
    await screen.findByRole('heading', { name: 'Household', level: 1 });
    await u.click((await screen.findAllByRole('button', { name: 'Missing' }))[0]);
    await u.click(screen.getByRole('button', { name: 'Mark missing' }));
    expect(await screen.findByText(/Missing since/)).toBeTruthy();
    flushSync(() => go('community'));
    await villagePart(u, 'This household');
    expect(await screen.findByText(/Mary decides alone: John is missing\./)).toBeTruthy();
  });

  it('Meet a new household: one step at a time, their card from the stick, the basics ticked', async () => {
    const { b, u } = await setUp();
    await makeIdentity(u);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(screen.getByRole('button', { name: /^1 Meet a new household/ }));
    (b.api as never as { _setStick: (p: boolean, c: boolean) => void })._setStick(false, false);
    await u.click(screen.getByRole('button', { name: 'Start' }));
    expect(await screen.findByText('No USB stick found. Plug it in and press Start again.')).toBeTruthy();
    (b.api as never as { _setStick: (p: boolean, c: boolean) => void })._setStick(true, false);
    await u.click(screen.getByRole('button', { name: 'Start' }));
    expect(await screen.findByText('Hand the stick to the other household.')).toBeTruthy();
    (b.api as never as { _setStick: (p: boolean, c: boolean) => void })._setStick(true, true);
    await u.click(screen.getByRole('button', { name: 'Continue' }));
    expect(await screen.findByRole('heading', { name: '1. Say these words to them' })).toBeTruthy();
    // The basics come ticked; the town is not offered here (cooperation only).
    for (const l of ['Days of coverage per lifeline', 'What we have extra (by category)', 'What we lack (by lifeline)', 'The aid ledger between us']) {
      expect((screen.getByLabelText(l) as HTMLInputElement).checked).toBe(true);
    }
    expect((screen.getByLabelText('Skills (with names only in the fellowship)') as HTMLInputElement).checked).toBe(false);
    expect(screen.queryByLabelText('Our town (fellowship only)')).toBeNull();
    await u.type(screen.getByLabelText('Their six words'), FAKE_PEER_WORDS);
    const box = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(within(box).getByLabelText('Mary agrees'));
    await u.click(screen.getByRole('button', { name: 'Finish meeting' }));
    expect(await screen.findByText('You have met Jones, Oak Ave.')).toBeTruthy();
    expect(screen.getByText(/each time you meet: go to the Table, and seal and part before you go/)).toBeTruthy();
    await expectNoA11yViolations('community: meet');
  });

  it('Go to the Table: one press opens the Table for the household met; only paired households', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    // Nobody met yet: the Table waits for 1, Meet.
    expect((screen.getByRole('button', { name: /^3 Go to the Table/ }) as HTMLButtonElement).disabled).toBe(true);
    const p = await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await villagePart(u, 'This household');
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(await screen.findByRole('button', { name: /^3 Go to the Table/ }));
    const t = b.api as never as { _tableOpenedFor: () => string | null };
    expect(t._tableOpenedFor()).toBe(p.id);
    // Swap news is no longer a button of its own: the stick and QR codes stay under Other ways.
    expect(screen.queryByRole('button', { name: /^2 Swap news/ })).toBeNull();
    expect(screen.getByRole('button', { name: 'Other ways to swap news: a USB stick, or QR codes' })).toBeTruthy();
    // An unpaired household: refused.
    await expect(b.api.tableOpen('NOT-PAIRED')).rejects.toMatch(/paired with in person/);
    await expectNoA11yViolations('community: go to the table');
  });

  it('the Village Guide explains Bluetooth between two laptops: pairing (listed under Audio is fine), sending a file, timing, what slows it (author, 2026-12-01)', async () => {
    await setUp();
    flushSync(() => go('villageguide'));
    const bt = await screen.findByRole('region', { name: 'Bluetooth between two laptops' });
    expect(bt.textContent).toMatch(/It may be listed under "Audio\." That is OK\./);
    expect(bt.textContent).toMatch(/Send or receive files via Bluetooth/);
    expect(bt.textContent).toMatch(/Wait about 5 to 20 seconds/);
    expect(bt.textContent).toMatch(/Connected by Bluetooth/);
    expect(bt.textContent).toMatch(/Do not turn Wi-Fi off\./);
    expect(bt.textContent).toMatch(/Do not use it for Adjuvandum/);
    // Steps a 7th grader can follow (author, 2026-12-01): headed, numbered steps.
    for (const h of ['Step 1: Pair the two laptops (only once)', 'Step 2 (if needed): Send a file by Bluetooth', 'Step 3: Go to the Table by Bluetooth'])
      expect(within(bt).getByRole('heading', { name: h })).toBeTruthy();
    await expectNoA11yViolations('village guide: bluetooth');
  });

  it('a change of network adapter during a session is told on every screen, with where to check (author, 2026-12-01)', async () => {
    const { b, u } = await setUp();
    const near = b.api as never as { _nearby: (e: NearbyEvent) => void };
    const text = 'Your network changed while this window was open: "Wi-Fi" connected. Adjuvandum does not change network, Wi-Fi or Bluetooth settings, but Windows sometimes switches adapters on its own. To check, open Windows Settings › Network & internet.';
    near._nearby({ kind: 'network', text });
    const note = await screen.findByRole('region', { name: 'Check your network adapter' });
    expect(note.textContent).toMatch(/"Wi-Fi" connected/);
    // It stays on any screen until dismissed.
    go('inventory');
    expect(await screen.findByRole('region', { name: 'Check your network adapter' })).toBeTruthy();
    await u.click(within(note).getByRole('button', { name: 'Got it' }));
    expect(screen.queryByRole('region', { name: 'Check your network adapter' })).toBeNull();
  });

  it('Meet nearby: their card and their six words arrive by themselves; finish only once the words match', async () => {
    const { b, u } = await setUp();
    await makeIdentity(u);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(screen.getByRole('button', { name: /^1 Meet a new household/ }));
    await u.click(screen.getByRole('button', { name: 'Meet nearby' }));
    expect(await screen.findByText('Looking for the other household…')).toBeTruthy();
    const near = b.api as never as { _nearby: (e: NearbyEvent) => void; _nearbyMode: () => string | null };
    near._nearby({ kind: 'card', id: 'ABCD-EFGH-JKLM', name: 'Jones, Oak Ave.', path: 'C:\\cards\\Jones.adjcard', paired: false, words: FAKE_PEER_WORDS.split(' '), number: '482 913' });
    expect(await screen.findByRole('heading', { name: '1. Check the number on both screens' })).toBeTruthy();
    expect(screen.getByText('482 913')).toBeTruthy();
    // Why, and what to do if they differ, said plainly.
    expect(screen.getByText(/If the numbers differ, do not finish./)).toBeTruthy();
    expect(screen.getByText(/A copied card is harmless by itself/)).toBeTruthy();
    expect(near._nearbyMode()).toBeNull();
    expect(screen.queryByLabelText('Their six words')).toBeNull();
    const finish = screen.getByRole('button', { name: 'Finish meeting' }) as HTMLButtonElement;
    expect(finish.disabled).toBe(true);
    await u.click(screen.getByLabelText('Their screen shows this same number'));
    const box = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(within(box).getByLabelText('Mary agrees'));
    await u.click(finish);
    expect(await screen.findByText('You have met Jones, Oak Ave.')).toBeTruthy();
    expect(screen.getByText(/Now both press 3, Go to the Table/)).toBeTruthy();
    await expectNoA11yViolations('community: meet nearby');
  });

  it('Swap news with the stick (under Other ways) says plainly what happened and what to do next', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    const p = await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await b.api.communitySetShares(p.id, ['coverage'], [], [john, mary]);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(await screen.findByRole('button', { name: 'Other ways to swap news: a USB stick, or QR codes' }));
    await u.click(await screen.findByRole('button', { name: 'Swap news with the stick' }));
    expect(await screen.findByText('You got news from Jones, Oak Ave.')).toBeTruthy();
    expect(screen.getByText('You left news for Jones, Oak Ave.')).toBeTruthy();
    expect(screen.getByText(/eject the stick and hand it to Jones, Oak Ave\./)).toBeTruthy();
    (b.api as never as { _setStick: (p: boolean, c: boolean) => void })._setStick(false, false);
    await u.click(screen.getByRole('button', { name: 'Swap news with the stick' }));
    expect(await screen.findByText('No USB stick found.')).toBeTruthy();
    expect(screen.getByText(/Your news is ready in the Community Sharing folder/)).toBeTruthy();
  });

  it('Record help, and mark something lent to us as arrived', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(await screen.findByRole('button', { name: /^4 Record help/ }));
    await u.selectOptions(screen.getByLabelText('What happened?'), 'lent');
    expect(screen.getByLabelText('From our inventory (optional)')).toBeTruthy();
    await u.type(screen.getByLabelText('What was it?'), 'Ladder');
    await u.type(screen.getByLabelText('To come back by'), '2026-12-10');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    expect((await screen.findAllByText(/Saved: we lent Ladder \(Jones, Oak Ave\.\)/)).length).toBeGreaterThan(0);
    // Something they lent us: we say it arrived.
    (b.api as never as { _theirEntry: (w: string) => void })._theirEntry('Hammer');
    await villagePart(u, 'Aid ledger');
    await u.click(await screen.findByRole('button', { name: 'Arrived: Hammer' }));
    expect(await screen.findByText(/arrived 2026-/)).toBeTruthy();
  });
});

describe('Village tabs (four, 2026-11-30)', () => {
  it('has four tabs; Records and Households switch between their parts; Prepare a visit opens from Start here and comes back', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    const tabs = screen.getByRole('group', { name: 'Village sections' });
    expect(within(tabs).getAllByRole('button').map((x) => x.textContent)).toEqual(['Start here', 'Records', 'Households', 'Other ways to swap']);
    // Households: This household is open (from makeIdentity); switch to Paired households.
    const inner = screen.getByRole('group', { name: 'Households: which part' });
    await u.click(within(inner).getByRole('button', { name: 'Paired households' }));
    expect(await screen.findByRole('heading', { name: 'Pair with a household, in person' })).toBeTruthy();
    // Records holds the three; the part last chosen is kept when coming back.
    await u.click(within(tabs).getByRole('button', { name: 'Records' }));
    const rec = screen.getByRole('group', { name: 'Records: which part' });
    expect(within(rec).getAllByRole('button').map((x) => x.textContent)).toEqual(['Exchanges', 'Requests', 'Aid ledger']);
    await u.click(within(rec).getByRole('button', { name: 'Aid ledger' }));
    expect(await screen.findByRole('heading', { name: 'Aid ledger' })).toBeTruthy();
    await u.click(within(tabs).getByRole('button', { name: 'Households' }));
    expect(await screen.findByRole('heading', { name: 'Pair with a household, in person' })).toBeTruthy();
    await u.click(within(tabs).getByRole('button', { name: 'Records' }));
    expect(await screen.findByRole('heading', { name: 'Aid ledger' })).toBeTruthy();
    // Other ways to swap: the courier stick, no inner switch.
    await u.click(within(tabs).getByRole('button', { name: 'Other ways to swap' }));
    expect(await screen.findByRole('heading', { name: 'Courier stick' })).toBeTruthy();
    expect(screen.queryByRole('group', { name: /which part/ })).toBeNull();
    // Prepare a visit: from Start here, with a way back; Start here stays pressed.
    await u.click(within(tabs).getByRole('button', { name: 'Start here' }));
    await u.click(await screen.findByRole('button', { name: /^2 Prepare for a visit/ }));
    expect(await screen.findByRole('heading', { name: 'Prepare for a visit' })).toBeTruthy();
    expect(within(tabs).getByRole('button', { name: 'Start here' }).getAttribute('aria-pressed')).toBe('true');
    await u.click(screen.getByRole('button', { name: '‹ Back to Start here' }));
    expect(await screen.findByRole('heading', { name: 'What would you like to do?' })).toBeTruthy();
    await expectNoA11yViolations('village: four tabs');
  });
});

describe('Prepare for a visit', () => {
  it('shows everything they could see, ticked; blocks what we untick; the list waits until both agree', async () => {
    const { b, u, john, mary } = await setUp();
    await makeIdentity(u);
    await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    await u.click(screen.getByRole('button', { name: 'Start here' }));
    await u.click(await screen.findByRole('button', { name: /^2 Prepare for a visit/ }));
    expect(await screen.findByRole('heading', { name: 'What Jones, Oak Ave. would see' })).toBeTruthy();
    expect(screen.getByText('Not prepared yet.')).toBeTruthy();
    // Everything allowed starts ticked; the town only within the Fellowship.
    const skills = screen.getByRole('checkbox', { name: /^Skills/ }) as HTMLInputElement;
    expect(skills.checked).toBe(true);
    expect((screen.getByRole('checkbox', { name: /Our town/ }) as HTMLInputElement).disabled).toBe(true);
    expect(screen.getByText('Water: 12 days')).toBeTruthy();
    await u.click(skills);
    expect(screen.getByText('blocked')).toBeTruthy();
    // The list.
    await u.selectOptions(screen.getByLabelText('Kind'), 'promise');
    await u.type(screen.getByLabelText('What'), 'Firewood on Saturday');
    await u.click(screen.getByRole('button', { name: 'Add to the list' }));
    expect(screen.getByRole('heading', { name: 'To promise' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Save the list' }));
    expect((await screen.findAllByText('List saved. What you share changes only once you both agree.')).length).toBeGreaterThan(0);
    // One name is not enough.
    await u.click(screen.getByRole('checkbox', { name: 'John agrees' }));
    await u.click(screen.getByRole('button', { name: 'We agree: ready for the visit' }));
    expect((await screen.findAllByText(/Both John and Mary need to agree/)).length).toBeGreaterThan(0);
    await u.click(screen.getByRole('checkbox', { name: 'Mary agrees' }));
    await u.click(screen.getByRole('button', { name: 'We agree: ready for the visit' }));
    expect((await screen.findAllByText('Ready for the visit to Jones, Oak Ave.')).length).toBeGreaterThan(0);
    expect(screen.getByText(/Ready: agreed by John and Mary on 2026-11-25./)).toBeTruthy();
    const v = await b.api.community();
    expect(v.peers[0].shares).not.toContain('skills');
    expect(v.peers[0].shares).toContain('coverage');
    await expectNoA11yViolations('prepare for a visit');
  });
});

describe('Community by QR codes', () => {
  it('meeting by QR shows our card as a code, and says plainly when there is no camera', async () => {
    const b = useBackend('unlocked');
    await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
    await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('community'));
    await u.type(await screen.findByLabelText('Household name'), 'Smith, Elm St.');
    await u.click(screen.getByRole('button', { name: "Make this household's identity" }));
    await u.click(await screen.findByRole('button', { name: /^1 Meet a new household/ }));
    await u.click(screen.getByRole('button', { name: 'Use QR codes' }));
    const code = await screen.findByRole('img', { name: /Smith, Elm St\. card: code 1 of 1/ });
    await vi.waitFor(() => expect(code.querySelector('svg')).toBeTruthy());
    await u.click(screen.getByRole('button', { name: 'Read their code with the camera' }));
    expect(await screen.findByText(/no camera the app can use\. Use the USB stick instead\./)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Stop the camera' }));
    expect(screen.getByRole('button', { name: 'Read their code with the camera' })).toBeTruthy();
    await expectNoA11yViolations('community: meet by QR');
  });
});

describe('Fellowship', () => {
  it('invites a village household with both agreeing, and shows it on both screens', async () => {
    const b = useBackend('unlocked');
    const john = await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
    const mary = await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
    await b.api.communityCreate('Smith, Elm St.', null);
    await b.api.communityPair('card', FAKE_PEER_WORDS, [john, mary]);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('fellowship'));
    expect(await screen.findByRole('heading', { name: 'No one in your fellowship yet' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Consider Jones, Oak Ave.' }));
    expect(screen.getByText(/Practice within your own family first/, { selector: 'li' })).toBeTruthy();
    const box = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(within(box).getByLabelText('Mary agrees'));
    await u.click(screen.getByRole('button', { name: 'Bring Jones, Oak Ave. into our fellowship' }));
    const card = await screen.findByRole('region', { name: /Jones, Oak Ave\. Fellowship/ });
    expect(card).toBeTruthy();
    await expectNoA11yViolations('fellowship');
    flushSync(() => go('community'));
    await villagePart(u, 'Paired households');
    expect(await screen.findByRole('button', { name: 'see Fellowship' })).toBeTruthy();
  });
});

describe('How the Village works', () => {
  it('is a tab of Village and Barter, reached from Start here too', async () => {
    const b = useBackend('unlocked');
    await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    // One sidebar entry, Village and Barter; How the Village works is its tab (audit P1).
    await u.click(screen.getByRole('button', { name: 'Village and Barter' }));
    await u.click(within(await screen.findByRole('group', { name: 'Village and Barter' })).getByRole('button', { name: 'How the Village works' }));
    expect(await screen.findByRole('heading', { name: 'How the Village works', level: 1 })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Each time you meet: the Table' })).toBeTruthy();
    expect(screen.getByText(/both press 3, Go to the Table/)).toBeTruthy();
    expect(screen.getAllByText(/Check the number./).length).toBe(2);
    expect(screen.getAllByText(/Seal and part/).length).toBeGreaterThan(0);
    expect(screen.getByText(/Put away what you received./)).toBeTruthy();
    expect(screen.getByText(/Made a mistake?/)).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'A lost or stolen computer' })).toBeTruthy();
    await expectNoA11yViolations('village guide');
    await u.click(screen.getByRole('button', { name: 'Open the Village' }));
    expect(await screen.findByRole('heading', { name: 'Village and Barter', level: 1 })).toBeTruthy();
  });
});
