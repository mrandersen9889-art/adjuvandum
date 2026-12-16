/**
 * Which screen is showing, plus a short history for the Back action.
 * The sidebar, Ctrl+K search and links all navigate through `go`.
 */

export type ScreenId =
  | 'dashboard'
  | 'household'
  | 'inventory'
  | 'shopping'
  | 'medicines'
  | 'skills'
  | 'goals'
  | 'tasks'
  | 'giving'
  | 'readiness'
  | 'library'
  | 'calculator'
  | 'relationships'
  | 'plans'
  | 'emergency'
  | 'bugout'
  | 'kits'
  | 'fuel'
  | 'locations'
  | 'testrun'
  | 'risk'
  | 'bugouttest'
  | 'network'
  | 'socialmap'
  | 'community'
  | 'fellowship'
  | 'villageguide'
  | 'reports'
  | 'settings'
  | 'about'
  | 'tutorial'
  | 'menumap';

export interface ScreenDef {
  id: ScreenId;
  title: string;
  /** Shown on placeholder screens until the phase that builds them. */
  phase?: number;
  blurb: string;
  inSidebar: boolean;
}

export const SCREENS: ScreenDef[] = [
  { id: 'dashboard', title: 'Dashboard', inSidebar: true, blurb: 'Readiness at a glance: purpose statement, each FEMA lifeline in days beside how many ways its needs can be met, the last Bug-Out Test, how everyone is eating this week, and this week’s top actions.' },
  { id: 'household', title: 'Household', inSidebar: true, phase: 1, blurb: 'A profile for each household member: birth date, sex, height, weight, activity level, blood type, allergies, medical history, skills and hobbies. Profiles set each person’s daily calorie and nutrient needs, which drive every readiness score.' },
  { id: 'inventory', title: 'Inventory', inSidebar: true, phase: 1, blurb: 'Every product and lot, by category and location, with Create New Entry and Quick save.' },
  { id: 'shopping', title: 'Shopping trip', inSidebar: true, blurb: 'The stockpile’s list by store and need tier: how much you will spend, split across needs, checked off in the store and put away in one step. Everyday supplies are not tracked; they are used first.' },
  { id: 'medicines', title: 'Medicines', inSidebar: true, blurb: 'Each person’s medicines and supplements, and the shared cabinet: dose, times, prescriber, pharmacy, refills and days left, with children’s doses from published tables.' },
  { id: 'skills', title: 'Skills', inSidebar: true, blurb: 'Each person’s skills at four levels (Novice, Practiced, Proficient, Can teach) and certifications.' },
  { id: 'goals', title: 'Goals', inSidebar: true, blurb: 'The milestone ladder from 72 hours to 5 years, stock targets, and monthly pacing.' },
  { id: 'tasks', title: 'Tasks', inSidebar: true, blurb: 'Reusable tasks (meals, maintenance, projects, drills, routines) that post what they use in one step; recurring tasks come due in the digest.' },
  { id: 'giving', title: 'Giving', inSidebar: true, blurb: 'The compassion budget: what can be given without going below a 3-month supply, the giving reserve, near-expiry goods, skills and time, and the record of gifts.' },
  { id: 'readiness', title: 'Readiness', inSidebar: true, blurb: 'Days of supply in detail, what stays home if you leave, the seven lifelines, pathways for each need, and outside dependencies.' },
  { id: 'calculator', title: 'Calculator', inSidebar: true, blurb: 'Under Library: a scientific calculator, a converter between metric, US and British imperial measures (length, area, volume, weight, temperature, speed, fuel economy, energy, pressure), and kitchen measures, cups and spoons to weights by food.' },
  { id: 'library', title: 'Library', inSidebar: true, blurb: 'Guides, quick cards, manuals and your own documents; herbs and fungi with both evidence tiers and look-alike warnings; finds, practice and the printed binder.' },
  { id: 'relationships', title: 'Relationships', inSidebar: true, blurb: 'Human capital: household, family, friends, neighbors, parish and trades, with skills, tools, offline contact, availability by scenario and help given and received.' },
  { id: 'plans', title: 'Emergency Plans', inSidebar: true, blurb: 'One plan per event (tornado, fire, evacuation, shelter-in-place): roles, communications plan, child pickup, utility shutoffs, a printable one-page plan, and the drill log.' },
  { id: 'kits', title: 'Kits', inSidebar: true, blurb: 'Planning what goes: how much each person can carry, and each kit with what is in it and what it weighs.' },
  { id: 'locations', title: 'Locations', inSidebar: true, blurb: 'Every place things are kept, and what each is for: hunkering down, bugging out, or both; and how goods move between them.' },
  { id: 'fuel', title: 'Fuel & Heating', inSidebar: true, blurb: 'Everything that burns fuel for heat: your fuel, your stoves, heaters, lights and engines (in use or stored), how long the fuel lasts, and the combinations that are unsafe.' },
  { id: 'bugout', title: 'Bug out', inSidebar: true, blurb: 'Leaving home: everything marked to grab or pack, who carries what, and going.' },
  { id: 'emergency', title: 'Emergency home', inSidebar: false, blurb: 'Emergency mode: the event and its day, critical alerts, rations, the plan, contacts, shutoffs and pickup, and the ways to respond.' },
  { id: 'testrun', title: 'Hunker-Down Test', inSidebar: true, blurb: 'Scenario drills from FEMA, Ready.gov, CISA, CDC and BLS: what runs out first, a SWOT analysis, and actions that become goals.' },
  { id: 'risk', title: 'Risk', inSidebar: true, blurb: 'Every scenario scored likelihood × severity against the household’s risk tolerance, biggest first, each with a response, an owner and a next step.' },
  { id: 'bugouttest', title: 'Bug-Out Test', inSidebar: true, blurb: 'Leaving home, two answers: right now with only the kits, or with time to get ready, when the places ticked for bugging out go too (and the vehicle, when driving). What runs out first at 1, 3, 7 and 30 days, carrying on foot, the kits’ gaps and the vehicle’s range; every run kept.' },
  { id: 'network', title: 'Network', inSidebar: true, blurb: 'Your ties as a network: single points of failure, your bridges and what is left without them, tie quality, bonding, bridging and linking, who takes charge, the stages of an emergency, and repair and drill times.' },
  { id: 'community', title: 'Village and Barter', inSidebar: true, blurb: 'The households you have met and paired with in person: meet, swap news, what you share with each (never items or where they are kept), trades at the Table, and the aid ledger. The Fellowship and How the Village works are tabs here.' },
  { id: 'fellowship', title: 'Fellowship', inSidebar: false, blurb: 'The households of your village you would stand beside: close friends who plan together, checked twice a year.' },
  { id: 'villageguide', title: 'How the Village works', inSidebar: false, blurb: 'Connecting with other households: the Village and the Fellowship, meeting once in person, swapping news when you arrive and before you part, requests, and keeping ties true.' },
  { id: 'socialmap', title: 'Social Map', inSidebar: true, blurb: 'Everyone the household knows, in rings from the household outward: tie strength, crisis trust, organizations, who knows whom, and how the circles have changed over time.' },
  { id: 'reports', title: 'Reports', inSidebar: true, phase: 8, blurb: 'One-page reports, on screen and as PDF or CSV.' },
  { id: 'settings', title: 'Settings', inSidebar: true, blurb: 'Appearance, text size, security, backups and exports.' },
  { id: 'about', title: 'About', inSidebar: false, blurb: 'The name, its origin in Psalm 69:2, and the app’s purpose.' },
  { id: 'menumap', title: 'Menu map', inSidebar: false, blurb: 'The whole app on one page: every screen in the sidebar’s order, its tabs, and what each is for. The Tutorial follows it as its lesson plan.' },
  { id: 'tutorial', title: 'Tutorial', inSidebar: false, blurb: 'A guided walk through the app: where each part is, what it is for, and how the parts work together.' },
];

