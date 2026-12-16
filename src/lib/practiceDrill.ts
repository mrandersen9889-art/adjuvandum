/**
 * The practice storm (author, 2026-12-07: "the Practice Household in Tutorial would likely be the best
 * place for Tutorial to guide you through a process of preparing for a disaster, then going live in a
 * disaster, then coming out of a disaster with a fictional family").
 *
 * One winter storm, start to finish, with the practice household (Alex, Sam and Riley), in three acts:
 * Before (prepare), During (go live) and After (come out). Each step opens a screen, may outline one
 * part of it, and says what to look at. A step with an action has a button that does that one thing
 * in the practice household (declare the storm, cut rations, ...): the household presses it, the
 * drill never acts on its own. It runs only in the practice household, which is thrown away on leaving.
 */
import { api, today } from './api';
import type { ScreenId } from './stores/nav.svelte';
import { emergency, toggleEmergency } from './stores/emergency.svelte';

export type Act = 'Before' | 'During' | 'After';

export interface DrillStep {
  act: Act;
  screen: ScreenId;
  title: string;
  text: string;
  /** A section heading on that screen to outline (src/lib/tourParts.ts). */
  point?: string;
  action?: { label: string; done: string; run: () => Promise<unknown> };
}

export const ACT_NOTE: Record<Act, string> = {
  Before: 'Preparing: find what would fail, decide what to do about it, and plan.',
  During: 'Going live: the storm hits. Emergency mode, the day count, rations and who to call.',
  After: 'Coming out: the aftermath, recovery, and a review of what changes next time.',
};

const in90 = () => {
  const d = new Date();
  d.setDate(d.getDate() + 90);
  return today(d);
};

export const DRILL: DrillStep[] = [
  {
    act: 'Before',
    screen: 'household',
    title: 'Meet the practice family',
    text: 'Alex, Sam and Riley (9) are made up. Their ages, sexes and weights set how much food and water they need each day; every figure in this drill is measured against them.',
  },
  {
    act: 'Before',
    screen: 'inventory',
    title: 'What they have',
    text: 'Beans, rice, peanut butter, water, a camp stove and propane cylinders. A storm will test whether this is enough.',
  },
  {
    act: 'Before',
    screen: 'readiness',
    title: 'How long they can hold out',
    text: 'Readiness turns what they have into days for each need. Look for the shortest lifeline: that is what fails first. Heating fuel shows what is still missing, because the family has no heater yet.',
    point: 'Cooking, heating and lighting fuel',
  },
  {
    act: 'Before',
    screen: 'testrun',
    title: 'Test the storm before it comes',
    text: 'The Hunker-Down Test runs a scenario day by day against the stock. Choose Winter storm or blizzard and see what fails first, and on which day.',
  },
  {
    act: 'Before',
    screen: 'risk',
    title: 'Weigh the risk',
    text: 'A storm is likely where many families live. Rating it highly likely gives it a score; choosing Mitigate says the family will make it less bad.',
    point: 'The register',
    action: {
      label: 'Rate the storm highly likely and choose Mitigate',
      done: 'Winter storm rated highly likely, response Mitigate. It now ranks in the register.',
      run: () => api.riskSaveEntry({ scenario: 'winter_storm', likelihood: 'highly_likely', response: 'mitigate', ownerId: null, nextStep: null }),
    },
  },
  {
    act: 'Before',
    screen: 'goals',
    title: 'Turn it into a goal',
    text: 'What was learned becomes a goal with a date, so it gets done before the storm, not during it.',
    action: {
      label: 'Make the goal: a safe way to heat one room without power',
      done: 'Goal made, due in 90 days.',
      run: () =>
        api.saveGoal(null, {
          title: 'Winter storm: a safe way to heat one room without power',
          targetDate: in90(),
          resources: [],
          maslowTier: 1,
          personIds: [],
          notes: 'From the practice storm.',
        }),
    },
  },
  {
    act: 'Before',
    screen: 'plans',
    title: 'The plan for the day it comes',
    text: 'Emergency Plans hold one plan per event: who does what when it hits, and afterward. The winter storm plan is the one the family will follow.',
  },
  {
    act: 'During',
    screen: 'emergency',
    title: 'The storm hits: declare it',
    text: 'Declaring starts the day count, the ration check and tighter reminders, and turns on Emergency mode: dark, still, with every screen still reachable. In a real storm, the red Declare emergency button in the sidebar does this.',
    action: {
      label: 'Declare the winter storm',
      done: 'Winter storm declared. Emergency mode is on.',
      run: async () => {
        await api.startEmergency('winter_storm', 'likely');
        if (!emergency.open) toggleEmergency();
      },
    },
  },
  {
    act: 'During',
    screen: 'emergency',
    title: 'Stretch the food',
    text: 'Reduced rations are two thirds of each person’s daily energy need, so the food lasts half again as long. Water is never rationed.',
    point: '[2] Rations',
    action: {
      label: 'Go to reduced rations',
      done: 'Rations reduced to 2/3. Water is not rationed.',
      run: () => api.setRations('reduced'),
    },
  },
  {
    act: 'During',
    screen: 'emergency',
    title: 'Who to call, and how',
    text: 'Contacts are listed in tiers: the closest first, each with a way to reach them when phones are down. Each one reached is marked here.',
    point: '[4] Contacts',
  },
  {
    act: 'During',
    screen: 'emergency',
    title: 'Day by day',
    text: 'A winter storm has no single moment of impact, so the day count started when it was declared. Critical shows what is running out at today’s rate, and the plan below lists the steps for the days it lasts. (A tornado or flood first shows "Happening now", then the aftermath once it has passed.)',
    point: '[1] Critical',
  },
  {
    act: 'After',
    screen: 'emergency',
    title: 'The storm ends: recovery',
    text: 'The stages after an event are acute, recovery and rebuilding. When the roads open and the power is back, moving to recovery says the danger is over and the work of putting things back has begun.',
    point: 'Stage',
    action: {
      label: 'Move to recovery',
      done: 'Stage: Recovery.',
      run: () => api.setEmergencyStage('recovery'),
    },
  },
  {
    act: 'After',
    screen: 'emergency',
    title: 'End it with a review',
    text: 'Ending an emergency asks three things: what happened, why, and what changes. In a real one you write them yourself; here the drill writes a short sample. Emergency mode then turns off.',
    point: '[8] End the emergency',
    action: {
      label: 'End the storm with a sample review',
      done: 'The storm is over and its review is kept. Emergency mode is off.',
      run: async () => {
        await api.endEmergency({
          whatHappened: 'Practice: a winter storm cut the power for several days.',
          why: 'The family had no safe way to heat the house without power.',
          whatChanges: 'Get a safe indoor heat source and fuel for it; practice the storm plan once each fall.',
          cynefin: null,
        });
        if (emergency.open) toggleEmergency();
      },
    },
  },
  {
    act: 'After',
    screen: 'reports',
    title: 'What changes next',
    text: 'Reports gather it: the Risk report shows the storm scored and the response chosen, and the goal made before the storm is waiting in Goals. Preparing starts again from here. When you are done, leave practice from the banner: all of this is thrown away.',
  },
];
