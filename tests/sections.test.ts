/**
 * Fold-up sections and "On this screen" (author, 2026-11-22 batch H(b); built 2026-12-03).
 * Sections start open; a fold is remembered per screen; a link opens its section and jumps
 * there; Emergency mode shows every section.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';
import { emergency } from '../src/lib/stores/emergency.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => {
  resetNav();
  emergency.open = false;
  localStorage.removeItem('adjuvandum.folds');
});

const card = (name: string) => screen.getByRole('heading', { name, level: 2 }).closest('section') as HTMLElement;

describe('fold-up sections', () => {
  it('lists the sections, folds one, remembers it, and a link opens it again', async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    const { container } = render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('settings');
    const bar = await screen.findByRole('navigation', { name: 'Sections on this screen' });
    expect(within(bar).getByRole('link', { name: 'Jump to Security' })).toBeTruthy();

    // Sections start open.
    const fold = await screen.findByRole('button', { name: 'Fold Security' });
    expect(fold.getAttribute('aria-expanded')).toBe('true');
    await u.click(fold);
    expect(card('Security').classList.contains('folded')).toBe(true);
    expect(screen.getByRole('button', { name: 'Open Security' }).getAttribute('aria-expanded')).toBe('false');

    // Remembered when the screen is visited again.
    go('dashboard');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('settings');
    await screen.findByRole('button', { name: 'Open Security' });
    expect(card('Security').classList.contains('folded')).toBe(true);

    // The link opens it and moves focus to its heading.
    await u.click(within(await screen.findByRole('navigation', { name: 'Sections on this screen' })).getByRole('link', { name: 'Jump to Security' }));
    expect(card('Security').classList.contains('folded')).toBe(false);
    expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Security', level: 2 }));

    // Fold all, then Open all.
    await u.click(screen.getByRole('button', { name: 'Fold all' }));
    expect(card('Appearance').classList.contains('folded')).toBe(true);
    await u.click(screen.getByRole('button', { name: 'Open all' }));
    expect(container.querySelectorAll('section.card.folded').length).toBe(0);
    await expectNoA11yViolations('fold-up sections');
  });

  it('Emergency mode hides Fold all and the fold buttons step aside', async () => {
    useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('settings');
    await screen.findByRole('button', { name: 'Fold all' });
    emergency.open = true;
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Fold all' })).toBeNull());
  });

  it('each household member is a section of its own: listed, linked and folded by name (2026-12-03)', async () => {
    const b = useBackend('unlocked');
    for (const name of ['Ann', 'Ben', 'Cora']) await b.api.savePerson(null, { name } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    go('household');
    const bar = await screen.findByRole('navigation', { name: 'Sections on this screen' });
    expect(within(bar).getByRole('link', { name: 'Jump to Ben' })).toBeTruthy();
    // A household member's card starts folded: the name and its summary line show.
    await screen.findByRole('button', { name: 'Open Ben' });
    expect(card('Ben').classList.contains('folded')).toBe(true);
    await u.click(within(bar).getByRole('link', { name: 'Jump to Ben' }));
    expect(card('Ben').classList.contains('folded')).toBe(false);
    expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Ben', level: 2 }));
    // Once opened it stays open next time.
    expect(localStorage.getItem('adjuvandum.folds')).toContain('"+Ben"');
  });
});