export const nav = $state({ current: 'dashboard' as ScreenId, history: [] as ScreenId[] });

/**
 * A product to open on arrival at Inventory, and which field to bring
 * forward ("use_rate" or "critical"). Inventory takes it and clears it.
 */
export const pending = $state({
  product: null as null | { id: string; focus: 'use_rate' | 'critical' | null },
  /** A Library guide or manual to open on arrival at the Library. */
  guide: null as null | { id: string; title: string },
  /** Where to land on Goals: 'active' (the Active goals heading), 'targets' (Stock targets) or a goal id. */
  goal: null as null | string,
  /** A person to open on arrival: a household member (Household) or a contact (Relationships). */
  person: null as null | string,
  /** Open the Library on its Manuals tab (the books beside the installer, 2026-12-04). */
  books: false,
  /** A product to start a gift of on arrival at Giving (Take › Give it, audit E2, 2026-12-11). */
  give: null as null | { id: string; name: string },
  /** Open Inventory on its Meals tab (Take › Meals, 2026-12-11). */
  meals: false,
  /** Open Skills with this person chosen (the profile's Skills link, audit P2). "" = no one chosen. */
  skillsPerson: null as null | string,
  /** Open Medicines at this person's medicines, or adding one for them (the profile's Medicines link, 2026-12-15). */
  medsPerson: null as null | string,
  /** A duty to choose someone for, on arrival at Household › Undesignated roles (Plans › Choose someone, audit L1). */
  duty: null as null | string,
  /** A skill to practice: the Library opens on Practice, at a guide for it when one matches (Skills, audit L2). */
  practice: null as null | string,
  /** A lifeline to open Readiness at (the Dashboard's lifeline table, audit A2). */
  lifeline: null as null | string,
  /** A report to open on arrival at Reports. */
  report: null as null | string,
  /** Open Fuel & Heating (its own screen since 2026-12-11), at a part of it ('add': Add a stove, heater or light). */
  stoves: null as null | 'top' | 'add',
});

