/**
 * Phase 0 "done when": Narrator reads every control.
 *
 * axe-core checks each screen for what a screen reader needs: every control
 * has a name, roles and states are valid, headings and landmarks are in
 * order, IDs are unique, and so on. A person still does a final pass with
 * Narrator itself (see the Phase 0 test list).
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, resetNav, SCREENS } from '../src/lib/stores/nav.svelte';
import { flushSync } from 'svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

beforeEach(() => resetNav());

describe('accessibility of every screen', () => {
  it('setup: welcome, PIN, recovery key and confirmation', async () => {
    useBackend('setup');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Welcome to Adjuvandum' });
    await expectNoA11yViolations('setup welcome');

    await u.click(screen.getByRole('button', { name: 'Start setup' }));
    await screen.findByLabelText('PIN');
    await expectNoA11yViolations('setup PIN');

    await u.type(screen.getByLabelText('PIN'), 'abcdefgh');
    await u.type(screen.getByLabelText('PIN again'), 'abcdefgh');
    await u.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: 'Save your recovery key' });
    await expectNoA11yViolations('setup recovery key');
    expectAllControlsFocusable();

    await u.click(screen.getByRole('checkbox'));
    await u.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findAllByLabelText(/^Group \d$/);
    await expectNoA11yViolations('setup confirm key');
  });

  it('unlock and recovery screens', async () => {
    useBackend('locked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Unlock' });
    await expectNoA11yViolations('unlock');
    await u.click(screen.getByRole('button', { name: 'Forgot PIN?' }));
    await screen.findByLabelText('Recovery key');
    await expectNoA11yViolations('recovery');
  });

  // It visits every screen, so it grows with the app; under a full run it can pass 5 s.
  it('every section of the main app, plus search', { timeout: 30_000 }, async () => {
    useBackend('unlocked');
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    for (const s of SCREENS) {
      flushSync(() => go(s.id));
      await screen.findByRole('heading', { level: 1, name: s.id === 'about' ? 'About Adjuvandum' : s.title });
      await expectNoA11yViolations(s.title);
      expectAllControlsFocusable();
    }
    await u.keyboard('{Control>}k{/Control}');
    await screen.findByRole('combobox');
    await expectNoA11yViolations('Ctrl+K search');
  });

  it('every control on Settings has a name Narrator can read', async () => {
    useBackend('unlocked');
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('settings'));
    await screen.findByRole('heading', { name: 'Settings', level: 1 });
    const controls = document.querySelectorAll('button, input, select');
    for (const c of controls) {
      const name =
        c.getAttribute('aria-label') ||
        (c.id && document.querySelector(`label[for="${c.id}"]`)?.textContent) ||
        c.closest('label')?.textContent ||
        c.textContent;
      expect(name?.trim(), c.outerHTML.slice(0, 80)).toBeTruthy();
    }
  });
});
