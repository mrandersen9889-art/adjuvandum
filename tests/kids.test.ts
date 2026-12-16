/**
 * Phase 10: Kids' corner. Opened from the sidebar; every child under 14 with their own chores and
 * skills; "I did it!" and "I practiced today"; a grown-up's PIN leaves it.
 * By keyboard, like every screen.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../src/App.svelte';
import { useBackend, expectNoA11yViolations } from './helpers';
import { resetNav } from '../src/lib/stores/nav.svelte';
import { kidsMode } from '../src/lib/stores/kids.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

async function tabTo(u: ReturnType<typeof userEvent.setup>, target: HTMLElement, max = 80) {
  for (let i = 0; i < max && document.activeElement !== target; i++) await u.tab();
  expect(document.activeElement, `could not Tab to ${target.textContent || target.id}`).toBe(target);
}

beforeEach(() => {
  resetNav();
  kidsMode.on = false;
});

async function household() {
  const b = useBackend('unlocked');
  const api = b.api as unknown as Record<string, (...a: unknown[]) => Promise<unknown>> & { setAge: (id: string, y: number) => void };
  const kid = (await api.savePerson(null, { name: 'Felix' })) as string;
  api.setAge(kid, 9);
  await api.savePersonSkill({ personId: kid, skill: 'Knot tying', level: 1 });
  const anna = (await api.savePerson(null, { name: 'Anna' })) as string;
  api.setAge(anna, 6);
  await api.saveTask(null, { name: 'Set the table', kind: 'routine', everyDays: 1, nextDue: '2000-01-01', lines: [], personIds: [anna] });
  await api.saveTask(null, { name: 'Feed the chickens', kind: 'routine', everyDays: 1, nextDue: '2000-01-01', lines: [], personIds: [kid] });
  await api.saveTask(null, { name: 'Clean the gutters', kind: 'maintenance', lines: [], personIds: [] });
  return b;
}

describe("Kids' corner", () => {
  it('opens from the sidebar for every child, each with their own chores, and needs the PIN to leave', async () => {
    const b = await household();
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    await tabTo(u, screen.getByRole('button', { name: "Kids' corner" }));
    await u.keyboard('{Enter}');

    await screen.findByRole('heading', { name: "Kids' corner", level: 1 });
    expect(screen.queryByRole('navigation')).toBeNull();
    const felix = screen.getByRole('region', { name: 'Felix' });
    const anna = screen.getByRole('region', { name: 'Anna' });
    expect(felix.textContent).toMatch(/Feed the chickens/);
    expect(felix.textContent).not.toMatch(/Set the table/);
    expect(anna.textContent).toMatch(/Set the table/);
    expect(screen.queryByText('Clean the gutters')).toBeNull();
    expect(screen.getByText(/Try this:/)).toBeTruthy();
    await expectNoA11yViolations("Kids' corner");

    await tabTo(u, screen.getByRole('button', { name: 'Felix: I did it: Feed the chickens' }));
    await u.keyboard('{Enter}');
    expect(await screen.findByText(/Done: Feed the chickens. Thank you, Felix!/, { selector: 'p' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Felix' }).textContent).toMatch(/Done today/);
    expect(screen.getByRole('region', { name: 'Anna' }).textContent).not.toMatch(/Done today/);

    await tabTo(u, screen.getByRole('button', { name: 'Felix: I practiced Knot tying today' }));
    await u.keyboard('{Enter}');
    expect(await screen.findByText('Practiced today')).toBeTruthy();

    // A wrong PIN keeps the kids' screen.
    await tabTo(u, screen.getByRole('button', { name: /leave Kids' corner/ }));
    await u.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText("Grown-up's PIN")));
    await u.keyboard('not-the-pin{Enter}');
    expect((await screen.findByRole('alert')).textContent).toMatch(/not correct/);
    expect(b.state.kids).not.toBeNull();

    await u.keyboard('household-pin{Enter}');
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    expect(b.state.kids).toBeNull();
  });

  it("comes back to the kids' screen after a reload", async () => {
    const b = await household();
    await (b.api as unknown as { kidsStart: () => Promise<unknown> }).kidsStart();
    render(App);
    expect(await screen.findByRole('heading', { name: "Kids' corner", level: 1 })).toBeTruthy();
  });

  it('says so when no one is under 14, and stays in the grown-up app', async () => {
    const b = await household();
    const api = b.api as unknown as { setAge: (id: string, y: number) => void };
    for (const p of await b.api.household()) api.setAge(p.id, 14);
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    const u = userEvent.setup();
    await u.click(screen.getByRole('button', { name: "Kids' corner" }));
    expect((await screen.findByRole('alert')).textContent).toMatch(/No one in the household is under 14/);
    expect(screen.getByRole('heading', { name: 'Dashboard', level: 1 })).toBeTruthy();
  });
});
