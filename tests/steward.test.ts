/** Reports › Stewardship (author, 2026-11-30): count, resolve or leave open, settle later, close together. */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

async function heads() {
  const b = useBackend('unlocked');
  await b.api.savePerson(null, { name: 'John', sex: 'male', birthDate: '1985-01-01', headOfHousehold: true } as never);
  await b.api.savePerson(null, { name: 'Mary', sex: 'female', birthDate: '1986-01-01', headOfHousehold: true } as never);
  return b;
}

describe('Reports › Stewardship', () => {
  it('counts a place, shows the likely reason, leaves a difference open, and settles it later with both heads', async () => {
    const b = await heads();
    const u = userEvent.setup();
    const { default: StewardPanel } = await import('../src/lib/components/StewardPanel.svelte');
    render(StewardPanel, { props: { which: 's_reconcile', onchanged: () => {} }, target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Start a count' }));
    const shelf = await screen.findByLabelText('Rice: on the shelf (bag)');
    await u.type(shelf, '7');
    shelf.blur();
    expect(await screen.findByText('Past its date (2026-11-01): spoiled or thrown out?')).toBeTruthy();
    // No reason yet: refused.
    const box = screen.getByRole('group', { name: 'We both agree' });
    await u.click(within(box).getByLabelText('John agrees'));
    await u.click(within(box).getByLabelText('Mary agrees'));
    await u.click(screen.getByRole('button', { name: 'Post the count' }));
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/Rice differs/));
    await u.selectOptions(screen.getByLabelText('Rice: why it differs'), 'open');
    await u.click(screen.getByRole('button', { name: 'Post the count' }));
    // Carried forward, then settled.
    expect(await screen.findByRole('heading', { name: 'Settle what is still open' })).toBeTruthy();
    await u.selectOptions(screen.getByLabelText('Rice: what happened'), 'used');
    await u.click(screen.getByRole('button', { name: 'Settle' }));
    await vi.waitFor(() => expect(screen.queryByRole('heading', { name: 'Settle what is still open' })).toBeNull());
    expect(b).toBeTruthy();
    await expectNoA11yViolations('stewardship: count');
  });

  it('closes the period, monthly or quarterly, only with both heads', async () => {
    const b = await heads();
    const u = userEvent.setup();
    const { default: StewardPanel } = await import('../src/lib/components/StewardPanel.svelte');
    render(StewardPanel, { props: { which: 's_report', onchanged: () => {} }, target: document.body.appendChild(document.createElement('main')) });
    await u.selectOptions(await screen.findByLabelText('Keep the books'), 'quarterly');
    const close = await screen.findByRole('button', { name: 'Close 2026-10-01 to 2026-12-31' });
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('John agrees'));
    await u.click(close);
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringMatching(/Both heads/));
    await u.click(within(screen.getByRole('group', { name: 'We both agree' })).getByLabelText('Mary agrees'));
    await u.type(screen.getByLabelText(/In your own words/), 'Rotate the rice sooner.');
    await u.click(close);
    await vi.waitFor(() => expect((b.api as never as { _stewardCloses: () => string[] })._stewardCloses()).toEqual(['quarterly']));
    await expectNoA11yViolations('stewardship: close');
  });
});