/** Fuel & Heating, from anywhere (author, 2026-12-07: "communicate to me that to see more
 *  information, I need to go to another page (ideally with hyperlink)"). */
export function openStoves(at: 'top' | 'add' = 'top'): void {
  pending.stoves = at;
  if (nav.current !== 'fuel') go('fuel');
}

export function openReport(key: string): void {
  pending.report = key;
  if (nav.current !== 'reports') go('reports');
}

/** Open someone's profile: Household for a member, Relationships for anyone else. */
export function openPerson(id: string, member: boolean): void {
  pending.person = id;
  go(member ? 'household' : 'relationships');
}

export function openGoals(target: string = 'active'): void {
  pending.goal = target;
  if (nav.current !== 'goals') go('goals');
}

export function openGuide(id: string, title: string): void {
  pending.guide = { id, title };
  if (nav.current !== 'library') go('library');
}

export function openProduct(id: string, focus: 'use_rate' | 'critical' | null = null): void {
  pending.product = { id, focus };
  if (nav.current === 'inventory') {
    // Already there: Inventory watches `pending` and opens it.
    return;
  }
  go('inventory');
}

export function go(id: ScreenId): void {
  if (id === nav.current) return;
  nav.history.push(nav.current);
  if (nav.history.length > 50) nav.history.shift();
  nav.current = id;
}

export function back(): void {
  const prev = nav.history.pop();
  if (prev) nav.current = prev;
}

export function resetNav(start: ScreenId = 'dashboard'): void {
  nav.current = start;
  nav.history = [];
}

export function screenDef(id: ScreenId): ScreenDef {
  return SCREENS.find((s) => s.id === id)!;
}

/**
 * The sidebar, in the order data flows (user decision 2026-11-20, "Effective
 * Ordering"): the Dashboard, then Parameters (the facts), Assessment (what
 * they mean: what fails first), Planning (the answers to the assessment), and
 * Action in the lower-left corner (Library, Bug out, Declare emergency). It is
 * a loop: acting changes the parameters, and the next assessment measures it.
 */
