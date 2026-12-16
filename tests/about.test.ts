/**
 * The About wording was approved by the author on 2026-11-16 (spec: "Name and
 * About"). These checks catch accidental edits; change them only with approval.
 */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import About from '../src/lib/screens/About.svelte';
import { useBackend } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('About screen', () => {
  it('shows the verse, origin, purpose and author as approved', async () => {
    const fake = useBackend('unlocked');
    render(About);
    const text = document.body.textContent!.replace(/\s+/g, ' ');
    expect(text).toContain('Deus, in adiutorium meum intende; Domine, ad adiuvandum me festina.');
    expect(text).toContain('O God, come to my assistance; O Lord, make haste to help me.');
    expect(text).toContain('opened every hour of the Divine Office');
    expect(text).toContain('God-given virtues of prudence and foresight');
    expect(text).toContain('a reminder to ask for help, and a tool for making ready');
    expect(text).toContain('to be ready to care for its own and to serve its neighbors');
    expect(text).not.toContain('Liturgy of the Hours');
    expect(screen.getAllByText('Brother Peter Longo, T.O.P.').length).toBe(2);
    expect(await screen.findByText('0.1.0')).toBeTruthy();
    // Privacy wording approved by the author 2026-12-04 (replaces "Fully offline", no longer accurate).
    expect(text).toContain('No accounts, no servers, no tracking.');
    expect(text).toContain('only when you press one of three buttons');
    // Review finding 5 (agreed plan, 2026-12-04): the same buttons as the Terms, in the same words.
    for (const b of ['Check for newer data', 'Download radio data for this address', 'Save radio files to a stick', 'Buy me a coffee opens your web browser']) expect(text).toContain(b);
    expect(text).toContain('only for households you have met in person');
    expect(text).not.toMatch(/never connects to the internet/);
    // Author decision 2026-12-04: GPL-3.0-or-later (2026-12-04), credit kept.
    expect(text).toContain('GNU General Public License, version 3 or (at your option) any later version (GPL-3.0-or-later)');
    expect(text).toContain('Copyright © 2026 Brother Peter Longo, T.O.P.');
    // Donations (author, 2026-12-04): beside the author's name, opened by the backend, never in the app window.
    const coffee = screen.getByRole('link', { name: 'Buy me a coffee' });
    expect(text).toContain('www.buymeacoffee.com/peterlongo');
    const opened = vi.spyOn(fake.api, 'openDonationPage');
    await fireEvent.click(coffee);
    expect(opened).toHaveBeenCalledOnce();
    opened.mockRestore();
  });

  it('tells the eight principles as one story, each with its virtue, folding open and shut', async () => {
    useBackend('unlocked');
    render(About);
    expect(screen.getByRole('heading', { level: 2, name: 'Principles' })).toBeTruthy();
    for (const name of [
      '1. Systems Thinking (Prudence)',
      '2. Resilience (Fortitude)',
      '3. Antifragility (Temperance)',
      '4. Communitarianism through a Distributist and Catholic Social Teaching Lens (Charity and Justice)',
      '5. Ecological Systems (Piety)',
      '6. Network Science (Affability)',
      '7. Complexity Science (Humility)',
      '8. Game Theory (Gratitude)',
    ]) {
      expect(screen.getByRole('heading', { level: 3, name })).toBeTruthy();
    }
    const text = document.body.textContent!.replace(/\s+/g, ' ');
    // Narrative wording approved 2026-11-23 (draft in git history).
    expect(text).toContain('Eight principles undergird Adjuvandum');
    // Game Theory is its own principle, ordered under Catholic Social Teaching (author, 2026-11-24).
    expect(text).toContain('It is ordered here under Catholic Social Teaching, as a servant of charity and justice, never as their master');
    expect(text).not.toContain('Six principles');
    // Nordstrom's book in the Library (author, 2026-12-01): cut and choose, the volunteer's dilemma.
    expect(text).toContain('neither can call the result unfair: cut and choose');
    expect(text).toContain("the volunteer's dilemma");
    expect(text).toContain('names who goes on each errand the street depends on');
    expect(text).toContain('Introduction to Game Theory: A Discovery Approach');
    expect(text).toContain('The barbell applies to every resource, not only money');
    expect(text).toContain('Subsidiarity');
    expect(text).toContain('Distributism');
    expect(text).toContain('The lens honors the family as the first society');
    expect(text).toContain("The head of household tends the family's network as a steward tends land");
    expect(text).toContain('Granovetter (1973) showed that weak ties are often the bridges');
    expect(text).toContain('resilience is “ordinary magic.”');
    expect(text).toContain('Fear is not in charity: but perfect charity casteth out fear');
    expect(text).toContain('the perpetual and constant will to render to each one his right');

    // Folded by default; one button opens or closes all eight.
    const folds = [...document.querySelectorAll('.principles details')] as HTMLDetailsElement[];
    expect(folds.length).toBe(8);
    expect(folds.every((d) => !d.open)).toBe(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Open all eight' }));
    expect(folds.every((d) => d.open)).toBe(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Close all eight' }));
    expect(folds.every((d) => !d.open)).toBe(true);
  });
});

describe('About on first launch (author, 2026-12-02)', () => {
  it('the welcome says About is optional but recommended, and offers the Tutorial or reading first', async () => {
    const { default: userEvent } = await import('@testing-library/user-event');
    useBackend('unlocked');
    const u = userEvent.setup();
    let went = false;
    let tutorial = false;
    render(About, { firstLaunch: true, oncontinue: () => (went = true), ontutorial: () => (tutorial = true) });
    const w = await screen.findByRole('dialog', { name: 'Welcome to Adjuvandum' });
    expect(w.textContent).toMatch(/optional, but recommended[\s\S]*navigational tutorial/);
    await u.click(screen.getByRole('button', { name: 'Read the About section first' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement?.id).toBe('screen-title');
    // At the bottom: on to the Tutorial, or straight to the dashboard.
    expect(screen.getByRole('heading', { name: 'Finished reading?' })).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Go to the Tutorial' }));
    expect(tutorial).toBe(true);
    await u.click(screen.getByRole('button', { name: 'Continue to the dashboard' }));
    expect(went).toBe(true);
  });

  it('skipping About goes straight to the Tutorial', async () => {
    const { default: userEvent } = await import('@testing-library/user-event');
    useBackend('unlocked');
    const u = userEvent.setup();
    let tutorial = false;
    render(About, { firstLaunch: true, oncontinue: () => {}, ontutorial: () => (tutorial = true) });
    await screen.findByRole('dialog', { name: 'Welcome to Adjuvandum' });
    await u.click(screen.getByRole('button', { name: 'Skip the About section, go to the Tutorial' }));
    expect(tutorial).toBe(true);
  });

  it('opened later from the sidebar: no window, and a link to the Tutorial at the bottom', async () => {
    useBackend('unlocked');
    render(About);
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Continue to the dashboard' })).toBeNull();
    expect(screen.getByRole('link', { name: 'Go to the Tutorial' })).toBeTruthy();
  });
});
