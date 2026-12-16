/**
 * Inventory › Meals (author, 2026-12-05): build a plate portion by portion, see its nutrition and
 * each person's share, save it, eat it (the food leaves stock), see the day against 2/3, undo.
 */
import { describe, it, expect, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { useBackend, expectNoA11yViolations } from './helpers';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));

describe('Inventory › Meals', () => {
  it('builds a plate from portions (1. Food), cooks it (2. Burner), shows what it gives and logs it (3. The meal), and undoes it', async () => {
    useBackend('unlocked');
    const { backend } = await import('./helpers');
    await backend.current.api.stoveSave(null, { name: 'Spirit burner', rowId: 'alcohol', fuelPerMeal: null, fuelUnit: null, purpose: 'cook' });
    const u = userEvent.setup();
    const { default: Inventory } = await import('../src/lib/screens/Inventory.svelte');
    render(Inventory, { target: document.body.appendChild(document.createElement('main')) });
    await u.click(await screen.findByRole('button', { name: 'Meals' }));

    const build = await screen.findByRole('region', { name: '1. Food: build a plate from stock' });
    // No per-plate cooking fuel (author, 2026-12-10, option a): cooking fuel is planned on Fuel & Heating.
    expect(within(build).queryByText(/Cooking fuel:/)).toBeNull();
    await u.type(within(build).getByLabelText('Name of the meal'), 'Beans');
    // Whole family ticks everyone at once (author's hand-test, 2026-12-14), and unticks them again.
    const made = within(build).getByRole('group', { name: 'Made for' });
    await u.click(within(made).getByLabelText('Whole family'));
    expect(within(made).getAllByRole('checkbox').every((c) => (c as HTMLInputElement).checked)).toBe(true);
    await u.click(within(made).getByLabelText('Whole family'));
    expect(within(made).getAllByRole('checkbox').some((c) => (c as HTMLInputElement).checked)).toBe(false);
    const add = within(build).getByRole('form', { name: 'Add a food to the plate' });
    await u.selectOptions(within(add).getByLabelText('Food from stock'), 'beans');
    await u.clear(within(add).getByLabelText('How much on one plate'));
    await u.type(within(add).getByLabelText('How much on one plate'), '0.5');
    await u.selectOptions(within(add).getByLabelText('Measured in'), 'cup');
    await u.click(within(add).getByRole('button', { name: 'Add to the plate' }));

    // The author's example: half a cup from a 5-serving can gives 10 portions.
    expect(await within(build).findByRole('cell', { name: '10 a can' })).toBeTruthy();

    // 2. Burner (author, 2026-12-13): the stove and the minutes on the flame; the fuel and its heat are worked out.
    // Cooking is a choice, never forced (author, 2026-12-14): granola needs no burner.
    const burner = screen.getByRole('region', { name: '2. Burner: cook it, if it is cooked' });
    expect(within(burner).queryByLabelText('Stove')).toBeNull();
    await u.click(within(burner).getByLabelText('Cooked on a burner'));
    expect((within(burner).getByLabelText('Stove') as HTMLSelectElement).value).not.toBe('');
    await u.type(within(burner).getByLabelText('Minutes on the flame'), '25');
    // Trangia: 100 ml in 25 minutes; 84,530 Btu a gallon.
    expect((await within(burner).findByRole('status')).textContent).toBe('Cooking takes about 100 ml of alcohol (about 2,233 Btu of heat).');
    // Taking that fuel out with the meal is ticked, from the one alcohol container on hand.
    expect((within(burner).getByLabelText('Take this fuel out of stock when the meal is logged') as HTMLInputElement).checked).toBe(true);
    expect(within(burner).getByText(/From Denatured alcohol/)).toBeTruthy();
    const logSpy = vi.spyOn(backend.current.api, 'mealLog');

    // 3. The meal: what it gives, each person's share, and the energy used to cook it.
    const meal = screen.getByRole('region', { name: '3. The meal: what it gives, and who ate it' });
    expect(await within(meal).findByText(/110 kcal/)).toBeTruthy();
    expect(within(meal).getByText(/Stock makes/).textContent).toMatch(/20 plates/);
    expect(within(meal).getByText(/Energy used to cook it/).closest('p')!.textContent).toMatch(/25 minutes on Spirit burner: about 100 ml of alcohol/);
    await u.click(within(build).getByRole('button', { name: 'Save this meal' }));
    const saved = screen.getByRole('region', { name: 'Saved meals' });
    expect(await within(saved).findByText('Beans')).toBeTruthy();

    // Who ate it: both people, a whole plate each.
    await u.click(within(meal).getByRole('button', { name: 'Take from stock and log it' }));
    // Undo is right there after logging (author's hand-test: "I do not see where the undo button is").
    expect(await within(meal).findByRole('button', { name: 'Undo this meal' })).toBeTruthy();
    expect(logSpy.mock.calls[0][0].fuel).toEqual({ burnerId: expect.any(String), minutes: 25, productId: 'fuel' });
    const day = screen.getByRole('region', { name: 'The day' });
    expect(await within(day).findByText(/2 plates/)).toBeTruthy();
    expect(within(day).getByRole('status').textContent).toMatch(/under 2\/3/);

    // Modify this meal (author, 2026-12-14): it reopens in the three steps as it was; saving swaps it in one step.
    await u.click(within(day).getByRole('button', { name: /^Modify Supper: Beans/ }));
    expect((await within(build).findByRole('status')).textContent).toMatch(/Changing the supper logged on .*Beans/);
    const meal2 = screen.getByRole('region', { name: '3. The meal: what it gives, and who ate it' });
    const bo = within(meal2).getByLabelText('Plates for Bo') as HTMLInputElement;
    expect(bo.value).toBe('1');
    await u.clear(bo);
    await u.type(bo, '0.5');
    await u.click(within(meal2).getByRole('button', { name: 'Save the changed meal' }));
    expect(await within(screen.getByRole('region', { name: 'The day' })).findByText(/1\.5 plates/)).toBeTruthy();
    expect(within(screen.getByRole('region', { name: 'The day' })).getAllByRole('listitem')).toHaveLength(1);

    await u.click(within(screen.getByRole('region', { name: 'The day' })).getByRole('button', { name: /^Undo Supper: Beans/ }));
    expect(await within(screen.getByRole('region', { name: 'The day' })).findByText('No meals logged on this day.')).toBeTruthy();
    await expectNoA11yViolations('inventory: meals');
  });
});