export interface MenuGroup {
  label: string | null;
  items: { id: ScreenId; indent?: boolean }[];
}
export interface MenuStage {
  stage: string | null;
  groups: MenuGroup[];
}
export const MENU: MenuStage[] = [
  { stage: null, groups: [{ label: null, items: [{ id: 'dashboard' }] }] },
  {
    stage: 'Parameters',
    groups: [
      { label: 'People', items: [{ id: 'household' }, { id: 'medicines', indent: true }, { id: 'relationships' }, { id: 'community', indent: true }] },
      { label: 'Supplies', items: [{ id: 'inventory' }, { id: 'shopping', indent: true }, { id: 'kits', indent: true }, { id: 'fuel', indent: true }, { id: 'locations', indent: true }] },
    ],
  },
  { stage: 'Assessment', groups: [{ label: null, items: [{ id: 'readiness' }, { id: 'testrun' }, { id: 'risk', indent: true }, { id: 'bugouttest' }, { id: 'network' }, { id: 'socialmap', indent: true }, { id: 'reports' }] }] },
  {
    stage: 'Planning',
    groups: [
      { label: null, items: [{ id: 'plans' }] },
      { label: 'Doing', items: [{ id: 'tasks' }] },
      { label: 'Growing', items: [{ id: 'skills' }, { id: 'goals' }, { id: 'giving' }] },
    ],
  },
];
/** Reference and action, in the lower-left corner above Search, Lock, Settings and About. */
/** Library's Calculator sits under it (author, 2026-12-14: "a subordinate module under Library on the menu"). */
export const CORNER: { id: ScreenId; indent?: boolean }[] = [{ id: 'library' }, { id: 'calculator', indent: true }, { id: 'bugout' }];

/** Give a product from Giving, where the 3-month floor is checked and the gift recorded (audit E2, 2026-12-11). */
export function openGiving(id: string, name: string): void {
  pending.give = { id, name };
  if (nav.current !== 'giving') go('giving');
}

/** Inventory › Meals, from anywhere (Take › Meals ›, 2026-12-11). */
export function openMeals(): void {
  pending.meals = true;
  if (nav.current !== 'inventory') go('inventory');
}

/** Village and Barter is one sidebar entry; the Fellowship and How the Village works are its tabs (audit P1, 2026-12-11). */
export const VILLAGE_TABS: { id: ScreenId; label: string }[] = [
  { id: 'community', label: 'Village' },
  { id: 'fellowship', label: 'Fellowship' },
  { id: 'villageguide', label: 'How the Village works' },
];
/** The sidebar entry a screen sits under: the Village tabs all sit under Village and Barter. */
export function sidebarHome(id: ScreenId): ScreenId {
  return VILLAGE_TABS.some((t) => t.id === id) ? 'community' : id;
}

/** The Skills screen, with this person chosen in Add a skill (the profile's Skills link, audit P2, 2026-12-11). */
export function openSkills(personId: string | null): void {
  pending.skillsPerson = personId ?? '';
  if (nav.current !== 'skills') go('skills');
}

/** Medicines, at this person (the profile's Medicines link, flowchart gap, 2026-12-15). */
export function openMedicines(personId: string | null): void {
  pending.medsPerson = personId ?? '';
  if (nav.current !== 'medicines') go('medicines');
}

/** Household › Undesignated roles, at this duty (Plans › Choose someone ›, audit L1, 2026-12-11). */
export function openDuty(duty: string): void {
  pending.duty = duty;
  if (nav.current !== 'household') go('household');
}

/** The Library's Practice tab, at a guide for this skill when one matches (Skills › Practice it, audit L2, 2026-12-11). */
export function openPractice(skill: string): void {
  pending.practice = skill;
  if (nav.current !== 'library') go('library');
}

/** Readiness, on Lifelines, at this lifeline (the Dashboard's table, audit A2, 2026-12-11). */
export function openLifeline(id: string): void {
  pending.lifeline = id;
  if (nav.current !== 'readiness') go('readiness');
}
