/** Library › Skills and roles (author, 2026-11-30): a short page per role, with its four-step ladder. */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('Library › Skills and roles', () => {
  it('shows each role closed, opens to its ladder, who has reached each step, and what is next', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    const { default: Library } = await import('../src/lib/screens/Library.svelte');
    render(Library, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Skills and roles' }));
    const role = await screen.findByText('Water steward');
    expect(screen.getByText('Water helper → Water keeper → Water steward → Water master')).toBeTruthy();
    await u.click(role);
    const ladder = screen.getByRole('list', { name: 'Water steward: the ladder' });
    expect(within(ladder).getByRole('heading', { name: /1\. Water helper Novice/ })).toBeTruthy();
    expect(within(ladder).getByText('Reached: Mary')).toBeTruthy();
    expect(screen.getByText(/next Water keeper/)).toBeTruthy();
    // Finding narrows the list.
    await u.type(screen.getByLabelText('Find a role or skill'), 'radio');
    expect(await screen.findByText('No role matches “radio”.')).toBeTruthy();
    await u.clear(screen.getByLabelText('Find a role or skill'));
    await u.type(screen.getByLabelText('Find a role or skill'), 'filters');
    expect(screen.getByText('Water steward')).toBeTruthy();
    await expectNoA11yViolations('library: skills and roles');
  });
});
