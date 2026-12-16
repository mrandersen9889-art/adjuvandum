/**
 * The Tutorial's lessons (written 2026-12-04, last, as the author planned). The lesson plan is
 * the Menu map (author, 2026-12-03): the same stops in the same order (mapStops). Each stop has a
 * lesson: what the place is for and how it feeds the next part, plus one first thing to try.
 * tests/tutorial.test.ts fails if a stop on the map has no lesson, so a new screen needs one.
 */
import type { MapStop } from './menuMap';

export interface Lesson {
  /** What this place is for, and how it connects to the rest. */
  text: string;
  /** One first thing to do here. */
  tryThis?: string;
}

/** Every stop on the map; Emergency home is reached by Declare emergency, not as a stop of its own. */
export const LESSONS: Record<Exclude<MapStop['id'], 'emergency'>, Lesson> = {
  dashboard: {
    text: 'Every session starts here. The Dashboard sums up the household: its purpose statement, how many days each lifeline covers, the last Bug-Out Test (if you leave), how each person is eating this week against the 2/3 floor (once meals are logged), and this week’s most useful actions.',
    tryThis: 'Pick an action near the top of the list. Each one opens the screen, and often the very field, it needs.',
  },
  household: {
    text: 'The facts start with the people. Each member’s birth date, sex, height, weight and activity level set their daily calorie and nutrient needs, and every readiness score is measured against those needs. Allergies and diet restrictions keep unsafe foods out of each person’s share.',
    tryThis: 'Add each person who lives with you, then their role, skills and allergies.',
  },
  medicines: {
    text: 'Each person’s medicines and supplements, and the shared cabinet: dose, times, prescriber, refills and days left. Days left here count toward the health lifeline.',
    tryThis: 'Enter any daily prescription first. It is often the first thing to run out.',
  },
  relationships: {
    text: 'The people beyond your own walls: family, friends, neighbors, parish and trades. Record what each one can do, the tools they have, how to reach them with no phone or internet, and the help given and received.',
    tryThis: 'Add the three people you would turn to first, each with a way to reach them offline.',
  },
  community: {
    text: 'The Village: households you have met in person and paired with. You meet once, face to face, and check that a six-digit number matches. After that you swap news and trade at the Table over Wi-Fi or Bluetooth, with no internet. You choose what each household sees; your items and where they are kept are never shared.',
    tryThis: 'Read How the Village works first, then use Start here › 1 Meet with a household you trust.',
  },
  fellowship: {
    text: 'The few households of your village you would stand beside: close friends who plan together. These ties are checked twice a year.',
    tryThis: 'Once you have met a household in the Village, invite it here if you plan together.',
  },
  villageguide: {
    text: 'The plain-words guide to the Village and the Fellowship: meeting in person, preparing a visit, the Table, sealing and parting, requests, and keeping ties true. Read it before your first meeting.',
  },
  inventory: {
    text: 'Inventory is for hunkering down: what the household has to stay at home on. Kits are for bugging out: what goes with you if you must leave. Inventory holds everything the household has: each product, each lot with its date, and where it is kept. Water, Meals and Radio are its tabs; Fuel & Heating, Kits, Locations and Shopping trip sit under it in the menu. Meals goes in three steps: 1. Food, a plate built from stock, portion by portion; 2. Burner, only if it is cooked: the stove and the minutes on the flame, and, if ticked, its fuel taken out of stock; 3. The meal, its nutrition and each person’s share of their day, and who ate it, which takes the food from stock. A logged meal can be modified or undone under The day. On each product’s page, the Planning card marks it critical and sets how much you use a week; that use rate turns stock into days.',
    tryThis: 'Create an entry for your stored water, then for a few staple foods, and set the use per week on each.',
  },
  shopping: {
    text: 'What to buy next, by store and by need, with what it will cost. Check things off in the store and put them away in one step; they land in the Inventory.',
  },
  kits: {
    text: 'Kits are for bugging out; Inventory is for hunkering down. Each backpack and each vehicle is a place of its own here, so what is packed for leaving is counted apart from what stays home. Planning what goes if you must leave: how much each person can carry, and each kit with what is in it and what it weighs. The vehicles live here too (card 2. Vehicles), with the fuel each one keeps for leaving. That gasoline is set aside apart from the rest: when staying home runs short, the generator and small engines draw first, and the fuel for leaving is kept unless the plan says otherwise.',
    tryThis: 'Make one kit per person and see whether its weight is within what they can carry. Then add the car, with the gallons to keep for leaving.',
  },
  locations: {
    text: 'Locations, under Inventory: every place things are kept (home, rooms, shelves, vehicles, caches), and what each place is for. Hunkering down: stock to stay home on. Bugging out: what is packed to leave with. A place can be both, like a garage that holds the stockpile and the go-bags, or a pantry closet with a kit on its floor. A place added inside another starts as that one is; kits and vehicles start as bugging out. Goods move between places by Kits › Pack (into a kit), a product’s lot › Move, or Take › Moved?',
    tryThis: 'Add your home and one room in it, then a kit in Kits, and see the kit listed here as bugging out. Tick Bugging out on the garage if your go-bags hang there.',
  },
  fuel: {
    text: 'Fuel & Heating, under Inventory: everything that burns fuel for heat (cooking, heating, light and engines), in three tabs. 1. Fuel: what you have, each container with the fuel in it as printed on it (added here or in Inventory, it is in both). 2. Burners: what burns it, picked from the list of common burners (added here, it waits, stored). 3. Stock and Use: each burner with one fuel at a time, where it runs and its setting (Low, Medium or High), checked against the safety sources (an unsafe combination is refused, and kept only after two warnings); then In use or Stored and how long a day, and a table of how long the fuel lasts at each setting. A container used up is taken out there too. Only tab 3 flows into Readiness. Fuel kept for leaving is set on each vehicle in Kits.',
    tryThis: 'Add your heater, choose where it runs and 4 hours a day, and read the one line for its fuel. Then mark a spare heater Stored and see that the line does not change.',
  },
  readiness: {
    text: 'The assessment begins: what the facts mean. Days of supply for each need, then If you leave: the same days set out like a balance sheet (total on hand, less what is packed in kits, less what is in other bug-out places, equals what stays home). Then the seven lifelines (how long you can hold out), pathways (how many ways each need can be met), what depends on what, outside dependencies, and Who goes? when someone must leave the house.',
    tryThis: 'Find the shortest lifeline. That is where to work first.',
  },
  testrun: {
    text: 'A drill on paper for staying home: choose a scenario and see what runs out first. It ends with strengths, weaknesses, opportunities and threats, and each action can become a goal.',
    tryThis: 'Run the scenario most likely where you live.',
  },
  risk: {
    text: 'Managing risk, step two: every scenario scored how likely (your rating) times how bad (worked out from your supplies), against the tolerance chosen in Household. Each risk gets a response (accept, avoid, mitigate, share or transfer), an owner and a next step, which can become a goal. The Risk report in Reports gathers it all on one page.',
    tryThis: 'Rate the likelihood of the first three scenarios.',
  },
  bugouttest: {
    text: 'The same test for leaving home, with two answers: leave right now, with only the kits, or with time to get ready, when the places ticked for bugging out on Locations go too (and the vehicle, when driving). What runs out first at 1, 3, 7 and 30 days, what each person carries on foot, and the vehicle’s range. Every run is kept, so you can see leaving get safer; the Dashboard shows the last one.',
  },
  network: {
    text: 'Your ties seen as a network: the single points of failure, the bridges and what is left without them, tie quality, who takes charge, and the stages of an emergency.',
  },
  socialmap: {
    text: 'Everyone the household knows, drawn in rings from the household outward, with tie strength and crisis trust, and how the circles have changed over time.',
  },
  reports: {
    text: 'One-page reports on screen, as PDF or CSV: readiness, meals and rations (how each person is eating, the week and the whole emergency), the Bug-Out Test runs, the Village, the Principles, and Stewardship (the position, the flows, the count, the steward’s report and the budget). They are what you print, file or bring to a meeting.',
  },
  plans: {
    text: 'Planning answers the assessment, starting with one plan per event (tornado, fire, evacuation, shelter in place): roles, the communications plan, child pickup, utility shutoffs, a printable one-page plan, and the drill log. One list of who does what serves every plan; every plan needs someone who gets the computer and backup energy sources (the app is only as good as the power that runs it); each plan shows the duties it still needs (Household › Undesignated roles is where to give them, never forced). Each plan also says whether to protect the fuel for leaving: on for evacuations and anything longer than 3 days, off for a short stay at home, and the household can change it.',
    tryThis: 'Write the plan for the event you found most likely, and print its one page.',
  },
  tasks: {
    text: 'The work that keeps things going: meals, maintenance, projects, drills and routines. Doing a task records what it uses up and what it uses without using up, in one step, and recurring tasks come due in the weekly digest.',
  },
  skills: {
    text: 'Each person’s skills at four levels (Novice, Practiced, Proficient, Can teach) and their certifications. Skills open new pathways and are what you can teach in the Village.',
  },
  goals: {
    text: 'The milestone ladder from 72 hours to 5 years, stock targets and monthly pacing. Actions from the tests become goals here, and goals show whether you are on pace.',
    tryThis: 'Set the first rung: 72 hours for everyone in the household.',
  },
  giving: {
    text: 'The compassion budget: what can be given without dropping below a 3-month supply, near-expiry goods to pass on, skills and time, and the record of gifts.',
  },
  library: {
    text: 'Knowledge to look things up in: guides and quick cards, manuals, skills and roles, herbs and fungi with their look-alike warnings, your finds, practice, and the printed binder.',
    tryThis: 'Open Guides and cards and read one card for the event you planned for.',
  },
  calculator: {
    text: 'Calculator, under Library: a scientific calculator, a converter between metric (as in Europe), US and British imperial measures, each labeled (length, area, volume, weight, temperature, speed, fuel economy, energy, pressure), and kitchen measures, which turn cups and spoons into weights for a chosen food from USDA’s household measures. Nothing here is saved.',
    tryThis: 'Convert 5 US gallons of water to liters, then turn 2 cups of rice into grams.',
  },
  bugout: {
    text: 'Leaving home for real: everything marked to grab or pack, who carries what, and going.',
  },
  where: {
    text: 'Where am I now finds your position from a ZIP code or coordinates, on the U.S. National Grid, for when you are away from home or lost. It is in the lower-left of the sidebar.',
  },
  declare: {
    text: 'Declare emergency turns the whole app into Emergency mode: dark, still, and showing only the event, the rations, the plan, contacts, shutoffs and pickup. Ctrl+E turns it on and off. The tour never presses it for you.',
  },
  search: {
    text: 'Search finds any screen or action by name. Press Ctrl+K anywhere.',
  },
  menumap: {
    text: 'The Menu map shows every stop of this tour on one page, in the sidebar’s order. Use it to jump straight to any place.',
  },
  lock: {
    text: 'Lock closes the app behind your PIN at once (Ctrl+L). The tour never presses it for you.',
  },
  settings: {
    text: 'Appearance, text size and high contrast; security (the PIN and the recovery key); this household’s name at sign-in, when several households share the computer; moving to a new device (by Wi-Fi, Bluetooth or USB stick, still encrypted, then keep a copy or remove it here); backups to a stick; currency; motion and sound; and newer public data.',
    tryThis: 'Make a backup to a USB stick, and keep the printed recovery key somewhere safe.',
  },
  about: {
    text: 'The name and its origin in Psalm 69:2, the app’s purpose, the eight principles behind it, the terms of use, the license and the credits.',
  },
  tutorial: {
    text: 'That is the whole app. Start the tour again from here any time, or begin at any stop.',
  },
};
