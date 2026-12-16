/**
 * The interface's only doorway to the Rust backend.
 *
 * Each function calls one command listed in src-tauri/src/commands/mod.rs.
 * Keeping them all here means screens never deal with raw command names, and
 * tests can swap this one module for a fake backend.
 */
import { invoke } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';

export type Phase = 'setup' | 'locked' | 'unlocked';

export interface Status {
  phase: Phase;
  lockoutSeconds: number;
  /** Kids' mode is on for this household member (Phase 10). */
  kids?: string | null;
  /** The practice household is open (author, 2026-12-07). */
  practice?: boolean;
}

/** Kids' mode (src-tauri/src/kids). */
export interface KidChore { id: string; name: string; kind: TaskKind; due: boolean; overdue: boolean; doneToday: boolean; nextDue: string | null; everyDays: number | null }
export interface KidSkill { skill: string; family: string | null; level: number; levelName: string; lastPracticed: string | null; practicedToday: boolean; about: string | null; start: string | null }
export interface KidsPage { personId: string; name: string; age: number; chores: KidChore[]; skills: KidSkill[] }

export interface ChangeRow {
  occurred_at: string;
  entity: string;
  entity_id: string | null;
  action: string;
  summary: string;
}

export interface AppInfo {
  name: string;
  version: string;
  buildDate: string;
  dataDir: string;
  backupsDir: string;
}

/** Phase 10: backup files for a stick, and the restore drill (src-tauri/src/backup). */
/** Phase 10: newer public data (src-tauri/src/updates). */
export interface ItemChange { product: string; food: string; before: number | null; after: number | null; others: string[] }
export interface UsdaReport { status: 'up_to_date' | 'updated' | 'format_changed'; current: string; newest: string | null; message: string; added: number; removed: number; changed: number; items: ItemChange[] }
export interface DataUpdates { usdaInUse: string; usdaBuiltIn: string; usdaWaiting: string | null; lastChecked: string | null; lastReport: UsdaReport | null; radioDownloadedOn: string | null; history: CheckRecord[] }
export interface CheckRecord { on: string; source: string; status: 'updated' | 'up_to_date' | 'partly' | 'format_changed' | 'failed'; message: string }

export interface BackupState { lastMade: string | null; lastPlace: string | null; lastDrill: string | null; drillSummary: string | null }
export interface BackupMade { path: string; sizeBytes: number; sameDrive: boolean }
export interface BackupSummary {
  made: string; appVersion: string; schema: 'same' | 'older' | 'newer'; people: number; products: number; lots: number; photos: number;
  guides: number; lastChange: string | null; sound: boolean; sizeBytes: number; household: string | null;
}
/** A household's data that a restore set aside (backups\before-restore). */
export interface KeptCopy { stamp: string; replaced: string; sizeBytes: number }

/** The Library's books on this computer, by download (2026-12-03). */
export interface BookPack { number: number; name: string; zip: string; have: number; total: number }
export interface BooksStatus { have: number; total: number; bytesHere: number; packs: BookPack[] }
export interface AddBooksReport { added: number; already: number; damaged: string[] }
export interface CopyBooksReport { copied: number; already: number; damaged: string[]; folder: string }
/** While books are added or copied: [done, to do, the title being copied]. */
export type BooksProgress = [number, number, string];

// ---------------------------------------------------------------- Phase 1 types

export interface Subcategory { id: string; name: string }
export interface Category { id: string; code: number; name: string; subcategories: Subcategory[] }

export interface FieldDef {
  key: string;
  label: string;
  kind: 'text' | 'number' | 'integer' | 'date' | 'choice' | 'yesno' | 'rating';
  unit: string | null;
  options: string[] | null;
  help: string | null;
  section: string | null;
  collapsed: boolean;
}

export type EntityType =
  | 'catalog_item' | 'product' | 'location' | 'person' | 'stress_event'
  | 'guide' | 'forage_find' | 'photo' | 'practice_log' | 'skill' | 'task' | 'goal';
export interface Hit { kind: EntityType; id: string; name: string; detail: string }

export interface LinkView {
  id: string;
  linkType: string;
  label: string;
  otherType: EntityType;
  otherId: string;
  otherName: string;
  origin: 'household' | 'seed';
}

export interface CatalogEntry {
  id: string;
  name: string;
  categoryId: string;
  subcategoryId: string | null;
  what: string | null;
  howUsed: string | null;
  tags: string | null;
  source: string | null;
  extra: Record<string, string>;
  links: LinkView[];
}

export type HeldFor = 'household' | 'giving_reserve' | 'lendable';
export interface ProductInput {
  catalogItemId?: string | null;
  /** What the person confirmed for a plant or fungus; the backend checks it. */
  safety?: SafetyAck | null;
  name: string;
  brand?: string | null;
  categoryId: string;
  subcategoryId?: string | null;
  unit?: string | null;
  condition?: string | null;
  notes?: string | null;
  attributes?: Record<string, unknown>;
  minOnHand?: number | null;
  burnRateEstimate?: number | null;
  leadTimeDays?: number | null;
  renewable?: 'renewable' | 'non_renewable' | 'unknown';
  critical?: boolean;
  redundancyTarget?: number | null;
  safetyStock?: number | null;
  usesCount?: number | null;
  planTag?: 'staple' | 'experiment' | null;
  heldFor?: HeldFor;
  incomplete?: boolean;
}

export interface LotInput {
  quantity: number;
  acquiredOn: string;
  expiresOn?: string | null;
  dateType?: 'best_by' | 'use_by' | 'none';
  costCents?: number | null;
  /** Paid in another currency than the household's (ISO code); null for the household's. */
  currency?: string | null;
  notes?: string | null;
  /** Adding stock to a plant or fungus: the same safety gates as a new entry. */
  safety?: SafetyAck | null;
}
export interface Split { locationId: string | null; quantity: number }

export interface Flow {
  onHand: number;
  burnRateActual: number | null;
  burnRateScheduled: number | null;
  burnRateEstimate: number | null;
  burnRate: number | null;
  leadTimeDays: number | null;
  safetyStock: number;
  reorderPoint: number;
  belowReorderPoint: boolean;
  daysOfCoverage: number | null;
  critical: boolean;
  redundancyTarget: number | null;
  hasSpare: boolean | null;
  /** Units inside each container (pills per bottle), when set; use rates then count these units. */
  unitsPerPackage: number | null;
  unitName: string | null;
  onHandUnits: number | null;
  burnRateContainers: number | null;
}

export interface ProductRow {
  id: string;
  name: string;
  brand: string | null;
  category: string;
  subcategory: string | null;
  unit: string;
  onHand: number;
  incomplete: boolean;
  critical: boolean;
  belowReorderPoint: boolean;
  daysOfCoverage: number | null;
  needsSpare: boolean;
  singlePlace: boolean;
  nextExpiry: string | null;
  /** The spec's category number (1-9). */
  categoryCode: number;
  /** A dated lot on hand, or food, water or medicine. */
  perishable: boolean;
  /** Food, water or medicine with no date entered yet. */
  needsDate: boolean;
  /** The household's tick for a non-perishable. */
  keepKind: 'used_up' | 'kept' | null;
}

export interface LotRow {
  id: string;
  quantity: number;
  onHand: number;
  location: string | null;
  /** The place's id (taking asks which place, 2026-12-10). */
  locationId: string | null;
  acquiredOn: string;
  recordedAt?: string;
  expiresOn: string | null;
  dateType: string;
  costCents: number | null;
  currency?: string | null;
}

export interface ProductDetail extends Required<Omit<ProductInput, 'attributes'>> {
  id: string;
  keepKind: 'used_up' | 'kept' | null;
  category: string;
  subcategory: string | null;
  attributes: Record<string, unknown>;
  fields: FieldDef[];
  lots: LotRow[];
  flow: Flow;
  dispersal: { places: string[]; atRisk: boolean };
  links: LinkView[];
  /** Set aside as needing repair: owned, not counted as ready. */
  needsRepair?: number;
  repairs?: Repair[];
}
export interface Repair { id: string; productId: string; quantity: number; whatWrong: string | null; sinceOn: string; fixedOn: string | null; fixNotes: string | null; costCents?: number | null; currency?: string | null }

export interface StewardCountLine {
  id: string; lotId: string; productId: string; name: string; unit: string; place: string | null; expected: number; counted: number | null; reason: string | null; likely: string[];
}
export interface StewardCount { id: string; place: string; vitalOnly: boolean; startedOn: string; status: string; postedOn: string | null; postedBy: string | null; lines: StewardCountLine[] }
export interface StewardOpenDifference { lineId: string; name: string; place: string | null; difference: number; countedOn: string; reason: 'open' | 'moved' }
export interface StewardState {
  periodKind: 'monthly' | 'quarterly'; nextFrom: string; nextTo: string; openCount: StewardCount | null; openDifferences: StewardOpenDifference[];
  reasons: [string, string][]; emergency: boolean;
}
export interface RoleStep {
  level: number; levelName: string; title: string; expected: string; skills: { name: string; holders: string[] }[]; reachedBy: string[];
}
export interface RolePage {
  key: string; name: string; what: string; families: string[]; minAge: number; physical: string; settings: string[]; goals: string[]; tasks: string[];
  steps: RoleStep[]; takenBy: { name: string; step: string | null; next: string | null }[]; reading: { id: string; title: string; kind: string }[];
}
export interface RadioEntry {
  service: string; serviceLabel: string; channel: string; freqMhz: number; purpose: string; distanceMi: number | null; notes: string | null;
  source: 'plan' | 'local' | 'ours'; customId: string | null; canHear: boolean; canTalk: boolean;
  /** AM/FM: marked from the state's Emergency Alert System plan (LP-1, PEP...). */
  eas?: string | null;
}
export interface RadioGear { id: string; name: string; hears: string[]; talks: string[]; antenna: string | null; notes: string | null }
export interface RadioCounty { same: string; county: string; transmitters: string }
export interface RadioView {
  home: string | null; downloadedOn: string | null; downloadNote: string | null; entries: RadioEntry[]; gear: RadioGear[]; counties: RadioCounty[];
  county: RadioCounty | null; services: [string, string, string][];
}
export interface WaterGroup {
  lotId: string; productId: string; name: string; container: string; locationId: string | null; place: string | null; containers: number;
  capacityEach: number | null; gallonsEach: number | null; gallons: number; sealed: boolean; filledOn: string; refreshBy: string | null; due: boolean;
}
export interface WaterSource { id: string; name: string; kind: string; kindLabel: string; place: string | null; capacityGal: number | null; treat: boolean; notes: string | null }
export interface WaterView {
  groups: WaterGroup[]; storedGal: number; emptyGal: number; people: number; perPersonDayGal: number; days: number | null; goalDays: number; goalGal: number;
  unknown: number; due: number; sources: WaterSource[]; containers: [string, number][]; sourceKinds: [string, string][];
}
export interface AddWater {
  container: string; sizeGal?: number | null; count: number; locationId: string | null; filledEach?: number | null; sealed: boolean; on: string; printedDate?: string | null;
}
export interface WaterSourceInput { name: string; kind: string; place?: string | null; capacityGal?: number | null; treat: boolean; notes?: string | null }
// Inventory › Fuel & Heating (author, 2026-12-05): a sourced table, and the household's own stoves.
export interface StoveSaid { text: string; source: string }
export interface StoveRow {
  id: string; group: 'standard' | 'lesser' | 'homestead'; name: string; fuelType: string | null; stoves: string; unitFamily: 'weight' | 'volume' | null;
  energy: StoveSaid[]; efficiency: StoveSaid[]; burner: StoveSaid | null; fill: (StoveSaid & { amount: number; unit: string; minutes: number }) | null;
  boil: StoveSaid[]; perLiter: (StoveSaid & { amount: number; unit: string }) | null; bulk: StoveSaid | null; cold: StoveSaid | null; indoor: StoveSaid;
  storage: StoveSaid | null; hazards: StoveSaid[];
  /** Energy as numbers, each from one of the energy statements (author, 2026-12-07). */
  heat: StoveHeat[];
  /** The add-on pack the row came from; null when built in. */
  pack: string | null;
}
// Add-on packs (author, 2026-12-07): data only, checked, kept in the encrypted database.
export interface PackInfo { id: string; kind: string; name: string; version: string; author: string; about: string; sha256: string; rowNames: string[]; usedBy: string[]; addedAt: string | null }
export interface PackPreview { pack: PackInfo | null; problems: string[]; replaces: string | null }
export interface StoveSource { title: string; publisher: string; url: string; read: string }
export interface StoveHeat { btu: number; per: 'lb' | 'gal'; text: string; source: string }
export type BurnerPurpose = 'cook' | 'heat' | 'light';
/** One of Burners (heaters and lights: author, 2026-12-07). */
export interface Stove {
  id: string; name: string; rowId: string; rowName: string; fuelType: string | null; fuelPerMeal: number | null; fuelUnit: string | null; notes: string | null; productId: string | null;
  purpose: BurnerPurpose; btuPerHour: number | null; fuelPerHour: number | null; hoursPerDay: number | null; deviceId: string | null;
  /** The setting it runs at, and where a heater's or light's rate came from when none was entered (the list of common burners). */
  setting: string | null; rateFrom: string | null;
  /** Set when the stove has no fuel per meal of its own: the worked-out figure in fuelPerMeal, and how. */
  estimate: MealEstimate | null;
  /** Where it runs, its safe combination, and when an unsafe one was kept after two warnings (Fuel & Heating). */
  place: BurnerPlace | null; safety: SafetyVerdict; riskAcceptedAt: string | null;
  /** Stored, not in use (counts for nothing), and a cooking stove's minutes on the flame a day (Fuel & Heating, 2026-12-10). */
  stored: boolean; minutesPerDay: number | null;
}
// Inventory › Fuel & Heating › Safe combinations (author, 2026-12-10): data/reference/fuel-safety.json.
export type BurnerPlace = 'indoors' | 'vented' | 'outdoors';
export interface SafetyQuote { quote: string; source: string; publisher: string; tier: 1 | 2 }
export interface SafetyLine { rule: string; verdict: 'unsafe' | 'check' | 'caution' | 'maker_indoor'; say: string; quotes: SafetyQuote[] }
export interface SafetyVerdict { level: 'unsafe' | 'check' | 'caution' | 'none' | 'unplaced'; headline: string; lines: SafetyLine[] }
export interface SafetyBurner { purpose: string; fuel: string | null; row: string | null; device: string | null; place: BurnerPlace | null }
export interface SafetySource { tier: 1 | 2; publisher: string; title: string; url: string; read: string }
export interface SafetyReference { places: Record<BurnerPlace, string>; tiers: Record<string, string>; sources: Record<string, SafetySource>; never: { say: string; quotes: SafetyQuote[] }[] }
/** A generator, small engine or vehicle. */
export interface Engine { name: string; kind: 'generator' | 'engine' | 'vehicle'; fuelType: string | null; productId: string | null; perHourGal: number | null; reserveGal: number; safety: SafetyVerdict }
/** One fuel's uses as a tree, and the order it goes in when short (Protect the fuel for leaving on, and off). */
export interface FuelTree {
  fuelType: string; unit: string; total: number; reserve: number;
  burners: string[]; vehicles: string[]; generators: string[]; smallEngines: string[];
  protected: string[]; unprotected: string[];
}
/** The words a refused save starts with (src-tauri/src/inventory/safety.rs REFUSED). */
export const UNSAFE_REFUSED = 'UNSAFE_COMBINATION';
/** Fuel for one household meal, worked out from named sources (src-tauri/src/inventory/stoves.rs meal_estimate). */
export interface MealEstimate { amount: number; unit: string; liters: number; how: string }
export interface StoveInput {
  name: string; rowId: string; fuelPerMeal: number | null; fuelUnit: string | null; notes?: string | null;
  purpose?: BurnerPurpose; btuPerHour?: number | null; fuelPerHour?: number | null; hoursPerDay?: number | null; deviceId?: string | null; setting?: string | null;
  place?: BurnerPlace | null; acceptRisk?: boolean; minutesPerDay?: number | null;
  /** Added on 2. Burners: stored until combined and put in use on 3. Stock and Use (author, 2026-12-13). */
  startStored?: boolean;
}
/** A stove, heater or light from a named source: the list of common burners. */
export interface FuelDevice {
  id: string; use: BurnerPurpose; name: string; row: string;
  settings: { name: string; btuPerHour: number | null; fuelPerHour: { amount: number; unit: string } | null }[];
  fill: (StoveSaid & { amount: number; unit: string; hours: number }) | null; said: StoveSaid[]; indoor: StoveSaid | null;
  /** The highest elevation its maker rates it for. */
  altitude: StoveSaid | null; maxFeet: number | null;
}
/** A fuel product explained: what one container holds and what it gives on each burner. */
export interface FuelOnHand {
  productId: string; name: string; fuelType: string | null; containers: number; amount: number | null; unit: string | null; btuEach: number | null; heat: StoveHeat | null;
  lasts: { burner: string; purpose: BurnerPurpose; amount: number; what: 'meals' | 'hours' }[]; mealsEach: number | null; how: string;
}
/** One fuel: on hand, burned a day, and days with everything running. Amounts are in unit. */
export interface FuelLine {
  fuelType: string; unit: string; stock: number; btu: number | null; heat: StoveHeat | null;
  draws: { burner: string; purpose: BurnerPurpose; perDay: number | null; why: string | null; counted: boolean }[];
  cookPerDay: number; heatPerDay: number; lightPerDay: number; days: number | null;
  daysCookingOnly: number | null; daysHeatingOnly: number | null; daysLightingOnly: number | null; noSize: string[];
  /** The answer in one sentence, against the days the household plans for. */
  answer: string | null; spareDays: number | null;
  /** Fuel kept back for leaving (already out of stock), a line per vehicle; and other uses not in the days. */
  reserve: number; kept: string[]; also: string[];
}
export interface StovesView {
  rows: StoveRow[]; sources: Record<string, StoveSource>; stoves: Stove[]; fuel: FuelOnHand[]; lines: FuelLine[]; devices: FuelDevice[]; packs: PackInfo[];
  weightUnits: string[]; volumeUnits: string[];
  /** People in the household, and the worked-out fuel for one meal on each row that has one, by row id. */
  people: number; mealEstimates: Record<string, MealEstimate>;
  /** The days the household plans for (Readiness goal), and the home elevation and what it changes. */
  planDays: number; altitude: FuelAltitude | null;
  /** Generators, small engines and vehicles; each engine fuel's tree; the safety reference. */
  engines: Engine[]; trees: FuelTree[]; safety: SafetyReference;
  /** 3. Stock and Use (author, 2026-12-13): by burner id, how long its fuel lasts at Low, Medium and High. */
  levels: Record<string, LevelDays[]>;
  /** Every fuel a burner can be combined with: [row id, row name, fuel type]. */
  fuelChoices: [string, string, string | null][];
}
export interface LevelDays { name: string; figure: string; estimate: boolean; days: number | null }
export interface FuelAltitude { zip: string; feet: number; own: boolean; boilF: number; high: boolean; notes: string[]; sources: string[] }
// Inventory › Meals (author, 2026-12-05): one plate built from stock, portion by portion.
export interface MealPart { productId: string; amount: number; unit: string }
export interface MealPartLine extends MealPart {
  name: string; servings: number; labelServing: string; servingsPerContainer: number | null; portionsPerContainer: number | null;
  container: string; onHandContainers: number; platesFromStock: number | null;
}
export interface MealNutrient { key: string; name: string; unit: string; amount: number; complete: boolean; missing: string[] }
export interface MealPersonShare { personId: string; name: string; shares: [string, number][]; cannotEat: string[]; noNeeds: boolean }
export interface MealPlate { parts: MealPartLine[]; nutrients: MealNutrient[]; people: MealPersonShare[]; needsHeat: string[]; waterFloz: number; platesFromStock: number | null }
export interface SavedMeal { id: string; name: string; notes: string | null; personIds: string[]; parts: MealPart[]; kcal: number | null; platesFromStock: number | null; problem: string | null }
export interface MealFood { productId: string; name: string; units: string[]; labelServing: string; servingsPerContainer: number | null; container: string; onHand: number; missing: string | null }
export interface MealEaten { id: string; name: string; slot: string; plates: number; who: string[]; guests: number; kcalPerPlate: number | null }
export interface MealPersonDay {
  personId: string; name: string; kcal: number; proteinG: number; needKcal: number | null; needProteinG: number | null; share: number | null; underFloor: boolean; meals: number;
}
export interface MealDay { date: string; meals: MealEaten[]; people: MealPersonDay[]; floor: number }
export interface MealsView { foods: MealFood[]; saved: SavedMeal[]; people: [string, string][]; slots: [string, string][]; day: MealDay }
export interface MealInput { name: string; notes?: string | null; personIds: string[]; parts: MealPart[] }
export interface MealLogInput {
  mealId: string | null; name: string; parts: MealPart[]; eatenOn: string; slot: string; plates: { personId: string; share: number }[]; guests: number; notes?: string | null;
  /** Cooked, with its fuel taken out of stock (author, 2026-12-14: an option, never forced). */
  fuel?: { burnerId: string; minutes: number; productId: string } | null;
  /** Cooked without taking the fuel out of stock: kept so the meal can be modified as it was. */
  cooked?: { burnerId: string; minutes: number } | null;
}
/** What each person ate, day over day (audit D3). A null day: nothing logged for them. */
export interface MealStretch {
  from: string; to: string; dates: string[]; daysLogged: number; floor: number;
  people: { personId: string; name: string; days: ({ kcal: number; share: number | null; underFloor: boolean } | null)[]; daysLogged: number; daysUnder: number; averageShare: number | null }[];
}
/** A logged meal as entered, for "Modify this meal" (author, 2026-12-14). */
export interface LoggedMeal {
  id: string; mealId: string | null; name: string; eatenOn: string; slot: string; parts: MealPart[]; plates: { personId: string; share: number }[];
  guests: number; notes: string | null; cooking: { burnerId: string; minutes: number; fuelProductId: string | null } | null;
}
/** forHunker / forBugout: what the place is for (author, 2026-12-14), one or both. */
export interface LocationRow { id: string; parentId: string | null; name: string; kind: string; path: string; depth: number; forHunker: boolean; forBugout: boolean }

export interface PersonInput {
  name: string;
  birthDate?: string | null;
  sex?: 'female' | 'male' | null;
  heightFeet?: number | null;
  heightInches?: number | null;
  weightLb?: number | null;
  activityLevel?: 'inactive' | 'low_active' | 'active' | 'very_active' | null;
  bodyFatPct?: number | null;
  bloodType?: string | null;
  dueDate?: string | null;
  prepregnancyWeightLb?: number | null;
  breastfeeding?: 'exclusive' | 'partial' | null;
  breastfeedingSince?: string | null;
  allergies?: string | null;
  dietRestrictions?: string | null;
  medicalHistory?: string | null;
  skillsHobbies?: string | null;
  notes?: string | null;
  /** Heads of household approve gifts from surplus. */
  headOfHousehold?: boolean;
  /** Needs ongoing care (infirm, disabled, recovering). */
  needsCare?: boolean;
  /** "Emancipated or trusted as an adult": kept only from 14 to 17. */
  emancipated?: boolean;
}

export type RelationRole =
  | 'husband' | 'wife' | 'spouse' | 'father' | 'mother' | 'parent' | 'son' | 'daughter' | 'child'
  | 'grandparent' | 'grandchild' | 'sibling' | 'sibling_in_law' | 'other_relative' | 'household_member' | 'hosts';
export type TagField = 'allergies' | 'diet' | 'medical' | 'hobbies';
export interface SkillEntry {
  name: string; kind: 'skill' | 'hobby' | 'both'; family: string; source: string; thinking: string[]; capacities: string[]; serves: string[]; maslowTier: number; need: string | null;
  /** One line, a first step, and where to read (data/reference/skill-notes.json, 2026-12-01). */
  about: string | null; start: string | null; read: { id: string; title: string } | null;
}
export interface SkillLibrary { status: string; thinking: Record<string, string>; capacities: Record<string, string>; serves: Record<string, string>; entries: SkillEntry[] }
export interface Strengths {
  people: { person: string; thinking: Record<string, number>; capacities: string[] }[];
  capacities: Record<string, string[]>; missing: string[];
  tags: Record<string, Record<string, string[]>>; unmapped: string[];
}
export type MemberKind = 'renter' | 'boarder' | 'caregiver' | 'prolonged_visitor' | 'other';
/** What personId is to otherId ("Jacob is Husband to Kaia"). */
export interface Relation { personId: string; otherId: string; other: string; role: RelationRole; label: string; memberKind: MemberKind | null; adopted: boolean }
export interface Person extends PersonInput {
  id: string;
  ageYears: number | null;
  weightUpdatedOn: string | null;
  /** Family (blood, marriage, adoption) or Parish, town and civic (renters, boarders, caregivers, visitors). */
  tier: string;
  /** When they came to live with us, if recorded. */
  livingSince: string | null;
  /** Missing since (Phase 9): their say passes to the next in line until found. */
  missingSince: string | null;
  /** child, transitional, adult, maturity, unique, unknown: from the date of birth. */
  lifeStage: string;
  lifeStageLabel: string;
  /** The supreme head of household: more responsibility, not more power. */
  supremeHead: boolean;
}

export interface Energy { kcal: number | null; low: number | null; high: number | null; basis: string; notes: string[]; missing: string[] }
export interface Macros {
  proteinG: number;
  carbsPct: [number, number] | null;
  fatPct: [number, number] | null;
  proteinPct: [number, number] | null;
  carbsG: [number, number] | null;
  fatG: [number, number] | null;
  basis: string;
}
export interface NutrientNeed { key: string; name: string; amount: number; unit: string; kind: 'RDA' | 'AI'; note: string | null }
export interface Needs {
  energy: Energy;
  macros: Macros | null;
  micros: { lifeStage: string; needs: NutrientNeed[]; basis: string } | null;
}

export interface UsdaHit { fdcId: number; description: string; category: string; source: string }
export interface UsdaFood extends UsdaHit { portions: { label: string; grams: number }[] }
export interface NutritionValue { key: string; amount: number | null; from: 'label' | 'usda' | 'unknown' }
export interface Nutrition { perServing: NutritionValue[]; reference: string | null; servingSizeG: number | null; note: string | null }


// ----- Phase 2: readiness and goals (mirrors src-tauri/src/readiness and planning)
export interface NutrientDays { key: string; name: string; unit: string; days: number | null; reducedDays: number | null; noData: number; of: number; scored: boolean }
export interface Headline { days: number | null; reducedDays: number | null; limiting: string | null; noData: number; of: number }
export interface FoodFigures { caloriesAndMacros: Headline; micros: Headline; nutrients: NutrientDays[]; tooLittleData: string[] }
export interface Water { storedGal: number; capacityGal: number; prepGal: number; days: number | null; filterGal: number; filterDays: number | null; perPersonDayGal: number }
export interface LimitWarning { key: string; name: string; perDay: number; unit: string; limit: number | null; over: boolean; basis: string }
export interface FatQuality { saturatedPct: number | null; omega6To3: number | null; withData: number; of: number }
export interface LifelineItem { productId: string; name: string; critical: boolean; onHand: number; days: number | null }
export type Cue = 'ok' | 'low' | 'out' | 'unmeasured';
export interface Lifeline { id: string; name: string; maslowTier: number; days: number | null; limiting: string | null; rung: string | null; status: Cue; criticalUnrated: string[]; items: LifelineItem[]; figures: { name: string; days: number | null; note: string | null }[] }
export interface RungStatus { days: number; name: string; reached: number; measured: number; achieved: boolean }
export interface StockTarget {
  name: string; unit: string; need: number;
  /** The 10% giving reserve on top (food, water, hygiene, basic medicine). */
  reserve: number;
  have: number; reserveHave: number; gap: number;
}
export interface Readiness {
  members: number;
  incompleteProfiles: string[];
  shelfStable: FoodFigures;
  withPower: FoodFigures;
  water: Water;
  cooking: { meals: number; days: number | null; mealsPerDay: number; foodsNeedingHeat: number; heatingDays: number | null; lightingDays: number | null; heatingNote: string | null; lightingNote: string | null; answers: string[] };
  limits: LimitWarning[];
  fatQuality: FatQuality;
  unknownServings: string[];
  lifelines: Lifeline[];
  targetDays: number;
  ladder: RungStatus[];
  householdRung: string | null;
  targets: StockTarget[];
  expiringWithin5yPct: number | null;
}
export type NeedKey = 'water' | 'heat' | 'light' | 'food' | 'medicine' | 'communication';
export type PathwayKind = 'stored' | 'produced' | 'skill' | 'community' | 'grid';
export interface Pathway { id: string | null; kind: PathwayKind; name: string; notes: string | null; source: 'inventory' | 'skill' | 'household' }
export interface NeedPathways { need: NeedKey; name: string; pathways: Pathway[]; independent: number; grid: boolean; score: number; state: 'none' | 'grid_only' | 'single' | 'two' | 'strong'; flagged: boolean }
export interface Action {
  leverage: number; maslowTier: number; cue: 'out' | 'low' | 'info'; title: string; detail: string; screen: string;
  /** Products the action names; each opens directly. */
  products: { id: string; name: string }[];
  /** What to bring forward on the product. */
  focus: ProductFocus | null;
}
export type ProductFocus = 'use_rate' | 'critical';
export interface DashboardData { purpose: string | null; readiness: Readiness; needs: NeedPathways[]; actions: Action[]; moreActions: number; later: Action[] }
export interface Settings { purpose: string | null; targetRungDays: number; /** Goal check-ins: 14 (every two weeks) or 30 (monthly). */ checkinDays: number }
export type ResourceKind = 'money' | 'labor' | 'learning' | 'materials' | 'land' | 'fuel' | 'goodwill';
export interface Resource { resource: ResourceKind; amount: number; unit: string; /** Used so far: money spent, or hours put in (labor). */ spent?: number | null }
export interface GoalInput {
  title: string; kind?: string; lifeline?: string | null; maslowTier?: number; rungDays?: number | null;
  /** Household members the goal belongs to; empty = the whole household. */
  personIds?: string[];
  startDate?: string | null; targetDate: string; progressPct?: number; planTag?: 'staple' | 'experiment'; resources: Resource[];
  status?: 'active' | 'done' | 'dropped'; notes?: string | null;
  /** Skill families it draws on; its "Read" list comes from these. */
  families?: string[];
  /** Purpose: the open "why" beside the Maslow need tier. */
  why?: string | null;
  /** What failure looks like if the goal is not met. */
  antiVision?: string | null;
  /** Measurable: how much, in what unit. */
  targetAmount?: number | null;
  targetUnit?: string | null;
  /** Stock goals: count progress live from "product:<id>" or "target:<name>". */
  measure?: string | null;
}
/** One letter of S.M.A.R.T. (advisory). */
export interface SmartCheck { letter: 'S' | 'M' | 'A' | 'R' | 'T'; name: string; ok: boolean; note: string }
/** The household's monthly capacity for goals, and what the active goals ask. */
export interface GoalCapacity { money: number | null; hours: number | null; askMoney: number; askHours: number }
export interface MeasureChoice { key: string; name: string; unit: string; onHand: number; suggested: number | null }
export interface Goal extends Required<Omit<GoalInput, 'startDate'>> {
  onHand: number | null; measureUnit: string | null; measureName: string | null;
  /** Progress counted from Inventory, not typed. */
  autoProgress: boolean;
  /** All active goals together ask more a month than the household's capacity. */
  stretch: boolean;
  smart: SmartCheck[];
  id: string; people: string[]; startDate: string; expectedPct: number; behind: boolean; overdue: boolean;
  monthly: { resource: ResourceKind; unit: string; perMonth: number }[];
  lastCheckin: string | null;
  nextCheckin: string | null;
  checkinDue: boolean;
}
export interface PersonSkill { id: string; personId: string; person: string; skillId: string; skill: string; level: number; levelName: string; need: NeedKey | null; maslowTier: number; lastPracticed: string | null; notes: string | null }
export interface PersonSkillInput { personId: string; skill: string; level: number; need?: NeedKey | null; maslowTier?: number | null; lastPracticed?: string | null; notes?: string | null }
export interface SkillSuggestion { name: string; maslowTier: number; need: NeedKey | null }
export interface CertInput { personId: string; kind: string; name?: string | null; issuedOn?: string | null; expiresOn?: string | null; notes?: string | null }
export interface Certification extends Required<CertInput> { id: string; person: string; name: string; state: 'current' | 'expiring' | 'expired' | 'no_expiry'; daysLeft: number | null }
export interface PathwayInput { need: NeedKey; kind: PathwayKind; name: string; notes?: string | null }
/** Readiness › Who goes? (2026-12-01): an errand for the whole street, with who goes and a backup. */
export interface Errand { id: string; name: string; goer: string | null; backup: string | null; notes: string | null }
/** Money (2026-12-01): ISO 4217 currencies the household can choose. */
export interface Currency { code: string; name: string; symbol: string; digits: number; usedIn: string }
export interface Dependency { id: string; name: string; risk: 'low' | 'medium' | 'high' | 'unknown'; backup: string | null; removedOn: string | null; notes: string | null }
export type DependencyInput = Omit<Dependency, 'id'>;

// Batch H: Complexity Science at the household level.
export type NeedKind = 'power' | 'water' | 'fuel' | 'internet' | 'cell' | 'person' | 'system';
export const NEED_KINDS: [NeedKind, string][] = [
  ['power', 'Grid power'], ['water', 'City water'], ['fuel', 'Fuel (gas line, propane or delivery)'], ['internet', 'Internet service'],
  ['cell', 'Cell service'], ['person', 'A person'], ['system', 'Another system'],
];
export interface SystemNeed { kind: NeedKind; ref: string | null }
export interface SystemBackup { covers: NeedKind; productId: string | null; note: string | null }
export interface SystemInput { name: string; needs: SystemNeed[]; backups: SystemBackup[]; vital: boolean; notes: string | null }
export interface HouseholdSystem extends SystemInput { id: string; needsText: string[]; backupsText: { covers: NeedKind; text: string; usable: boolean }[] }
export interface Cascade {
  input: string; need: SystemNeed; depth: number;
  fails: { system: string; vital: boolean; round: number; because: string }[];
  covered: { system: string; by: string }[];
}
export interface TriggerInput { hazard: string; watch: string | null; line: string | null; action: string | null; planId: string | null }
export interface HazardTrigger extends TriggerInput { id: string; plan: string | null; set: boolean }
export type Cynefin = 'clear' | 'complicated' | 'complex' | 'chaotic';
/** Cynefin's four domains (Snowden 1999; Snowden and Boone 2007), with the one-line guide shown on reviews. */
export const CYNEFIN: [Cynefin, string, string][] = [
  ['clear', 'Clear', 'Cause and effect were plain; the right answer was known. Sense, categorize, respond: follow the plan.'],
  ['complicated', 'Complicated', 'There was a right answer, but it took knowledge or an expert to find it. Sense, analyze, respond.'],
  ['complex', 'Complex', 'Cause and effect showed only looking back. Probe, sense, respond: try small, safe steps and watch.'],
  ['chaotic', 'Chaotic', 'No time to think; acting came first, to stop the harm. Act, sense, respond.'],
];

/**
 * A saved moment as local "YYYY-MM-DD, HH:MM:SS" (the user's chosen stamp format).
 * Takes a UTC ISO time; falls back to the plain date when no time was kept.
 */
export function stamp(iso: string | null | undefined, fallback = ''): string {
  if (!iso) return fallback;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return fallback || iso;
  const p = (n: number) => String(n).padStart(2, '0');
  return `${today(d)}, ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

/**
 * An event's stamp (user decision 2026-11-20): events show date and time. The time is when
 * it was recorded, so it is shown only when the event was recorded on its own day; a backdated
 * entry shows its date alone, since its real time is unknown.
 */
export function eventStamp(onDate: string, recordedAt?: string | null): string {
  if (!recordedAt) return onDate;
  const d = new Date(recordedAt);
  return !Number.isNaN(d.getTime()) && today(d) === onDate ? stamp(recordedAt) : onDate;
}

/** The household's local date as YYYY-MM-DD (not UTC). */
export function today(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

// ---------------------------------------------------------------- Phase 5: people

export interface Choice { key: string; label: string }
export interface RoleChoice extends Choice { family: boolean }
export interface Scenario { id: string; name: string; availabilityHint: string }
export interface PeopleOptions { circles: Choice[]; roles: RoleChoice[]; scenarios: Scenario[]; needs: Choice[]; trust: Choice[]; orgKinds: Choice[] }
export type Trust = 'yes' | 'likely' | 'unsure' | 'no';
export type ContactKind = 'person' | 'organization';
/** A named group of contacts (the parish, the school); everyone in it counts as knowing one another. */
export interface ContactGroup { id: string; name: string; notes: string | null; members: { id: string; name: string }[] }
/** One scale with "Would they show up?" (walk-through F24). */
export type Rating = Trust;
export interface ContactInput {
  name: string; circleId: string; sex?: 'female' | 'male' | null; trade?: string | null; address?: string | null; phone?: string | null;
  radio?: string | null; meetingPoint?: string | null; distanceMiles?: number | null; walkMinutes?: number | null; driveMinutes?: number | null;
  mayNeed?: string | null; notes?: string | null; consent: boolean;
  /** "Would they show up?" */
  trust?: Trust | null; contactKind?: ContactKind; orgKind?: string | null;
}
export interface ContactRelation { memberId: string; member: string; role: string; label: string }
export interface HeldSkill { id: string; skill: string; level: number; levelName: string }
export interface PersonResource { id: string; name: string; serves: string[]; notes: string | null }
export interface Availability { scenario: string; rating: Rating; reason: string | null }
export interface Help { id: string; direction: 'given' | 'received'; onDate: string; what: string; hours: number | null; notes: string | null; recordedAt?: string }
export interface Contact {
  id: string; name: string; circleId: string; circle: string; household: boolean; sex: 'female' | 'male' | null; trade: string | null;
  address: string | null; phone: string | null; radio: string | null; meetingPoint: string | null; distanceMiles: number | null;
  walkMinutes: number | null; driveMinutes: number | null; walkEstimate: number | null; driveEstimate: number | null;
  mayNeed: string | null; notes: string | null; consent: boolean; consentOn: string | null; stays: Stay[];
  relations: ContactRelation[]; skills: HeldSkill[]; resources: PersonResource[]; availability: Availability[]; help: Help[];
  trust: Trust | null; trustLabel: string; contactKind: ContactKind; orgKind: string | null; orgLabel: string | null;
  groups: { id: string; name: string }[]; knows: { id: string; name: string }[];
}
// ----- Hunker-Down Test (Phase 6)
export type PresetKey = 'short' | 'likely' | 'long';
/** A preset, or the household's own length in days, as text ("45"; batch G). */
export type DurationKey = PresetKey | `${number}`;
export interface ScenarioDuration { days: number; label: string; estimate?: boolean }
export interface TestScenario {
  id: string; name: string; durations: Record<PresetKey, ScenarioDuration>; grid_lost_day: number | null; water_lost_day: number | null;
  cold: string; water_factor: number; removes: string[]; tried_first: string; then: string; facts: string; sources: string; threats: string[]; availability_hint: string;
  /** Only these supplies are drawn on ("code" or "code/Subcategory"); job loss. */
  only?: string[];
  /** Sudden events: what the moment it hits looks like. */
  impact?: string;
  /** The lengths count only the aftermath (tornado, flood). */
  aftermath_lengths?: boolean;
}
export interface RunFailure {
  key: string; name: string; lifeline: string; need: string; detail: string; productId: string | null;
  /** Food only: the first meal short on that day (breakfast, lunch, supper). */
  meal?: string | null;
  day: number; best: number | null; worst: number | null; remedies: string[]; people: string[];
}
export interface RunLifeline { id: string; name: string; maslowTier: number; failDay: number | null; measured: boolean }
export interface RunEvent { day: number; text: string; kind: 'system' | 'failure' }
export interface Swot { strengths: string[]; weaknesses: string[]; opportunities: string[]; threats: string[] }
export interface SuggestedAction { key: string; title: string; detail: string; lifeline: string | null; maslowTier: number; kind: string; /** An active goal already pursuing it. */ underway?: string | null; underwayGoal?: string | null }
/** One case's Hunker-Down Test figures (testrun/assumptions.rs). */
export interface CaseFigures {
  reducedRations: boolean;
  waterGal: number;
  coldHoldHours: number;
  itemRate: number;
  filtersCount: boolean;
  phonesAfterGridDays: number;
  waterLostEarlierDays: number;
  heaterHours: number;
  daysPerCord: number;
  solarWhPerWatt: number;
}
export interface Assumptions {
  best: CaseFigures;
  likely: CaseFigures;
  worst: CaseFigures;
}
export interface Source {
  n: number;
  title: string;
  url: string;
  says: string;
}
export interface TestRunAssumptions {
  current: Assumptions;
  defaults: Assumptions;
  sources: Source[];
}

export interface RunResult {
  scenario: TestScenario; duration: DurationKey; durationDays: number; durationLabel: string; durationEstimate: boolean; runOn: string; runAt: string; members: number; cold: boolean;
  failures: RunFailure[]; limits: string[]; limiting: string | null; timeline: RunEvent[]; lifelines: RunLifeline[];
  holds: { key: string; name: string; lifeline: string; daysLeft: number | null }[]; assumptions: string[]; swot: Swot; actions: SuggestedAction[];
  previous: { id: string; runOn: string; runAt: string; firstFailure: number | null; duration: DurationKey | ''; durationLabel: string } | null;
  /** Best, likely and worst: computed from the same data, not chosen. Missing on runs saved before 2026-11-19. */
  /** Numbered sources for the [n] marks in the assumptions. Missing on older saved runs. */
  sources?: Source[];
  cases?: { case: 'best' | 'likely' | 'worst'; first: string | null; day: number | null; headline: string; how: string }[];
}
export interface SavedRun { id: string; scenario: string; scenarioName: string; duration: DurationKey; durationLabel: string; runOn: string; runAt: string; firstFailure: number | null; limiting: string | null; approved: string[] }
/** The network audit after a drill, test or real event: person ids. */
export interface TieAudit { tiesHeld: string[]; tiesBroke: string[]; tiesNew: string[] }
export interface Review extends Partial<TieAudit> { id: string; runId: string | null; kind: 'test_run' | 'drill' | 'real_event'; onDate: string; recordedAt?: string; whatHappened: string; why: string | null; whatChanges: string | null; cynefin?: Cynefin | null }
export type ReviewInput = Omit<Review, 'id'>;

/** A time someone lived with us. */
export interface Stay { id: string; arrivedOn: string | null; departedOn: string | null; memberKind: string | null; kindLabel: string; notes: string | null }
export type StayKind = 'family' | 'renter' | 'boarder' | 'caregiver' | 'prolonged_visitor' | 'other';
export interface TakeIn { personId: string; arrivedOn: string; memberKind: StayKind; hostId?: string | null; notes?: string | null }
export interface ResourceInput { personId: string; name: string; serves: string[]; notes?: string | null }
export interface HelpInput { personId: string; direction: 'given' | 'received'; onDate: string; what: string; hours?: number | null; notes?: string | null }
export interface AvailabilityRow {
  personId: string; name: string; circle: string; household: boolean; rating: Rating | 'not rated'; reason: string | null; fromDefault: boolean; counted: boolean;
}
export interface PersonMatch { personId: string; name: string; circle: string; household: boolean; why: string[]; level: number }


// ---------------------------------------------------------------- Phase 7: emergency plans and mode

export interface PlanInput {
  event: string; title: string; scenarios: string[]; shelterSpot: string | null; exits: string | null; meetNear: string | null; meetFar: string | null;
  destination: string | null; routes: string | null; steps: string[]; afterSteps: string[]; notes: string | null;
  /** "Protect the fuel for leaving" (author, 2026-12-10): null follows the default. */
  protectLeaving?: boolean | null;
}
export interface Plan extends PlanInput { id: string; modifiedAt: string; protect: { on: boolean; own: boolean; why: string } }
export type Duty = 'children' | 'go_bags' | 'medicine' | 'documents' | 'pets' | 'shutoffs' | 'communications' | 'care' | 'heat' | 'power' | 'other';
export interface RoleInput { planId: string | null; personId: string; duty: Duty; detail: string | null; lead?: boolean }
export interface PlanRole extends RoleInput { id: string; person: string; dutyLabel: string }
// Batch A: the household calling order, headship and death records.
export interface QuickContact { name: string; trade?: string | null; skills?: string[]; metThrough?: string | null; contactKind?: string | null }
export interface HouseCall { id: string; name: string; phone: string | null; age: number | null; stage: string; head: boolean; supreme: boolean; needsCare: boolean; staysWith: string | null; staysReason: string | null; staysWithIds: string[]; staysCustom: boolean }
export interface HouseOrder { people: HouseCall[]; custom: boolean }
export interface Headship { id: string; name: string; reason: string }
export interface Candidate { id: string; name: string; why: string }
export interface LeftItem { kind: string; refId: string | null; what: string; candidates: Candidate[] }
export interface Memorial { personId: string; name: string; household: boolean; diedOn: string; note: string | null; lastRoles: string[]; associated: string[] }
export interface Comms { radioChannels: string | null; checkinTimes: string | null; outOfTownId: string | null; outOfTownNote: string | null; callingOrder: string[]; notes: string | null }
export interface ContactLine { id: string; name: string; phone: string | null; radio: string | null }
export interface CommsView { plan: Comms; outOfTown: ContactLine | null; callingOrder: ContactLine[] }
export interface PickupInput { childId: string; place: string; arrangement: string | null; authorized: string[]; notes: string | null }
export interface Pickup extends PickupInput { id: string; child: string; authorizedNames: string[] }
export type Utility = 'electric' | 'gas' | 'water' | 'propane' | 'other';
export interface ShutoffInput { utility: Utility; name: string; locationId: string | null; whereText: string | null; toolProductId: string | null; toolText: string | null; steps: string | null; notes: string | null }
export interface Shutoff extends ShutoffInput { id: string; location: string | null; tool: string | null; toolMissing: boolean }
export interface DrillInput { planId: string | null; kind: 'drill' | 'practice'; name: string; everyDays: number; nextDue: string; notes: string | null }
export interface DrillLog { id: string; drillId: string; doneAt: string; minutes: number | null; wentWrong: string | null; why: string | null; whatChanges: string | null; cynefin?: Cynefin | null }
export interface Drill extends DrillInput { id: string; plan: string | null; overdue: boolean; logs: DrillLog[] }
export interface DrillLogInput { drillId: string; doneAt?: string | null; minutes: number | null; wentWrong: string | null; why: string | null; whatChanges: string | null; cynefin?: Cynefin | null }
export interface PlanSource { n: number; title: string; url: string }
export interface PlansView { plans: Plan[]; roles: PlanRole[]; comms: CommsView; pickups: Pickup[]; shutoffs: Shutoff[]; drills: Drill[]; sources: PlanSource[]; duties: [Duty, string][]; undesignated: Undesignated[] }
/** A duty the plans need that nobody holds yet (Household › Undesignated roles, author, 2026-12-10). */
export interface Undesignated { duty: string; dutyLabel: string; why: string; plans: string[] }
export interface PlanWalk { planId: string; title: string; steps: string[]; afterSteps: string[]; roles: string[]; gaps: string[]; lastDrill: string | null; drillOverdue: boolean }
export interface EmergencyState {
  active: boolean; scenario: string | null; scenarioName: string; expected: DurationKey | ''; expectedDays: number; expectedLabel: string;
  startedAt: string; startedOn: string; rations: 'normal' | 'reduced'; rationsAt: string | null; stressEventId: string;
  phase: 'hits' | 'aftermath' | ''; impact: string | null; aftermathOn: string | null; aftermathAt: string | null;
  /** Who has been reached during this emergency (tiered calling). */
  reached?: string[];
  /** The arc: event, acute, recovery or rebuilding (empty on older emergencies). */
  stage?: StageKey | '';
  /** When each stage began: [stage, UTC time]. */
  stages?: [string, string][];
}
/** Reports (Phase 8): one template, shown on screen and saved as PDF or CSV. */
export interface ReportTable { columns: string[]; numeric: boolean[]; rows: string[][]; links?: { row: number; col: number; screen: string; guide?: string }[] }
/** A practical action for what needs action (batch R): where it's done, and the goal it can become. */
export interface Recommendation {
  text: string; screen: string | null; place: string | null; goal: string | null; goalKind: string; maslowTier: number; because: string;
  /** A goal whose progress counts itself ("share:<skill>|<person>"), with its target. */
  measure?: string | null; targetAmount?: number | null; targetUnit?: string | null;
}
/** Careers and Welcome and Orientation (2026-11-23). */
export interface CareerHit { code: string; title: string; matched: string | null; interests: string }
export interface Career { id: string; personId: string; kind: 'past' | 'current'; code: string | null; title: string; employerId: string | null; employer: string | null; interests: string }
export interface CareerInput { personId: string; kind: 'past' | 'current'; code?: string | null; title: string; employerId?: string | null }
export interface Rung { n: number; key: string; name: string; what: string }
export interface RoleTask { name: string; everyDays: number; kind: TaskKind }
export interface SurvivalRole { key: string; name: string; what: string; riasec: string; families: string[]; rungs: number[]; physical: string; minAge: number; goals: string[]; tasks: RoleTask[] }
export interface RoleBook { status: string; rungs: Rung[]; roles: SurvivalRole[]; workStatus: [string, string][]; interests: [string, string][]; attribution: string }
export interface RoleFit { key: string; name: string; what: string; score: number; why: string[]; taken: boolean; rungs: number[]; families: string[]; goals: string[]; tasks: RoleTask[] }
export interface Specialty { skill: string; level: number; others: string[]; want: number; measure: string }
export interface Bring {
  personId: string; name: string; member: boolean; age: number | null; stage: 'none' | 'chores' | 'helper' | 'full';
  careers: Career[]; workStatus: string | null; interestPick: string | null; interests: string; interestsFrom: string; ability: string | null;
  roles: RoleFit[]; byRung: [number, string[]][]; skills: { name: string; family: string; role: string }[]; chores: string[]; specialties: Specialty[]; shareWant: number;
}
export interface ReportSection { title: string; note: string | null; lines: string[]; table: ReportTable | null }
export interface Trend { title: string; unit: string; series: { label: string; points: [string, number][] }[]; sinceLast: [string, number][] }
export interface Report { key: string; title: string; group: string; madeOn: string; purpose: string; exceptions: string[]; sections: ReportSection[]; trend: Trend | null; sources: string[]; howToRead?: string[]; recommendations?: Recommendation[] }
/** A monthly check-in on what can't be counted: a note and an optional 1-5 rating each. */
export interface Checkin {
  month: string; morale: number | null; moraleNote: string | null; health: number | null; healthNote: string | null;
  relationships: number | null; relationshipsNote: string | null; faith: number | null; faithNote: string | null;
}
export interface Checkins { thisMonth: Checkin | null; due: boolean; recent: Checkin[] }
/** A systems-trap alert (drift, rule beating, shifting the burden...). */
export interface Trap { key: string; name: string; text: string; remedy: string }
export interface Threshold { key: string; name: string; value: number; default: number; unit: string; usedIn: string; why: string; editable: boolean; min: number; max: number }
export interface ReportInfo { key: string; title: string; group: string; shows: string; binder: boolean }
export interface Trajectory { title: string; trend: Trend; before: number | null; lowest: [string, number] | null; latest: number | null; summary: string }
export type StageKey = 'preparedness' | 'event' | 'acute' | 'recovery' | 'rebuilding' | 'adaptation';
/** The Social Map (2026-11-23): the six tiers as rings, Bronfenbrenner's systems as faint zones behind them. */
export interface MapRing { circleId: string; name: string; rank: number }
export interface MapZone { key: string; name: string; caption: string; fromRank: number; toRank: number }
export interface MapNode {
  id: string; name: string; kind: 'member' | 'person' | 'organization' | 'household'; circleId: string; circle: string; rank: number;
  trust: Trust | null; trustLabel: string; strength: 0 | 1 | 2; exchanges: number; indirect: boolean; metThrough: string | null;
  x: number | null; y: number | null; history: { circleId: string; fromOn: string }[];
  /** The day they died: on the map before it, gone on and after. */
  diedOn: string | null;
}
export interface MapLink { a: string; b: string; kind: 'relation' | 'knows' | 'group' | 'through' | 'paired'; label: string | null }
export interface SocialMap { rings: MapRing[]; zones: MapZone[]; nodes: MapNode[]; links: MapLink[]; since: string | null }
/** The Network assessment (Phase 8). */
export interface Finding { kind: string; text: string; action: string; goalKind: string }
export interface Bridge { id: string; name: string; circle: string; score: number; why: string[] }
export interface WithoutTop { removed: string[]; reliableLeft: number; reliableBefore: number; skillsLost: string[]; resourcesLost: string[]; linkingLeft: number; summary: string }
export interface Tie { id: string; name: string; circle: string; trust: Trust | null; trustLabel: string; given: number; received: number; lastExchange: string | null; note: string; flag: boolean }
export interface NetworkBalance { bonding: string[]; bridging: string[]; linking: string[]; eiIndex: number | null; warnings: string[] }
export interface RepairStat { product: string; repairs: number; open: number; meanDaysToFix: number | null; meanDaysBetween: number | null }
export interface DrillStat { drill: string; times: number; lastMinutes: number | null; bestMinutes: number | null; firstMinutes: number | null; trend: string }
export interface Arc { title: string; startedOn: string; endedOn: string | null; stages: [string, string][]; tiesHeld: number; tiesBroke: number; tiesNew: number; whatChanges: string | null }
export interface NetworkView {
  stages: { key: StageKey; label: string; what: string }[]; currentStage: StageKey; arcs: Arc[];
  singlePoints: Finding[]; bridges: Bridge[]; withoutTop: WithoutTop | null; ties: Tie[]; balance: NetworkBalance;
  succession: { order: string[]; warning: string | null }; repairs: RepairStat[]; drills: DrillStat[]; contacts: number;
  trajectory: Trajectory | null;
}
export interface Rations {
  level: 'normal' | 'reduced'; people: { name: string; normalKcal: number; reducedKcal: number }[]; incompleteProfiles: string[];
  needKcalDay: number; planKcalDay: number; foodDays: number | null; foodDaysReduced: number | null; limiting: string | null; shelfStableOnly: boolean;
  actualKcalDay: number | null; paceDays: number | null; day: number; expectedDays: number; remainingDays: number; waterDays: number | null;
  suggestion: { to: 'normal' | 'reduced'; why: string } | null; notes: string[];
}
export interface EmergencyView { state: EmergencyState; rations: Rations; plans: PlansView; critical: Reminder[] }
export interface EndInput extends Partial<TieAudit> { whatHappened: string | null; why: string | null; whatChanges: string | null; cynefin?: Cynefin | null }
export type GoesTo = 'meet_near' | 'meet_far' | 'destination' | 'hospital' | 'shelter' | 'other';
export interface RouteInput { planId: string | null; name: string; goesTo: GoesTo; toText: string | null; via: string | null; mode: 'foot' | 'vehicle' | 'either'; miles: number | null; notes: string | null }
export interface Route extends RouteInput { id: string; goesToLabel: string }
export interface Successor { id: string; name: string; household: boolean }
export interface CallLine { id: string; name: string; phone: string | null; radio: string | null; circle: string; trust: Trust | null; reached: boolean; note?: string | null }
export interface Calling { on: boolean; tiers: { key: 'household' | 'bridges' | 'wider'; title: string; people: CallLine[] }[]; outsideReached: boolean; warning: string | null }

// ---------------------------------------------------------------- Phase 7: bug-out (part A)

export type GrabTier = 'first' | 'then' | 'if_time';
export interface WeightInput { weightG: number | null; volumeMl: number | null; liquid: string | null; densityGMl: number | null }
export interface GrabInput { grab: boolean; tier: GrabTier | null; grabberId: string | null }
export interface ProductBugout { weight: WeightInput; unitWeightG: number | null; fromLabel?: boolean; grab: GrabInput; packed: [string, number][] }
export interface KitInput {
  kind: string; name: string; purpose: string | null; days: number | null; ownerId: string | null; carrierId: string | null;
  keptIn: string | null; tier: GrabTier | null; notes: string | null;
}
export interface KitItem { productId: string; name: string; quantity: number; unit: string; unitWeightG: number | null; weightG: number | null }
export interface Kit {
  id: string; locationId: string; kind: string; kindLabel: string; name: string; purpose: string | null; days: number | null;
  ownerId: string | null; owner: string | null; carrierId: string | null; carrier: string | null; keptIn: string | null; keptInPath: string | null;
  tier: GrabTier | null; notes: string | null; items: KitItem[]; computedG: number; unweighedItems: number; weighedG: number | null; weighedOn: string | null; weightG: number;
  /** What the kit's purpose needs, and what serves each need. */
  check?: { key: string; label: string; have: string[]; ok: boolean }[];
}
export interface Carrier {
  personId: string; name: string; household: boolean; ageYears: number | null; bodyWeightG: number | null; ability: string; pct: number | null;
  customPct: boolean; limitG: number | null; carries: string[]; loadG: number; over: boolean;
}
export interface Capacity { carriers: Carrier[]; totalLimitG: number; totalLoadG: number; uncarried: string[]; uncarriedG: number; missingWeight: string[] }
export interface Marked {
  productId: string; name: string; how: 'grab' | 'packed'; where: string; quantity: number; unit: string; unitWeightG: number | null; weightG: number | null;
  tier: GrabTier | null; grabberId: string | null; grabber: string | null;
}
export interface LiquidDef { key: string; name: string; gPerMl: number; source: number }
export interface BugoutView {
  capacity: Capacity; kits: Kit[]; marked: Marked[]; kinds: [string, string, string, number | null][]; abilities: [string, string, number][];
  liquids: LiquidDef[]; sources: { n: number; title: string; url: string }[]; papers: Papers;
}
/** Documents and cash, checked by hand (bugout/papers.rs). */
export interface Papers { checkedOn: string | null; dueOn: string | null; due: boolean; checklist: string[] }
export interface CarryInput { ability?: string | null; pct?: number | null; limitG?: number | null }
export interface PackOption { productId: string; name: string; category: string; unit: string; inKit: number; available: number; unitWeightG: number | null }
export interface GrabRow { kind: 'kit' | 'item'; id: string; name: string; place: string | null; tier: GrabTier | null; whoId: string | null; who: string | null; weightG: number | null; contents: number }
export interface GrabTargets { first: number | null; then: number | null; ifTime: number | null }
export interface Evacuation {
  mode: 'foot' | 'vehicle'; people: number; kits: string[]; lines: { key: string; name: string; days: number | null; detail: string }[];
  lengths: { days: number; label: string; fails: string[]; ok: boolean }[]; headline: string; overloaded: string[]; gaps: string[];
  vehicle: string | null; rangeMiles: number | null; notes: string[];
  /** Time to get ready (audit D1): the kits and every other place ticked "bugging out". */
  ready: { places: string[]; lines: { key: string; name: string; days: number | null; detail: string }[]; lengths: { days: number; label: string; fails: string[]; ok: boolean }[]; headline: string };
}
/** A kept Bug-Out Test run (audit D2). Days: the first thing to run out. */
export interface SavedEvac { id: string; mode: 'foot' | 'vehicle'; runOn: string; runAt: string; nowDays: number | null; readyDays: number | null; nowFirst: string | null; readyFirst: string | null; headline: string; readyHeadline: string }
/** Readiness: if the household leaves (audit D1). Each figure in days of the household's need. */
export interface BugoutStatement { rows: { need: string; total: number | null; kits: number | null; places: number | null; stays: number | null }[]; kits: string[]; places: string[] }
/** Towns in reach (bugout/towns.rs). */
export interface Reached { name: string; state: string; country: string; lat: number; lon: number; pop: number; straightMiles: number; roadMiles: number; feet: number | null; climbFeet: number | null; small: boolean; size: number; sizeLabel: string; suburbOf: string | null }
export interface Reach {
  /** The town the start is in or nearest ("In Council Bluffs, Iowa, United States"). */
  near?: string | null; zip: string; lat: number; lon: number; rangeMiles: number; circuity: number; feet?: number | null; directions: { dir: string; town: Reached | null }[]; mapGuideId: string }
export interface Vehicle { locationId: string; name: string; mpg: number | null; tankGal: number | null; fuelType: string; fill: number; notes: string | null; tankFuelGal: number | null; cansGal: number; elsewhereGal: number; couldAddMiles: number | null; uncounted: string[]; rangeMiles: number | null; best: boolean;
  /** Fuel kept back for leaving (author, 2026-12-08), and the gallons that holds back from stored fuel. */
  reserve: 'none' | 'fill' | 'miles'; reserveMiles: number | null; reserveGal: number }
export interface StartLine { n: number; title: string; recommend: string; source: string; have: { name: string; kit: string | null }[]; packed: boolean }
export interface GrabList { rows: GrabRow[]; tiers: [GrabTier, string, string][]; targets: GrabTargets; lastDrill: { name: string; doneAt: string; minutes: number | null } | null }
const rawApi = {
  status: () => invoke<Status>('status'),
  practiceStart: (today: string) => invoke<Status>('practice_start', { today }),
  practiceEnd: () => invoke<Status>('practice_end'),
  beginSetup: (pin: string) => invoke<string>('begin_setup', { pin }),
  finishSetup: () => invoke<Status>('finish_setup'),
  cancelSetup: () => invoke<void>('cancel_setup'),
  /** Several households on one computer (author, 2026-12-10). */
  signInHouseholds: () => invoke<SignIn>('sign_in_households'),
  householdChoose: (id: string) => invoke<Status>('household_choose', { id }),
  householdChooseByName: (name: string) => invoke<Status>('household_choose_by_name', { name }),
  householdAdd: (label: string, listed: boolean) => invoke<Status>('household_add', { label, listed }),
  householdBack: () => invoke<Status>('household_back'),
  householdRename: (label: string, listed: boolean) => invoke<ShownHousehold>('household_rename', { label, listed }),
  /** Moving a household to a new device (src-tauri/src/moving.rs). */
  moveReceiveStart: (way: MoveWay) => invoke<string>('move_receive_start', { way }),
  moveSendStart: (way: MoveWay, code: string) => invoke<void>('move_send_start', { way, code }),
  moveProgress: () => invoke<MoveProgress>('move_progress'),
  moveStop: () => invoke<void>('move_stop'),
  moveOpen: (path: string | null, secret: string, newPin: string | null) => invoke<Status>('move_open', { path, secret, newPin }),
  moveRemoveHere: (pin: string) => invoke<Status>('move_remove_here', { pin }),
  onMoveProgress: (cb: (p: MoveProgress) => void) => listen<MoveProgress>('move-progress', (e) => cb(e.payload)),
  unlock: (pin: string) => invoke<Status>('unlock', { pin }),
  recover: (recoveryKey: string, newPin: string) => invoke<Status>('recover', { recoveryKey, newPin }),
  lock: () => invoke<Status>('lock'),
  /** Windows locked the app (sleep, standby, Windows key + L): src-tauri/src/syslock.rs. */
  onLocked: (cb: (s: Status) => void) => listen<Status>('app-locked', (e) => cb(e.payload)),
  changePin: (current: string, newPin: string) => invoke<void>('change_pin', { current, newPin }),
  beginNewRecoveryKey: (pin: string) => invoke<string>('begin_new_recovery_key', { pin }),
  confirmNewRecoveryKey: () => invoke<void>('confirm_new_recovery_key'),
  cancelNewRecoveryKey: () => invoke<void>('cancel_new_recovery_key'),
  recentChanges: (limit?: number) => invoke<ChangeRow[]>('recent_changes', { limit }),
  exportChangeLog: (path: string) => invoke<number>('export_change_log', { path }),
  appInfo: () => invoke<AppInfo>('app_info'),
  /** Opens the author's donation page in the web browser (one fixed address; the app fetches nothing). */
  openDonationPage: () => invoke<void>('open_donation_page'),
  backupState: () => invoke<BackupState>('backup_state'),
  makeBackup: (path: string) => invoke<BackupMade>('make_backup', { path }),
  checkBackup: (path: string, recovery: string) => invoke<BackupSummary>('check_backup', { path, recovery }),
  restoreBackup: (path: string, recovery: string, newPin: string) => invoke<Status>('restore_backup', { path, recovery, newPin }),
  previewBackup: (path: string, recovery: string) => invoke<BackupSummary>('preview_backup', { path, recovery }),
  keptCopies: () => invoke<KeptCopy[]>('kept_copies'),
  checkKept: (stamp: string, secret: string) => invoke<BackupSummary>('check_kept', { stamp, secret }),
  bringBackKept: (stamp: string, secret: string) => invoke<Status>('bring_back_kept', { stamp, secret }),
  powerSaver: () => invoke<boolean>('power_saver'),
  dataUpdatesState: () => invoke<DataUpdates>('data_updates_state'),
  checkNewerData: (today: string) => invoke<DataUpdates>('check_newer_data', { today }),
  kidsStart: () => invoke<Status>('kids_start', { today: today() }),
  kidsPage: () => invoke<KidsPage[]>('kids_page', { today: today() }),
  kidsChoreDone: (personId: string, taskId: string) => invoke<KidsPage[]>('kids_chore_done', { personId, taskId, today: today() }),
  kidsPracticed: (personId: string, skill: string) => invoke<KidsPage[]>('kids_practiced', { personId, skill, today: today() }),
  kidsLeave: (pin: string) => invoke<Status>('kids_leave', { pin }),
  /** Save dialog for a backup file. Null if cancelled. */
  chooseBackupSave: async (defaultName: string) => (await save({ defaultPath: defaultName, filters: [{ name: 'Adjuvandum backup', extensions: ['adjbackup'] }] })) ?? null,
  /** Open dialog for a backup: a backup file, or a session-close copy (.db) from the backups folder. */
  chooseBackupOpen: async () => {
    const r = await open({ multiple: false, directory: false, filters: [{ name: 'Adjuvandum backup', extensions: ['adjbackup', 'db'] }] });
    return typeof r === 'string' ? r : null;
  },

  // Phase 1: inventory, locations, links, household
  categories: () => invoke<Category[]>('categories'),
  templateFields: (categoryId: string, subcategoryId: string | null) =>
    invoke<FieldDef[]>('template_fields', { categoryId, subcategoryId }),
  search: (query: string, kinds: EntityType[]) => invoke<Hit[]>('search', { query, kinds }),
  catalogEntry: (id: string) => invoke<CatalogEntry>('catalog_entry', { id }),
  products: (categoryId: string | null, query: string | null) =>
    invoke<ProductRow[]>('products', { categoryId, query, today: today() }),
  productDetail: (id: string) => invoke<ProductDetail>('product_detail', { id, today: today() }),
  createEntry: (product: ProductInput, lot: LotInput | null, splits: Split[]) =>
    invoke<string>('create_entry', { product, lot, splits }),
  updateProduct: (id: string, product: ProductInput) => invoke<void>('update_product', { id, product }),
  deleteProduct: (id: string) => invoke<void>('delete_product', { id }),
  addLots: (productId: string, lot: LotInput, splits: Split[]) => invoke<string[]>('add_lots', { productId, lot, splits }),
  /** Take from one place ("" for no place set), with the reason and, for Used, the kind of use ("pet_food"). */
  takeStock: (productId: string, quantity: number, reason: string, occurredOn: string, place: string | null, detail: string | null, notes: string | null) =>
    invoke<{ lotId: string; quantity: number }[]>('take_stock', { productId, quantity, reason, occurredOn, place, detail, notes }),
  reduceStock: (productId: string, quantity: number, reason: string, occurredOn: string, lotId: string | null, notes: string | null) =>
    invoke<{ lotId: string; quantity: number }[]>('reduce_stock', { productId, quantity, reason, occurredOn, lotId, notes }),
  moveLot: (lotId: string, locationId: string | null, quantity: number | null) =>
    invoke<string>('move_lot', { lotId, locationId, quantity }),
  updateLotDates: (lotId: string, acquiredOn: string, expiresOn: string | null, dateType: string) =>
    invoke<void>('update_lot_dates', { lotId, acquiredOn, expiresOn, dateType }),
  locations: () => invoke<LocationRow[]>('locations'),
  // Inventory › Water (author, 2026-11-30): the one place stored water is counted.
  // Inventory › Radio (author, 2026-11-30). radioDownload is the one call that reaches the internet, and only when pressed.
  radioView: () => invoke<RadioView>('radio_view'),
  radioDownload: () => invoke<RadioView>('radio_download', { today: today() }),
  /** Radio files by stick (2026-12-04): on a connected computer, download the public files to a stick (reaches the internet, only when pressed). */
  radioSaveToStick: (folder: string) => invoke<string>('radio_save_to_stick', { folder, today: today() }),
  /** On a computer without internet: load the files from a stick and keep what is near home (no internet). */
  radioLoadFromStick: (folder: string) => invoke<RadioView>('radio_load_from_stick', { folder, today: today() }),
  radioMarkEas: (call: string, role: string | null) => invoke<RadioView>('radio_mark_eas', { call, role }),
  radioGearSave: (id: string | null, input: { name: string; hears: string[]; talks: string[]; antenna?: string | null; notes?: string | null }) => invoke<string>('radio_gear_save', { id, input }),
  radioGearDelete: (id: string) => invoke<void>('radio_gear_delete', { id }),
  radioCustomSave: (service: string, freq: number, label: string, notes: string | null) => invoke<string>('radio_custom_save', { service, freq, label, notes }),
  radioCustomDelete: (id: string) => invoke<void>('radio_custom_delete', { id }),
  radioSetCounty: (same: string) => invoke<void>('radio_set_county', { same }),
  stovesView: () => invoke<StovesView>('stoves_view'),
  stovesSetElevation: (feet: number | null) => invoke<void>('stoves_set_elevation', { feet }),
  stoveSave: (id: string | null, input: StoveInput) => invoke<string>('stove_save', { id, input }),
  stoveDelete: (id: string) => invoke<void>('stove_delete', { id }),
  burnerSetUse: (id: string, stored: boolean, minutes: number | null, hours: number | null) => invoke<void>('burner_set_use', { id, stored, minutes, hours }),
  /** Fuel & Heating: a new stove, heater or light, saved as an Inventory product. */
  burnerAdd: (input: StoveInput, today: string) => invoke<string>('burner_add', { input, today }),
  cookFuel: (id: string, minutes: number) =>
    invoke<{ burner: string; fuelType: string | null; amount: number | null; unit: string | null; btu: number | null; how: string }>('cook_fuel', { id, minutes }),
  fuelAdd: (input: { name: string; fuelType: string; amount: number; unit: string; containers: number; locationId: string | null }, today: string) =>
    invoke<string>('fuel_add', { input, today }),
  burnerCombine: (id: string, rowId: string, place: BurnerPlace | null, setting: string | null, acceptRisk: boolean) =>
    invoke<SafetyVerdict>('burner_combine', { id, rowId, place, setting, acceptRisk }),
  burnerSafety: (burner: SafetyBurner) => invoke<SafetyVerdict>('burner_safety', { burner }),
  addonPreview: (path: string) => invoke<PackPreview>('addon_preview', { path }),
  addonAdd: (path: string, sha256: string) => invoke<PackInfo>('addon_add', { path, sha256 }),
  addonRemove: (id: string) => invoke<void>('addon_remove', { id }),
  /** The Open dialog for an add-on pack file. Null if cancelled. */
  chooseAddonFile: async () => {
    const r = await open({ multiple: false, directory: false, filters: [{ name: 'Adjuvandum pack', extensions: ['json'] }] });
    return typeof r === 'string' ? r : null;
  },
  // Inventory › Meals (author, 2026-12-05).
  mealsView: (date: string) => invoke<MealsView>('meals_view', { date, today: today() }),
  mealPreview: (parts: MealPart[], personIds: string[]) => invoke<MealPlate>('meal_preview', { parts, personIds, today: today() }),
  mealSave: (id: string | null, input: MealInput) => invoke<string>('meal_save', { id, input }),
  mealDelete: (id: string) => invoke<void>('meal_delete', { id }),
  mealLog: (input: MealLogInput) => invoke<string>('meal_log', { input }),
  mealUndo: (id: string) => invoke<void>('meal_undo', { id }),
  mealLogged: (id: string) => invoke<LoggedMeal>('meal_logged', { id }),
  mealsWeek: () => invoke<MealStretch>('meals_week', { today: today() }),
  mealModify: (id: string, input: MealLogInput) => invoke<string>('meal_modify', { id, input }),
  waterView: () => invoke<WaterView>('water_view', { today: today() }),
  waterAdd: (input: AddWater) => invoke<string>('water_add', { input }),
  waterRefilled: (lot: string) => invoke<void>('water_refilled', { lot, on: today() }),
  waterSetFilled: (lot: string, gallonsEach: number) => invoke<void>('water_set_filled', { lot, gallonsEach }),
  waterSourceSave: (id: string | null, input: WaterSourceInput) => invoke<string>('water_source_save', { id, input }),
  waterSourceDelete: (id: string) => invoke<void>('water_source_delete', { id }),
  createLocation: (parentId: string | null, name: string, kind: string) =>
    invoke<string>('create_location', { parentId, name, kind }),
  setLocationUse: (id: string, hunker: boolean, bugout: boolean) => invoke<void>('set_location_use', { id, hunker, bugout }),
  linksFor: (entityType: EntityType, id: string) => invoke<LinkView[]>('links_for', { entityType, id }),
  addLink: (fromType: EntityType, fromId: string, linkType: string, toType: EntityType, toId: string) =>
    invoke<string>('add_link', { fromType, fromId, linkType, toType, toId }),
  removeLink: (id: string) => invoke<void>('remove_link', { id }),
  usdaSearch: (query: string) => invoke<UsdaHit[]>('usda_search', { query }),
  usdaFood: (fdcId: number) => invoke<UsdaFood>('usda_food', { fdcId }),
  /** A bundled guide or card by its fixed key: [id, title], or null. */
  seedGuide: (key: string) => invoke<[string, string] | null>('seed_guide', { key }),
  productNutrition: (id: string) => invoke<Nutrition>('product_nutrition', { id }),
  previewNutrition: (attributes: Record<string, unknown>) => invoke<Nutrition>('preview_nutrition', { attributes }),
  household: () => invoke<Person[]>('household', { today: today() }),
  savePerson: (id: string | null, person: PersonInput) => invoke<string>('save_person', { id, person, today: today() }),
  removePerson: (id: string) => invoke<void>('remove_person', { id }),
  tagSuggestions: (field: TagField) => invoke<{ used: [string, number][]; starter: string[] }>('tag_suggestions', { field }),
  skillLibrary: () => invoke<SkillLibrary>('skill_library'),
  strengths: () => invoke<Strengths>('strengths'),
  householdRelations: () => invoke<Relation[]>('household_relations'),
  setRelation: (personId: string, otherId: string, role: RelationRole | null, memberKind: MemberKind | null, adopted: boolean) =>
    invoke<void>('set_relation', { personId, otherId, role, memberKind, adopted }),
  personNeeds: (id: string) => invoke<Needs>('person_needs', { id, today: today() }),

  // Phase 5: people
  peopleOptions: () => invoke<PeopleOptions>('people_options'),
  contacts: () => invoke<Contact[]>('contacts'),
  personDetail: (id: string) => invoke<Contact>('person_detail', { id }),
  saveContact: (id: string | null, contact: ContactInput) => invoke<string>('save_contact', { id, contact }),
  removeContact: (id: string) => invoke<void>('remove_contact', { id }),
  takeIn: (stay: TakeIn) => invoke<void>('take_in', { stay }),
  depart: (id: string, departedOn: string) => invoke<string>('depart', { id, departedOn }),
  testRunScenarios: () => invoke<TestScenario[]>('test_run_scenarios'),
  // Risk (author, 2026-12-07): src-tauri/src/risk.
  riskView: (today: string) => invoke<RiskRegister>('risk_view', { today }),
  riskTolerance: () => invoke<RiskTolerance>('risk_tolerance'),
  riskSaveTolerance: (t: RiskTolerance) => invoke<RiskTolerance>('risk_save_tolerance', { t }),
  riskSaveEntry: (e: RiskEntryInput) => invoke<void>('risk_save_entry', { e }),
  riskAttitudes: (today: string) => invoke<[RiskChoice[], RiskAttitude[]]>('risk_attitudes', { today }),
  riskSaveAttitude: (personId: string, choices: string, today: string) => invoke<void>('risk_save_attitude', { personId, choices, today }),
  riskClearAttitude: (personId: string) => invoke<void>('risk_clear_attitude', { personId }),
  saveScenarioOrder: (ids: string[]) => invoke<void>('save_scenario_order', { ids }),
  runTest: (scenario: string, duration: DurationKey) => invoke<[string, RunResult]>('run_test', { scenario, duration, today: today() }),
  savedTestRuns: () => invoke<SavedRun[]>('saved_test_runs'),
  testRun: (id: string) => invoke<RunResult>('test_run', { id, today: today() }),
  deleteTestRun: (id: string) => invoke<void>('delete_test_run', { id }),
  testRunAssumptions: () => invoke<TestRunAssumptions>('test_run_assumptions'),
  saveTestRunAssumptions: (assumptions: Assumptions) => invoke<void>('save_test_run_assumptions', { assumptions }),
  resetTestRunAssumptions: () => invoke<void>('reset_test_run_assumptions'),
  approveTestRunActions: (id: string, keys: string[]) => invoke<string[]>('approve_test_run_actions', { id, keys, today: today() }),
  saveReview: (review: ReviewInput) => invoke<string>('save_review', { review }),
  reviews: (runId: string | null) => invoke<Review[]>('reviews', { runId }),
  deleteReview: (id: string) => invoke<void>('delete_review', { id }),
  emergencyPlans: () => invoke<PlansView>('emergency_plans', { today: today() }),
  savePlan: (id: string | null, plan: PlanInput) => invoke<string>('save_plan', { id, plan }),
  deletePlan: (id: string) => invoke<void>('delete_plan', { id }),
  savePlanRole: (id: string | null, role: RoleInput) => invoke<string>('save_plan_role', { id, role }),
  undesignatedRoles: (day: string) => invoke<Undesignated[]>('undesignated_roles', { today: day }),
  deletePlanRole: (id: string) => invoke<void>('delete_plan_role', { id }),
  saveComms: (comms: Comms) => invoke<void>('save_comms', { comms }),
  // Phase 8 network inputs
  contactGroups: () => invoke<ContactGroup[]>('contact_groups'),
  saveContactGroup: (id: string | null, name: string, notes: string | null = null) => invoke<string>('save_contact_group', { id, name, notes }),
  deleteContactGroup: (id: string) => invoke<void>('delete_contact_group', { id }),
  setGroupMember: (groupId: string, personId: string, on: boolean) => invoke<void>('set_group_member', { groupId, personId, on }),
  setKnows: (a: string, b: string, on: boolean) => invoke<void>('set_knows', { a, b, on }),
  routes: () => invoke<Route[]>('routes'),
  saveRoute: (id: string | null, route: RouteInput) => invoke<string>('save_route', { id, route }),
  deleteRoute: (id: string) => invoke<void>('delete_route', { id }),
  succession: () => invoke<Successor[]>('succession'),
  saveSuccession: (ids: string[]) => invoke<void>('save_succession', { ids }),
  calling: () => invoke<Calling>('calling', { today: today() }),
  setTieredCalling: (on: boolean) => invoke<Calling>('set_tiered_calling', { on, today: today() }),
  setReached: (personId: string, reached: boolean) => invoke<Calling>('set_reached', { personId, reached, today: today() }),
  householdOrder: () => invoke<HouseOrder>('household_order', { today: today() }),
  saveHouseholdOrder: (ids: string[]) => invoke<HouseOrder>('save_household_order', { ids, today: today() }),
  setStaysWith: (person: string, adults: string[]) => invoke<HouseOrder>('set_stays_with', { person, adults, today: today() }),
  supremeHead: () => invoke<Headship | null>('supreme_head', { today: today() }),
  personHoldings: (id: string) => invoke<LeftItem[]>('person_holdings', { id, today: today() }),
  recordDeath: (id: string, diedOn: string, note: string | null) => invoke<LeftItem[]>('record_death', { id, diedOn, note, today: today() }),
  leftOpen: (id: string) => invoke<LeftItem[]>('left_open', { id, today: today() }),
  takeOver: (kind: string, refId: string, personId: string) => invoke<void>('take_over', { kind, refId, personId }),
  quickContact: (contact: QuickContact) => invoke<string>('quick_contact', { contact }),
  thresholds: () => invoke<Threshold[]>('thresholds'),
  setThreshold: (key: string, value: number | null) => invoke<Threshold[]>('set_threshold', { key, value }),
  memorials: () => invoke<Memorial[]>('memorials'),
  undoDeath: (id: string) => invoke<void>('undo_death', { id }),
  networkAssessment: () => invoke<NetworkView>('network_assessment', { today: today() }),
  reportsList: () => invoke<ReportInfo[]>('reports_list'),
  /** Favorite reports (batch G), in the order starred. */
  reportFavorites: () => invoke<string[]>('report_favorites'),
  setReportFavorite: (key: string, on: boolean) => invoke<string[]>('set_report_favorite', { key, on }),
  checkins: () => invoke<Checkins>('checkins', { today: today() }),
  saveCheckin: (checkin: Checkin) => invoke<void>('save_checkin', { checkin }),
  trapAlerts: () => invoke<Trap[]>('trap_alerts', { today: today() }),
  report: (key: string) => invoke<Report>('report', { key, today: today() }),
  reportsHtml: (keys: string[]) => invoke<string>('reports_html', { keys, today: today() }),
  exportReport: (key: string, path: string, format: 'csv' | 'pdf') => invoke<void>('export_report', { key, path, format, today: today() }),
  setEmergencyStage: (stage: 'acute' | 'recovery' | 'rebuilding') => invoke<EmergencyState>('set_emergency_stage', { stage }),
  savePickup: (id: string | null, pickup: PickupInput) => invoke<string>('save_pickup', { id, pickup }),
  deletePickup: (id: string) => invoke<void>('delete_pickup', { id }),
  saveShutoff: (id: string | null, shutoff: ShutoffInput) => invoke<string>('save_shutoff', { id, shutoff }),
  deleteShutoff: (id: string) => invoke<void>('delete_shutoff', { id }),
  saveDrill: (id: string | null, drill: DrillInput) => invoke<string>('save_drill', { id, drill }),
  deleteDrill: (id: string) => invoke<void>('delete_drill', { id }),
  logDrill: (log: DrillLogInput) => invoke<string>('log_drill', { log, today: today() }),
  deleteDrillLog: (id: string) => invoke<void>('delete_drill_log', { id }),
  planWalk: (scenario: string) => invoke<PlanWalk[]>('plan_walk', { scenario, today: today() }),
  emergencyView: () => invoke<EmergencyView>('emergency_view', { today: today() }),
  /** expected: short, likely or long; for an evacuation ("bug_out"), 1, 3, 7 or 30 (days). */
  startEmergency: (scenario: string | null, expected: DurationKey | '1' | '3' | '7' | '30') => invoke<EmergencyState>('start_emergency', { scenario, expected, today: today() }),
  endEmergency: (review: EndInput) => invoke<string>('end_emergency', { review, today: today() }),
  setRations: (level: 'normal' | 'reduced') => invoke<EmergencyState>('set_rations', { level }),
  emergencyState: () => invoke<EmergencyState>('emergency_state'),
  /** Whether Emergency mode was on when the app last closed; the app reopens the same way. */
  emergencyMode: () => invoke<boolean>('emergency_mode'),
  careerSearch: (query: string) => invoke<CareerHit[]>('career_search', { query }),
  roleBook: () => invoke<RoleBook>('role_book'),
  saveCareer: (id: string | null, career: CareerInput) => invoke<string>('save_career', { id, career }),
  deleteCareer: (id: string) => invoke<void>('delete_career', { id }),
  setWork: (personId: string, status: string | null, pick: string | null) => invoke<void>('set_work', { personId, status, pick }),
  whatTheyBring: (personId: string) => invoke<Bring>('what_they_bring', { personId, today: today() }),
  takeRole: (personId: string, role: string, on: boolean) => invoke<void>('take_role', { personId, role, on }),
  /** The Social Map: rings of tiers, everyone known, ties, and each tier over time. */
  socialMap: () => invoke<SocialMap>('social_map', { today: today() }),
  setMapPosition: (personId: string, x: number, y: number) => invoke<void>('set_map_position', { personId, x, y }),
  tidySocialMap: () => invoke<void>('tidy_social_map'),
  setEmergencyMode: (on: boolean) => invoke<void>('set_emergency_mode', { on }),
  emergencyPassed: () => invoke<EmergencyState>('emergency_passed', { today: today() }),
  bugoutView: () => invoke<BugoutView>('bugout_view', { today: today() }),
  markPapersChecked: () => invoke<void>('mark_papers_checked', { today: today() }),
  productBugout: (productId: string) => invoke<ProductBugout>('product_bugout', { productId }),
  setProductWeight: (productId: string, weight: WeightInput) => invoke<void>('set_product_weight', { productId, weight }),
  setGrab: (productId: string, grab: GrabInput) => invoke<void>('set_grab', { productId, grab }),
  saveKit: (id: string | null, kit: KitInput) => invoke<string>('save_kit', { id, kit }),
  weighKit: (id: string, grams: number | null) => invoke<void>('weigh_kit', { id, grams, today: today() }),
  deleteKit: (id: string) => invoke<void>('delete_kit', { id }),
  setCarry: (personId: string, carry: CarryInput) => invoke<void>('set_carry', { personId, carry }),
  setAsideForRepair: (productId: string, quantity: number, whatWrong: string | null) => invoke<string>('set_aside_for_repair', { productId, quantity, whatWrong, on: today() }),
  fixRepair: (id: string, notes: string | null, used: { productId: string; quantity: number }[], costCents: number | null = null, currency: string | null = null) =>
    invoke<void>('fix_repair', { id, on: today(), notes, used, costCents, currency }),
  currencies: () => invoke<{ household: string; list: Currency[] }>('currencies'),
  setCurrency: (code: string) => invoke<void>('set_currency', { code }),
  packOptions: (kitId: string) => invoke<PackOption[]>('pack_options', { kitId }),
  grabList: () => invoke<GrabList>('grab_list'),
  startOver: () => invoke<StartLine[]>('start_over'),
  vehicles: () => invoke<Vehicle[]>('vehicles'),
  evacuationTest: (mode: 'foot' | 'vehicle') => invoke<Evacuation>('evacuation_test', { mode, today: today() }),
  bugoutStatement: () => invoke<BugoutStatement>('bugout_statement', { today: today() }),
  bugoutRuns: () => invoke<SavedEvac[]>('bugout_runs'),
  bugoutRun: (id: string) => invoke<Evacuation>('bugout_run', { id }),
  bugoutRunDelete: (id: string) => invoke<void>('bugout_run_delete', { id }),
  townsInReach: (zip: string, rangeMiles: number) => invoke<Reach>('towns_in_reach', { zip, rangeMiles }),
  homeZip: () => invoke<string | null>('home_zip'),
  findTown: (query: string, stateCode: string | null = null) => invoke<PlaceHit[]>('find_town', { query, stateCode }),
  locate: (query: string, region: string | null = null) => invoke<Spot[]>('locate', { query, region }),
  whereNow: (today: string) => invoke<WhereNow>('where_now', { today }),
  setLocation: (spot: Spot | null) => invoke<void>('set_location', { spot }),
  onFoot: (today: string, days: number) => invoke<Reach>('on_foot', { today, days }),
  townsInReachAt: (lat: number, lon: number, label: string, rangeMiles: number) => invoke<Reach>('towns_in_reach_at', { lat, lon, label, rangeMiles }),
  naMap: async (): Promise<NaMapData> => JSON.parse(await invoke<string>('na_map')),
  placeAt: (lat: number, lon: number) => invoke<Spot>('place_at', { lat, lon }),
  postalNear: (lat: number, lon: number) => invoke<string | null>('postal_near', { lat, lon }),
  longevity: (productId: string) => invoke<Longevity>('longevity', { productId }),
  saveLongevity: (productId: string, ratings: Partial<Record<LongevityKey, number>> | null) => invoke<void>('save_longevity', { productId, ratings }),
  longevityStandard: () => invoke<LongevityStandard>('longevity_standard'),
  longevityScores: () => invoke<Record<string, number>>('longevity_scores'),
  zipPlace: (zip: string) => invoke<ZipPlace>('zip_place', { zip }),
  whereabouts: () => invoke<Whereabouts>('whereabouts'),
  setHomeZip: (zip: string) => invoke<void>('set_home_zip', { zip }),
  setCurrentZip: (zip: string | null) => invoke<void>('set_current_zip', { zip }),
  acknowledgments: () => invoke<AckState>('acknowledgments'),
  acknowledge: (keys: string[]) => invoke<void>('acknowledge', { keys }),
  reviewAcknowledgments: () => invoke<void>('review_acknowledgments'),
  addVehicle: (name: string, vehicle: { mpg: number | null; tankGal: number | null; fuelType: string; fill: number; reserve?: 'none' | 'fill' | 'miles'; reserveMiles?: number | null }) => invoke<string>('add_vehicle', { name, vehicle }),
  saveVehicle: (locationId: string, vehicle: { mpg: number | null; tankGal: number | null; fuelType: string; fill: number; reserve?: 'none' | 'fill' | 'miles'; reserveMiles?: number | null }) => invoke<void>('save_vehicle', { locationId, vehicle }),
  sortGrab: (rows: { kind: 'kit' | 'item'; id: string; tier: GrabTier | null; whoId: string | null }[], targets: GrabTargets) => invoke<void>('sort_grab', { rows, targets }),
  packKit: (kitId: string, lines: { productId: string; quantity: number }[]) => invoke<string>('pack_kit', { kitId, lines }),
  giveFromStock: (give: { productId: string; quantity: number; lotId?: string | null; personId?: string | null; recipient?: string; saveContactCircle?: string | null; approvedBy?: string | null }) =>
    invoke<string>('give_from_stock', { give: { recipient: '', ...give, on: today() } }),
  setContactRelation: (contactId: string, memberId: string | null, role: string | null) => invoke<void>('set_contact_relation', { contactId, memberId, role }),
  saveResource: (id: string | null, resource: ResourceInput) => invoke<string>('save_resource', { id, resource }),
  deleteResource: (id: string) => invoke<void>('delete_resource', { id }),
  setAvailability: (personId: string, scenario: string, rating: Rating | null, reason: string | null) =>
    invoke<void>('set_availability', { personId, scenario, rating, reason }),
  availability: (scenario: string) => invoke<AvailabilityRow[]>('availability', { scenario }),
  logHelp: (help: HelpInput) => invoke<string>('log_help', { help }),
  deleteHelp: (id: string) => invoke<void>('delete_help', { id }),
  peopleSearch: (query: string) => invoke<PersonMatch[]>('people_search', { query }),

  // Phase 2: readiness and goals
  dashboard: () => invoke<DashboardData>('dashboard', { today: today() }),
  settings: () => invoke<Settings>('settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  goals: () => invoke<Goal[]>('goals', { today: today() }),
  checkInGoal: (id: string) => invoke<void>('check_in_goal', { id, today: today() }),
  saveGoal: (id: string | null, goal: GoalInput) => invoke<string>('save_goal', { id, goal, today: today() }),
  deleteGoal: (id: string) => invoke<void>('delete_goal', { id }),
  goalMeasures: () => invoke<MeasureChoice[]>('goal_measures', { today: today() }),
  goalCapacity: () => invoke<GoalCapacity>('goal_capacity', { today: today() }),
  saveGoalCapacity: (money: number | null, hours: number | null) => invoke<void>('save_goal_capacity', { money, hours }),
  personSkills: () => invoke<PersonSkill[]>('person_skills'),
  skillSuggestions: () => invoke<SkillSuggestion[]>('skill_suggestions'),
  savePersonSkill: (skill: PersonSkillInput) => invoke<string>('save_person_skill', { skill }),
  deletePersonSkill: (id: string) => invoke<void>('delete_person_skill', { id }),
  certifications: () => invoke<Certification[]>('certifications', { today: today() }),
  saveCertification: (id: string | null, cert: CertInput) => invoke<string>('save_certification', { id, cert }),
  deleteCertification: (id: string) => invoke<void>('delete_certification', { id }),
  savePathway: (id: string | null, pathway: PathwayInput) => invoke<string>('save_pathway', { id, pathway }),
  deletePathway: (id: string) => invoke<void>('delete_pathway', { id }),
  dependencies: () => invoke<Dependency[]>('dependencies'),
  saveDependency: (id: string | null, dependency: DependencyInput) => invoke<string>('save_dependency', { id, dependency }),
  deleteDependency: (id: string) => invoke<void>('delete_dependency', { id }),
  errands: () => invoke<Errand[]>('errands'),
  saveErrand: (id: string | null, errand: Omit<Errand, 'id'>) => invoke<string>('save_errand', { id, errand }),
  deleteErrand: (id: string) => invoke<void>('delete_errand', { id }),
  // Batch H: what depends on what, cascades, triggers
  householdSystems: () => invoke<HouseholdSystem[]>('household_systems'),
  saveHouseholdSystem: (id: string | null, system: SystemInput) => invoke<string>('save_household_system', { id, system }),
  deleteHouseholdSystem: (id: string) => invoke<void>('delete_household_system', { id }),
  cascades: () => invoke<Cascade[]>('cascades'),
  hazardTriggers: () => invoke<HazardTrigger[]>('hazard_triggers'),
  saveHazardTrigger: (id: string | null, trigger: TriggerInput) => invoke<string>('save_hazard_trigger', { id, trigger }),
  deleteHazardTrigger: (id: string) => invoke<void>('delete_hazard_trigger', { id }),
  // Phase 3: rhythm
  openDigest: () => invoke<Digest>('open_digest', { today: today() }),
  digest: () => invoke<Digest>('digest', { today: today() }),
  /** Batch B: what needs attention now, for the opening window and the "!" buttons. */
  attention: () => invoke<Attention>('attention', { today: today() }),
  /** One contact's trust as counted; stale ties count as unsure until reconfirmed. */
  trustState: (id: string) => invoke<TrustState>('trust_state', { id, today: today() }),
  reconfirmTrust: (id: string) => invoke<void>('reconfirm_trust', { id, today: today() }),
  // Batch C: shopping trips, vendors and the spending split
  vendorKinds: () => invoke<VendorKind[]>('vendor_kinds'),
  stores: () => invoke<Store[]>('stores'),
  saveStore: (id: string | null, input: StoreInput) => invoke<string>('save_store', { id, input }),
  deleteStore: (id: string) => invoke<void>('delete_store', { id }),
  productVendor: (id: string) => invoke<ProductVendor>('product_vendor', { id }),
  setProductVendor: (id: string, vendorKind: string | null, storeIds: string[]) => invoke<void>('set_product_vendor', { id, vendorKind, storeIds }),
  shoppingList: () => invoke<ShopList>('shopping_list', { today: today() }),
  /** Readiness › Add to shopping trip (audit A1): a line on the trip by hand, until bought or taken off. */
  shopAdd: (productId: string | null, title: string, amount: number | null, unit: string, why: string | null) => invoke<string>('shop_add', { productId, title, amount, unit, why }),
  shopRemoveAdded: (id: string) => invoke<void>('shop_remove_added', { id }),
  /** The second window (audit A1): open it showing this request, read the request, or open a screen in the main window. */
  asideOpen: (request: AsideRequest) => invoke<void>('aside_open', { request }),
  asideRequest: () => invoke<AsideRequest | null>('aside_request'),
  asideGo: (screen: string) => invoke<void>('aside_go', { screen }),
  onAsideRequest: (cb: () => void) => listen('aside-request', () => cb()),
  onAsideGo: (cb: (screen: string) => void) => listen<string>('aside-go', (e) => cb(e.payload)),
  /** The household's own split across need tiers; null goes back to the default. */
  saveShopSplit: (split: TierShare[] | null) => invoke<void>('save_shop_split', { split }),
  finishTrip: (trip: TripInput) => invoke<TripDone>('finish_trip', { trip }),
  shoppingTrips: () => invoke<TripSummary[]>('shopping_trips'),
  /** About how many days the everyday pantry lasts: used first, never scored. */
  pantryDays: () => invoke<number | null>('pantry_days'),
  setPantryDays: (days: number | null) => invoke<void>('set_pantry_days', { days }),
  // Batch C: medicines and supplements
  medicines: () => invoke<MedPlan[]>('medicines', { today: today() }),
  saveMedicine: (id: string | null, input: MedInput) => invoke<string>('save_medicine', { id, input }),
  deleteMedicine: (id: string) => invoke<void>('delete_medicine', { id }),
  dosingFor: (id: string) => invoke<DoseGuide[]>('dosing_for', { id, today: today() }),
  dosingReference: () => invoke<DosingReference>('dosing_reference'),
  snoozeReminder: (key: string, days: number, reason: string) => invoke<string>('snooze_reminder', { key, days, reason, today: today() }),
  reminderDone: (key: string) => invoke<void>('reminder_done', { key, today: today() }),
  honestyReport: () => invoke<HonestyReport>('honesty_report', { today: today() }),
  tasks: () => invoke<Task[]>('tasks', { today: today() }),
  saveTask: (id: string | null, task: TaskInput) => invoke<string>('save_task', { id, task, today: today() }),
  deleteTask: (id: string) => invoke<void>('delete_task', { id }),
  runTask: (id: string, run: RunInput) => invoke<string>('run_task', { id, run }),
  taskRuns: (id: string) => invoke<RunRecord[]>('task_runs', { id }),
  productWear: (id: string) => invoke<Wear>('product_wear', { id }),
  giving: () => invoke<Giving>('giving', { today: today() }),
  logGift: (gift: GiftInput) => invoke<string>('log_gift', { gift, today: today() }),
  approveGift: (id: string, approver: string) => invoke<void>('approve_gift', { id, approver, today: today() }),
  declineGift: (id: string, approver: string) => invoke<void>('decline_gift', { id, approver }),
  // Phase 4: knowledge
  librarySearch: (query: string, group: SearchGroup | null = null, branch: string | null = null) => invoke<LibraryHit[]>('library_search', { query, group, branch }),
  libraryOverview: () => invoke<LibraryOverview>('library_overview'),
  booksStatus: () => invoke<BooksStatus>('books_status'),
  booksProgress: () => invoke<BooksProgress | null>('books_progress'),
  addBooks: (folder: string) => invoke<AddBooksReport>('add_books', { folder }),
  /** The folder the installer found the six Library downloads in, while books are missing (2026-12-04). */
  booksWaiting: () => invoke<string | null>('books_waiting'),
  /** Don't ask again about the books beside the installer. */
  booksWaitingClear: () => invoke<void>('books_waiting_clear'),
  copyBooks: (folder: string) => invoke<CopyBooksReport>('copy_books', { folder }),
  onBooksProgress: (cb: (p: BooksProgress) => void) => listen<BooksProgress>('books-progress', (e) => cb(e.payload)),
  guide: (id: string) => invoke<Guide>('guide', { id }),
  guidesForSkill: (skill: string) => invoke<GuideRow[]>('guides_for_skill', { skill }),
  skillFamilies: () => invoke<string[]>('skill_families'),
  /** Library › Skills and roles: each role's page and ladder (author, 2026-11-30). */
  rolePages: () => invoke<RolePage[]>('role_pages'),
  // Reports › Stewardship (author, 2026-11-30).
  stewardState: () => invoke<StewardState>('steward_state', { today: today() }),
  stewardSetPeriod: (kind: 'monthly' | 'quarterly') => invoke<void>('steward_set_period', { kind }),
  stewardStartCount: (location: string | null, vitalOnly: boolean) => invoke<string>('steward_start_count', { location, vitalOnly, today: today() }),
  stewardSetCounted: (line: string, counted: number | null, reason: string | null) => invoke<void>('steward_set_counted', { line, counted, reason }),
  stewardPostCount: (id: string, agreed: string[]) => invoke<string>('steward_post_count', { id, agreed, today: today() }),
  stewardCancelCount: (id: string) => invoke<void>('steward_cancel_count', { id }),
  stewardSettle: (line: string, reason: string, agreed: string[]) => invoke<string>('steward_settle', { line, reason, agreed, today: today() }),
  stewardClose: (agreed: string[], note: string | null) => invoke<string>('steward_close', { agreed, note, today: today() }),
  suggestFamilies: (text: string) => invoke<string[]>('suggest_families', { text }),
  /** Guides and manuals for a goal's or task's families, best first. */
  reads: (families: string[], text: string) => invoke<Read[]>('reads', { families, text }),
  saveGuide: (id: string | null, guide: GuideInput) => invoke<string>('save_guide', { id, guide }),
  deleteGuide: (id: string) => invoke<void>('delete_guide', { id }),
  guideFile: (id: string) => invoke<{ mime: string; base64: string }>('guide_file', { id }),
  herbPage: (id: string) => invoke<HerbPage>('herb_page', { id }),
  safetyGates: (q: { catalogItemId?: string | null; productId?: string | null; name?: string | null }) =>
    invoke<Gates | null>('safety_gates', { catalogItemId: q.catalogItemId ?? null, productId: q.productId ?? null, name: q.name ?? null }),
  finds: () => invoke<FindRow[]>('finds'),
  saveFind: (find: FindInput) => invoke<string>('save_find', { find }),
  deleteFind: (id: string) => invoke<void>('delete_find', { id }),
  photoData: (id: string) => invoke<string>('photo_data', { id }),
  addPhoto: (photo: PhotoInput) => invoke<string>('add_photo', { photo }),
  deletePhoto: (id: string) => invoke<void>('delete_photo', { id }),
  practiceLogs: () => invoke<PracticeRow[]>('practice_logs'),
  logPractice: (practice: PracticeInput) => invoke<string>('log_practice', { practice }),
  signOffPractice: (id: string, signerId: string) => invoke<number>('sign_off_practice', { id, signerId, today: today() }),
  deletePractice: (id: string) => invoke<void>('delete_practice', { id }),
  exportBinder: (path: string, only: string[] | null) => invoke<void>('export_binder', { path, only, today: today() }),
  binderHtml: (only: string[] | null) => invoke<string>('binder_html', { only, today: today() }),
  binderPrinted: () => invoke<void>('binder_printed'),
  /** Opens the Windows Save dialog for a printable page. Returns null if the user cancels. */
  chooseHtmlPath: (defaultName: string) =>
    save({ defaultPath: defaultName, filters: [{ name: 'Web page for printing', extensions: ['html'] }] }),
  /** Opens the Windows Save dialog. Returns null if the user cancels. */
  /** The Save dialog for a report as PDF or CSV. */
  chooseReportPath: (defaultName: string, format: 'csv' | 'pdf') =>
    save({ defaultPath: defaultName, filters: [format === 'pdf' ? { name: 'PDF', extensions: ['pdf'] } : { name: 'CSV (UTF-8)', extensions: ['csv'] }] }),
  chooseSavePath: (defaultName: string) =>
    save({ defaultPath: defaultName, filters: [{ name: 'CSV (UTF-8)', extensions: ['csv'] }] }),

  // ----- Phase 9: Community -----
  community: () => invoke<CommunityView>('community', { today: today() }),
  communityCreate: (name: string, group: string | null) => invoke<CommunitySelf>('community_create', { name, group }),
  communityUpdate: (name: string, group: string | null) => invoke<CommunitySelf>('community_update', { name, group }),
  communityCard: () => invoke<string>('community_card'),
  communitySaveCard: (path: string) => invoke<void>('community_save_card', { path }),
  communityPair: (path: string, words: string, agreed: string[]) => invoke<PeerView>('community_pair', { path, words, agreed, today: today() }),
  communitySetShares: (id: string, categories: string[], contacts: string[], agreed: string[]) =>
    invoke<PeerView>('community_set_shares', { id, categories, contacts, agreed, today: today() }),
  communitySetLevel: (id: string, level: 'community' | 'cooperation', agreed: string[]) => invoke<PeerView>('community_set_level', { id, level, agreed, today: today() }),
  communityReconfirm: (id: string) => invoke<PeerView>('community_reconfirm', { id, today: today() }),
  communityCloseCheck: (id: string, stillClose: boolean, agreed: string[]) => invoke<PeerView>('community_close_check', { id, stillClose, agreed, today: today() }),
  communityRevoke: (id: string, by: string) => invoke<PeerView>('community_revoke', { id, by, today: today() }),
  communityLinkPerson: (id: string, personId: string, on: boolean) => invoke<PeerView>('community_link_person', { id, personId, on, today: today() }),
  communitySend: (folder: string) => invoke<SendResult>('community_send', { folder, today: today() }),
  communityReceive: (folder: string) => invoke<ReceiveResult>('community_receive', { folder, today: today() }),
  communityOpenPackage: (path: string) => invoke<string>('community_open_package', { path, today: today() }),
  communitySavePackage: (id: string, path: string) => invoke<void>('community_save_package', { id, path, today: today() }),
  communityLedger: (peer: string | null = null) => invoke<AidRow[]>('community_ledger', { peer, today: today() }),
  communityAddAid: (input: AidInput) => invoke<string>('community_add_aid', { input }),
  communityAidReturned: (id: string, on: string = today()) => invoke<void>('community_aid_returned', { id, on }),
  communityRemoveAid: (id: string) => invoke<void>('community_remove_aid', { id }),
  communitySaveKey: (path: string, recovery: string) => invoke<void>('community_save_key', { path, recovery }),
  communityRestoreKey: (path: string, recovery: string) => invoke<CommunitySelf>('community_restore_key', { path, recovery }),
  setMissing: (personId: string, since: string | null) => invoke<void>('set_missing', { personId, since }),
  communitySetOptout: (personId: string, out: boolean) => invoke<void>('community_set_optout', { personId, out }),
  // ----- simple mode -----
  communityPlaces: () => invoke<Places>('community_places'),
  communitySetFolder: (path: string) => invoke<void>('community_set_folder', { path }),
  communitySwap: (stick: string | null = null) => invoke<SwapResult>('community_swap', { stick, today: today() }),
  communityMeet: (stick: string | null = null) => invoke<MeetStep>('community_meet', { stick }),
  communityMeetFinish: (path: string, words: string, agreed: string[], categories: string[]) =>
    invoke<PeerView>('community_meet_finish', { path, words, agreed, categories, today: today() }),
  communityAidArrived: (id: string, on: string = today()) => invoke<void>('community_aid_arrived', { id, on }),
  communityLoansFor: (productId: string) => invoke<LoanOut[]>('community_loans_for', { productId, today: today() }),
  /** Items out on loan through the aid ledger: product id → the households that have them. */
  communityLoansOut: () => invoke<Record<string, string[]>>('community_loans_out'),
  /** Inventory view: tick a non-perishable as used up, or kept and reused (null clears it). */
  setKeepKind: (id: string, kind: 'used_up' | 'kept' | null) => invoke<void>('set_keep_kind', { id, kind }),
  // ----- QR codes (a backup to Bluetooth) -----
  communityPackageText: (id: string) => invoke<string>('community_package_text', { id, today: today() }),
  communityAcceptText: (text: string) => invoke<string>('community_accept_text', { text, today: today() }),
  communityCardIn: (text: string) => invoke<FoundCard>('community_card_in', { text }),
  // Phase 9 stage 2: requests, answers, passing along for a group.
  communityRequests: () => invoke<RequestBoard>('community_requests', { today: today() }),
  communityPostRequest: (input: PostRequestInput, agreed: string[]) => invoke<string>('community_post_request', { input, agreed, today: today() }),
  communityCloseRequest: (id: string) => invoke<void>('community_close_request', { id, today: today() }),
  communityRemoveRequest: (id: string) => invoke<void>('community_remove_request', { id }),
  communityAnswerRequest: (id: string, note: string | null, withdrawn = false) => invoke<void>('community_answer_request', { id, note, withdrawn, today: today() }),
  communityRelayRequest: (id: string, on: boolean) => invoke<void>('community_relay_request', { id, on, today: today() }),
  // Prepare for a visit (stage 3, step 1): what would go out, what to block, the list for the Table.
  communityVisit: (peer: string) => invoke<Visit>('community_visit', { peer, today: today() }),
  communityVisitDraft: (peer: string, items: VisitItem[], notes: string) => invoke<Visit>('community_visit_draft', { peer, items, notes, today: today() }),
  communityVisitAgree: (peer: string, categories: string[], contacts: string[], items: VisitItem[], notes: string, agreed: string[]) =>
    invoke<Visit>('community_visit_agree', { peer, categories, contacts, items, notes, agreed, today: today() }),
  // Swap news nearby / Meet nearby: over the local network while the window is open.
  communityNearbyStart: (mode: 'swap' | 'meet') => invoke<void>('community_nearby_start', { mode, today: today() }),
  communityNearbyStop: () => invoke<void>('community_nearby_stop'),
  // ----- The Table (docs/features/exchange-table.md): its own window, live over the local network -----
  /** Go to the Table with a paired household: opens the Table's window and starts looking for them. */
  tableOpen: (peer: string) => invoke<void>('table_open', { peer, today: today() }),
  tableView: () => invoke<TableView | null>('table_view'),
  /** Several households at one table (2026-12-01): a Fellowship table (invited, up to 9) or a Village meeting. */
  tableOpenSeats: (kind: 'fellowship' | 'village', peers: string[]) => invoke<void>('table_open_seats', { kind, peers, today: today() }),
  tableSeats: () => invoke<SeatsView | null>('table_seats'),
  tableFocus: (peer: string) => invoke<void>('table_focus', { peer }),
  tableTheirSideOf: (peer: string) => invoke<TheirSide>('table_their_side_of', { peer, today: today() }),
  tableGoes: (errand: string, going: boolean) => invoke<void>('table_goes', { errand, going }),
  tableLeave: () => invoke<void>('table_leave'),
  tableTray: () => invoke<Tray>('table_tray', { today: today() }),
  tableTheirSide: () => invoke<TheirSide>('table_their_side', { today: today() }),
  tablePut: (input: PutInput) => invoke<PutResult>('table_put', { input, today: today() }),
  tableTake: (id: string) => invoke<void>('table_take', { id }),
  tableDivide: (what: string, shares: string[], dividerHolds: boolean, agreed: string[]) =>
    invoke<void>('table_divide', { what, shares, dividerHolds, agreed, today: today() }),
  tableChoose: (id: string, pick: number, agreed: string[]) => invoke<void>('table_choose', { id, pick, agreed, today: today() }),
  tableClear: (side: 'ours' | 'theirs') => invoke<void>('table_clear', { side }),
  tableAnswer: (id: string, answer: 'yes' | 'no' | 'talk', agreed: string[]) => invoke<void>('table_answer', { id, answer, agreed, today: today() }),
  tableSay: (text: string) => invoke<void>('table_say', { text }),
  tablePropose: (agreed: string[]) => invoke<void>('table_propose', { agreed, today: today() }),
  tableAccept: (agreed: string[]) => invoke<void>('table_accept', { agreed, today: today() }),
  tableCounter: () => invoke<void>('table_counter'),
  tableDecline: (reason: string) => invoke<void>('table_decline', { reason }),
  tableHanded: (id: string) => invoke<void>('table_handed', { id, today: today() }),
  tableCancel: (reason: string) => invoke<void>('table_cancel', { reason }),
  /** Agreed, nothing handed over yet: back to an open table (author, 2026-11-30). */
  tableReopen: (reason: string) => invoke<void>('table_reopen', { reason }),
  tableSaveDraft: () => invoke<Visit>('table_save_draft', { today: today() }),
  tablePreview: () => invoke<TablePreview>('table_preview', { today: today() }),
  tableFirearms: () => invoke<boolean>('table_firearms'),
  tableSetFirearms: (on: boolean, agreed: string[]) => invoke<void>('table_set_firearms', { on, agreed, today: today() }),
  exchanges: (peer: string | null = null) => invoke<ExchangeView[]>('exchanges', { peer, today: today() }),
  exchangeHandOver: (line: string) => invoke<void>('exchange_hand_over', { line, on: today(), today: today() }),
  exchangeArrived: (line: string) => invoke<void>('exchange_arrived', { line, on: today() }),
  exchangeAddInventory: (input: AddToInventory) => invoke<string>('exchange_add_inventory', { input }),
  /** Seal and part: what is handed over today and what is owed later (author, 2026-11-30). */
  tableSealPlan: () => invoke<SealPlan>('table_seal_plan', { today: today() }),
  tableSeal: (addReceived: boolean) => invoke<void>('table_seal', { addReceived, today: today() }),
  /** Inventory › Just received: what came from the Table and is not yet put away. */
  exchangeReceived: () => invoke<ReceivedGood[]>('exchange_received'),
  exchangePutAway: (input: PutAway) => invoke<string>('exchange_put_away', { input }),
  /** A lesson that came to us happened: it counts toward its goal (author, 2026-11-30). */
  exchangeLessonReceived: (line: string) => invoke<void>('exchange_lesson_received', { line, on: today() }),
  /** "Not something to keep": set a received line aside; its waiting item leaves the inventory. */
  exchangeDismissReceived: (line: string) => invoke<void>('exchange_dismiss_received', { line, on: today() }),
  exchangeCancel: (id: string, reason: string) => invoke<void>('exchange_cancel', { id, reason }),
  exchangeNotes: (id: string, notes: string | null, review: string | null) => invoke<void>('exchange_notes', { id, notes, review }),
  /** Progress at the Table: the same event as Swap news nearby, kind "table". */
  onTable: (cb: (e: NearbyEvent) => void) => listen<NearbyEvent>('community-nearby', (e) => cb(e.payload)),
  /** Emergency mode switched in the main window (the Table's window follows it). */
  onEmergencyMode: (cb: (on: boolean) => void) => listen<boolean>('emergency-mode', (e) => cb(e.payload)),
  announceEmergencyMode: (on: boolean) => emit('emergency-mode', on),
  /** Close the window this page is in (the Table's own window). */
  closeThisWindow: async () => {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
  },
  /** Progress from the nearby window; returns a function that stops listening. */
  onNearby: (cb: (e: NearbyEvent) => void) => listen<NearbyEvent>('community-nearby', (e) => cb(e.payload)),
  /** The Save dialog for a household card, package or key file. Returns null if cancelled. */
  chooseCommunitySave: (defaultName: string, kind: 'card' | 'package' | 'key') =>
    save({ defaultPath: defaultName, filters: [{ name: kind === 'card' ? 'Household card' : kind === 'key' ? 'Household key' : 'Adjuvandum package', extensions: [kind === 'card' ? 'adjcard' : kind === 'key' ? 'adjkey' : 'adjx'] }] }),
  /** The Open dialog for a card, package or key file. Returns null if cancelled. */
  chooseCommunityFile: async (kind: 'card' | 'package' | 'key') => {
    const r = await open({ multiple: false, directory: false, filters: [{ name: kind === 'card' ? 'Household card' : kind === 'key' ? 'Household key' : 'Adjuvandum package', extensions: [kind === 'card' ? 'adjcard' : kind === 'key' ? 'adjkey' : 'adjx'] }] });
    return typeof r === 'string' ? r : null;
  },
  /** The Open dialog for a folder: the courier stick or SD card. Returns null if cancelled. */
  chooseFolder: async () => {
    const r = await open({ directory: true, multiple: false });
    return typeof r === 'string' ? r : null;
  },
};

// ------------------------------------------------------------ batch B: after each save

/**
 * Calls that change the household's records, by name. After each one succeeds,
 * the listeners run: that is how the "!" counts stay live without polling.
 * A read that happens to match only costs one extra refresh.
 */
const SAVES = /^(save|delete|add|create|update|set[A-Z]|log[A-Z]|record|take|remove|approve|decline|checkIn|runTask|reduce|move|start[A-Z]|end[A-Z]|give|pack[A-Z]|fix|mark|signOff|snooze|reminderDone|emergencyPassed|depart|undo|tidy|weigh|sort|quick|confirm|unlock|recover|restore[A-Z]|reconfirm|finish|community(Create|Update|Pair|Set|Reconfirm|Close|Revoke|Link|Receive|Open|Add|Aid|Remove|Restore|Swap|Meet|Accept|CardIn|Post|Answer|Relay))/;
const saveListeners = new Set<() => void>();

/** Run `fn` after every save. Returns a function that stops it. */
export function onSaved(fn: () => void): () => void {
  saveListeners.add(fn);
  return () => saveListeners.delete(fn);
}

/** Is `name` a call that changes the household's records? */
export const isSave = (name: string) => SAVES.test(name);

/** Every call that succeeded, by name (action sounds listen here: src/lib/sound.ts). */
const callListeners = new Set<(name: string) => void>();
export function onCall(fn: (name: string) => void): () => void {
  callListeners.add(fn);
  return () => callListeners.delete(fn);
}

/** Tell the listeners that the call `name` finished (also used by the test fake). */
export function noteCall(name: string): void {
  if (SAVES.test(name)) saveListeners.forEach((f) => f());
  callListeners.forEach((f) => f(name));
}

function withSaveHook<T extends Record<string, unknown>>(o: T): T {
  const out: Record<string, unknown> = {};
  for (const [k, f] of Object.entries(o)) {
    out[k] =
      typeof f === 'function'
        ? (...a: unknown[]) => {
            const r = (f as (...x: unknown[]) => unknown)(...a);
            return r instanceof Promise ? r.then((v) => (noteCall(k), v)) : r;
          }
        : f;
  }
  return out as T;
}

export const api = withSaveHook(rawApi);

/** One line of the opening window (src-tauri/src/attention). */
export interface Alert {
  key: string;
  kind: 'emergency' | 'water' | 'lifeline' | 'expired' | 'task' | 'role' | 'goal' | 'expiring' | 'checkin' | 'drill' | 'tie' | 'medicine' | 'community';
  title: string;
  detail: string;
  screen: string;
  productId: string | null;
  goalId: string | null;
  personId: string | null;
  /** A tie line: offer "Reconfirmed with them". */
  reconfirm: boolean;
}
export interface TrustState { stored: string | null; effective: string | null; stale: boolean; confirmedOn: string | null; lastHelp: string | null; note: string | null }
export interface Attention { today: string; critical: Alert[]; caution: Alert[] }

// ------------------------------------------------------------ Phase 4: knowledge

export interface MushroomChecks { sporePrint: boolean; sporePrintColor: string | null; baseCup: boolean; crossSection: boolean; habitat: boolean }
export interface SafetyAck { lookAlikeSeen: boolean; mushroom: MushroomChecks; notForaged: boolean }
export interface Gates { name: string; lookAlike: string | null; fungus: boolean; carrotFamily: boolean; dangerous: boolean; sporePrint: string | null }

export type GuideKind = 'guide' | 'quick_card' | 'manual' | 'document' | 'recipe' | 'note';
/** A recommended guide or manual, and which of the goal's or task's families it serves. */
export interface Read extends GuideRow { families: string[] }
export interface GuideRow {
  id: string; kind: GuideKind; kindLabel: string; title: string; summary: string | null; skillName: string | null;
  origin: 'seed' | 'household'; source: string | null; hasFile: boolean; modifiedAt: string;
  /** Library shelf (manuals are grouped by it). */
  topic: string | null;
  /** May be included in a version of the app that is sold. */
  commercialOk: boolean;
  /** For this household only until this date (a work not yet free to share; none at present). */
  householdUntil?: string | null;
}
export interface FamilyCoverage { family: string; skills: string[]; guides: [string, string][] }
export interface Guide extends GuideRow {
  body: string | null; steps: string[]; practiceChecklist: string[]; sourceUrl: string | null; license: string | null;
  resourcePath: string | null; fileName: string | null; fileMime: string | null; fileSize: number | null; links: LinkView[];
  /** Household members who hold the skill this guide teaches, best first (from Skills; no link needed). */
  people: { personId: string; person: string; level: number; levelName: string }[];
  /** What modern research says of the old method a manual teaches. */
  evidence?: Evidence | null;
  /** How to read the book's worldview, where the author asked for one. */
  readerNote?: { title: string; text: string; sources: EvidenceSource[] } | null;
}
export interface EvidenceSource { title: string; org: string; country: string; url: string; book?: string; bookId?: string }
export interface Evidence { verdict: 'supported' | 'mixed' | 'none'; text: string; sources: EvidenceSource[] }
/** The order of knowledge (user, 2026-11-24): Branch › Subject › Section. */
export interface Branch { name: string; numeral: string; definition: string; basis: string; subjects: { name: string; about: string; sections: string[]; also?: { section: string; key: string; id: string }[] }[] }
export interface GuideInput {
  kind: GuideKind; title: string; summary?: string | null; body?: string | null; steps?: string[]; practiceChecklist?: string[];
  skillName?: string | null; source?: string | null; sourceUrl?: string | null; fileName?: string | null; fileMime?: string | null; fileBase64?: string | null;
}
/** Where we are (user, 2026-11-24): the home ZIP, a temporary one on the move, and towns. */
export interface PlaceHit { town: string; state: string; zip: string; miles: number; lat: number; lon: number; country: string }
/** Batch W: a place however it was given (postal code, town, coordinates, grid, map). */
export interface Spot { label: string; lat: number; lon: number; kind: 'postal' | 'town' | 'coords' | 'grid' | 'map' | 'home'; country: string; region: string | null }
export interface Leg { miles: number; km: number; direction: string; roadMiles: number }
export interface NearTown { label: string; country: string; miles: number; direction: string }
export interface MeetingLeg { which: string; text: string; found: string | null; leg: Leg | null }
export interface Pace { kmPerDay: number; milesPerDay: number; setBy: string; basis: string }
export interface WhereNow {
  here: Spot | null; away: boolean; since: string | null; home: Spot | null; nearest: NearTown | null;
  postal: [string, number] | null; decimal: string | null; dms: string | null; usng: string | null;
  toHome: Leg | null; meeting: MeetingLeg[]; pace: Pace; metricToo: boolean;
}
export interface MapRegion { id: string; name: string; country: string; kind: 'state' | 'province' | 'country'; d: string; cx: number; cy: number }
export interface NaMapData {
  projection: { kind: 'albers'; p1: number; p2: number; lat0: number; lon0: number; radiusKm: number; minX: number; maxY: number; scale: number };
  width: number; height: number; regions: MapRegion[];
}
export interface ZipPlace { zip: string; town: string; state: string; miles: number }
export interface Whereabouts { home: ZipPlace | null; current: ZipPlace | null; currentSince: string | null; workingZip: string | null; working: Spot | null }
/** "Before you begin": asked after first setup and after each major update. */
export interface AckState {
  needed: boolean; reason: 'first' | 'update' | 'changed' | null; version: string; acknowledgedVersion: string | null; acknowledgedOn: string | null;
  understandings: { key: string; group: string; text: string }[];
  /** The Terms of Use around the statements (About › Terms of Use). */
  termsIntro: string; termsClosing: string;
}
/** Batch F: the Adjuvandum Longevity Standard and a product's five ratings. */
export type LongevityKey = 'dependency' | 'shelf' | 'service' | 'repair' | 'maintenance';
export interface LongevityRating {
  key: LongevityKey; name: string; value: number | null;
  source: 'yours' | 'foodkeeper' | 'power source' | 'storage' | 'material' | 'estimate'; why: string | null; level: string | null;
}
export interface Longevity {
  productId: string; product: string; subcategory: string | null; consumable: boolean; score: number | null;
  ratings: LongevityRating[]; notes: string[]; swap: { purpose: string; spectrum: string[] } | null; edited: boolean;
}
export interface LongevityStandard {
  about: string; weights: Record<LongevityKey, number>; dimensions: { key: LongevityKey; name: string; what: string; levels: string[] }[];
  consumableNote: string; sources: string[];
}
export type SearchGroup = 'guides' | 'manuals' | 'herbs' | 'finds' | 'catalog';
export interface LibraryHit {
  kind: 'catalog_item' | 'guide' | 'forage_find'; id: string; title: string; label: string; snippet: string; dangerous: boolean;
  /** The Library's "Filter by" group, and a manual's branch of knowledge. */
  group: SearchGroup; branch: string | null;
}
export interface HerbRow { id: string; name: string; group: string; fungus: boolean; dangerous: boolean; active: boolean; rating: string | null }
export interface BinderStatus { printedAt: string | null; changedSince: string[]; catalogChanged: boolean }
export interface LibraryOverview {
  guides: GuideRow[]; herbs: HerbRow[]; unmatched: { guide: string; name: string }[];
  photosListed: number; photosInstalled: boolean; binder: BinderStatus;
  /** Skill families and the guides and manuals that serve each. */
  coverage: FamilyCoverage[];
  /** The order of knowledge for the Manuals shelves. */
  branches: Branch[];
  /** The same books by Maslow level and trade (data/manuals/library-index.json; the Ordinis crosswalk). */
  byNeed?: NeedLevel[];
}
export interface NeedLevel { tier: number; name: string; trades: { name: string; books: { id: string; title: string; home: boolean }[] }[] }
export interface Claim { label: string; origin: string; text: string }
export interface PhotoRef {
  id: string; caption: string; credit: string; sourceUrl: string | null; household: boolean; part: string | null; takenOn: string | null; place: string | null;
}
export interface LookAlike { id: string; name: string; dangerous: boolean; warning: string | null; photos: PhotoRef[] }
export interface FindRow {
  id: string; catalogItemId: string | null; name: string; kind: 'plant' | 'fungus'; foundOn: string; place: string | null;
  person: string | null; harvested: boolean; amount: string | null; notes: string | null; sporePrintColor: string | null; gardenGrown: boolean; recordedAt?: string;
}
export interface HerbPage {
  id: string; name: string; what: string | null; group: string | null; scientific: string[]; family: string | null; active: boolean;
  gates: Gates; tier1: Claim[]; tier2: Claim[]; cautions: string | null; avoidFor: string | null; householdWarnings: string[];
  facts: [string, string][]; source: string | null; sourceOrigins: string | null; lookAlikes: LookAlike[]; photos: PhotoRef[];
  guides: GuideRow[]; links: LinkView[]; finds: FindRow[];
}
export interface FindInput {
  catalogItemId: string | null; kind: 'plant' | 'fungus'; foundOn: string; place?: string | null; locationId?: string | null;
  personId?: string | null; harvested: boolean; amount?: string | null; notes?: string | null; safety: SafetyAck;
}
export interface PhotoInput {
  catalogItemId?: string | null; findId?: string | null; caption?: string | null; part?: string | null; takenOn?: string | null;
  place?: string | null; takenBy?: string | null; mime: string; base64: string;
}
export interface PracticeRow {
  id: string; personId: string; person: string; skill: string; guideId: string | null; guide: string | null; practicedOn: string;
  minutes: number | null; stepsDone: string[]; checklist: string[]; notes: string | null; signedOffBy: string | null;
  signedOffAt: string | null; levelBefore: number | null; levelAfter: number | null; recordedAt?: string;
}
export interface PracticeInput {
  personId: string; skill: string; guideId?: string | null; practicedOn: string; minutes?: number | null; stepsDone: string[]; notes?: string | null;
}

// ------------------------------------------------------------ Phase 3: rhythm

export type Tier = 'critical' | 'warning' | 'info';
export interface Reminder {
  key: string; tier: Tier; kind: string; title: string; detail: string; checklist: string[];
  since: string | null; newSinceLast: boolean; screen: string; productId: string | null; canDone: boolean; maxSnoozeDays: number;
}
export interface Snoozed { key: string; title: string; tier: Tier; until: string; reason: string; times: number }
export interface Digest {
  today: string; lastOpened: string | null; awayDays: number | null; catchUp: boolean;
  top: Reminder[]; more: Reminder[]; snoozed: Snoozed[];
  rotation: { code: number; name: string; owed: number; nextOn: string };
}
export interface SnoozeRecord { key: string; title: string; tier: Tier; times: number; repeated: boolean; activeUntil: string | null; history: [string, string, string][] }
export interface HonestyReport { snoozes: SnoozeRecord[]; repeated: number; loweredTargets: { on: string; summary: string }[] }

export type TaskKind = 'meal' | 'maintenance' | 'project' | 'drill' | 'routine';
export interface TaskLineInput { id?: string | null; productId: string; mode: 'consume' | 'wear'; planned: number; wearUnit?: 'hours' | 'uses' | null }
export interface TaskInput { name: string; kind: TaskKind; notes?: string | null; everyDays?: number | null; nextDue?: string | null; lines: TaskLineInput[]; families?: string[]; /** What failure looks like if it isn't done. */ antiVision?: string | null; /** Whose chore it is (kids' mode shows it on their page). */ personIds?: string[] }
export interface TaskLine { id: string; productId: string; product: string; mode: 'consume' | 'wear'; planned: number; wearUnit: 'hours' | 'uses' | null; unitLabel: string; onHand: number | null }
export interface Task {
  id: string; name: string; kind: TaskKind; notes: string | null; everyDays: number | null; nextDue: string | null;
  due: boolean; overdue: boolean; lastRun: string | null; runs: number; lines: TaskLine[]; families: string[]; antiVision: string | null;
  personIds: string[];
}
export interface RunInput { costCents?: number | null; currency?: string | null; hours?: number | null; runOn: string; notes?: string | null; lines: { lineId: string; actual: number }[] }
export interface RunRecord { id: string; runOn: string; recordedAt?: string; notes: string | null; lines: { product: string; planned: number; actual: number; variance: number }[] }
export interface Wear { hours: number; uses: number; lastOn: string | null }

export interface Givable { productId: string; name: string; category: string; unit: string; onHand: number; keep: number; givable: number }
export interface NearExpiry { lotId: string; productId: string; name: string; unit: string; goodThrough: string; onHand: number; givable: number }
export interface GiftRow { id: string | null; givenOn: string; recordedAt?: string | null; recipient: string; circle: string | null; kind: string; what: string; status: 'pending' | 'given' | 'declined'; approvedBy: string | null }
export interface Giving {
  floorDays: number; foodDays: number | null; waterDays: number | null;
  reserve: Givable[]; nearExpiry: NearExpiry[]; surplus: Givable[]; unrated: number;
  teachers: { person: string; skill: string }[]; heads: { id: string; name: string }[];
  pending: GiftRow[]; history: GiftRow[];
}
export type GiftKind = 'near_expiry' | 'surplus' | 'reserve' | 'skill' | 'money';
export interface GiftInput {
  kind: GiftKind; givenOn: string; recipient: string; circleId?: string | null; productId?: string | null; lotId?: string | null;
  quantity?: number | null; hours?: number | null; amountUsd?: number | null; currency?: string | null; description?: string | null; approvedBy?: string | null;
  /** The contact it went to (logs the help on their page), or a typed name saved as a contact in this circle. */
  personId?: string | null; saveContactCircle?: string | null;
}

/** Turn whatever a command threw into a sentence for the screen. */
export function errorText(e: unknown): string {
  const t = typeof e === 'string' ? e : e instanceof Error ? e.message : 'Something went wrong.';
  // An unsafe combination refused by the backend (Fuel & Heating, 2026-12-10), in words.
  if (t.startsWith(`${UNSAFE_REFUSED}: `)) return `Not saved: ${t.slice(UNSAFE_REFUSED.length + 2)} Change where it runs, or acknowledge the risk under "Where it runs".`;
  return t;
}

export const MIN_PIN_CHARS = 8;

/** A household as the sign-in screen shows it: the name it chose to show, never anything from inside it. */
export interface ShownHousehold { id: string; label: string; listed: boolean }
export type MoveWay = 'wifi' | 'bluetooth';
/** phase: waiting, moving, done, failed or stopped. */
export interface MoveProgress { phase: string; text: string; bytes: number; total: number; file: string | null }
export interface SignIn { listed: ShownHousehold[]; current: ShownHousehold; several: boolean }

// ------------------------------------------------------------ batch C: shopping and medicines

export interface VendorKind { kind: string; carries: string; examples: string[] }
export interface Store { id: string; name: string; vendorKind: string | null; address: string | null; notes: string | null; products: number }
export interface StoreInput { name: string; vendorKind: string | null; address: string | null; notes: string | null }
export interface ProductVendor { vendorKind: string | null; storeIds: string[] }
/** One line of the stockpile's shopping list (src-tauri/src/shopping). */
export interface ShopLine {
  key: string; title: string; amount: number | null; unit: string; why: string; kind: 'gap' | 'restock' | 'added'; urgent: boolean;
  /** Need tier after Maslow, 1 (physiological) to 5. */
  tier: number;
  productId: string | null; category: string | null; vendorKind: string | null; stores: string[];
  unitPriceCents: number | null; estCents: number | null;
}
export interface TierShare { tier: number; pct: number }
export interface ShopList {
  today: string; lines: ShopLine[]; split: TierShare[]; defaultSplit: TierShare[]; splitIsCustom: boolean; splitBasis: string; pantryDays: number | null;
}
export interface TripLine { productId: string; quantity: number; costCents: number | null; expiresOn: string | null; locationId: string | null }
export interface TripInput { tripDate: string; store: string | null; budgetCents: number | null; currency?: string | null; split: TierShare[]; notes: string | null; lines: TripLine[] }
export interface TripDone { tripId: string; lots: number; toFinish: string[] }
export interface TripSummary { id: string; tripDate: string; store: string | null; budgetCents: number | null; spentCents: number; currency?: string | null; items: number; byTier: [number, number][] }
export const TIER_NAMES = ['Physiological', 'Safety', 'Belonging', 'Esteem', 'Self-actualization'];
export const DOSE_TIMES = ['morning', 'noon', 'evening', 'bedtime'] as const;

export interface MedInput {
  productId: string; personId: string | null; dose: number | null; doseUnit: string | null; times: string[]; asNeeded: boolean;
  purpose: string | null; startOn: string | null; stopOn: string | null; prescriber: string | null; pharmacy: string | null;
  rxNumber: string | null; refillsLeft: number | null; nextRefill: string | null; notes: string | null;
}
export interface MedPlan extends MedInput {
  id: string; product: string; person: string; kind: 'prescription' | 'otc' | 'supplement' | 'herb' | 'other';
  strength: string | null; activeIngredient: string | null; active: boolean; unitsPerDose: number | null; perDay: number | null; onHand: number;
  daysLeft: number | null; status: 'critical' | 'caution' | 'ok' | 'unknown'; statusNote: string;
}
export interface DoseSource { title: string; org: string; country: string; url: string }
export interface DoseGuide {
  key: string; name: string; purpose: string; adult: string; childRule: string | null; childStrength: string | null;
  forPerson: string | null; chosenBy: string | null; under2: string; cautions: string[]; table: [string, string][]; sources: DoseSource[];
}
export interface DosingReference { about: string; oldRules: string; never: [string, DoseSource][]; guides: DoseGuide[] }

// ------------------------------------------------------------ Phase 9: Community

export interface CommunitySelf { householdId: string; name: string; groupName: string | null; fingerprint: string[]; keySavedAt: string | null; createdAt: string }
export interface Decider { id: string; name: string }
export interface Deciders { people: Decider[]; why: string }
export interface Coverage { lifeline: string; days: number | null; status: string }
export interface SkillShare { skill: string; level: number; count: number; people: string[] }
export interface Worker { person: string; tag: string; careers: string[]; roles: string[]; teaches: string[] }
export interface ContactShare { name: string; phone: string | null; note: string | null }
export interface Share {
  v: number; household: string; group: string | null; made: string; level: string;
  coverage?: Coverage[] | null; offers?: string[] | null; needs?: string[] | null; skills?: SkillShare[] | null;
  employability?: Worker[] | null; town?: string | null; contacts?: ContactShare[] | null;
  people?: number | null; requests?: Notice[] | null; answers?: RequestAnswer[] | null;
}
export interface Notice {
  id: string; origin: string; originName: string; kind: 'need' | 'offer'; lifeline: string | null; what: string; note: string | null;
  urgent: boolean; postedOn: string; untilOn: string; closed: boolean; relayOk: boolean; via: string | null;
}
export interface RequestAnswer { requestId: string; origin: string; from: string; fromName: string; note: string | null; onDate: string; withdrawn: boolean; via: string | null }
export interface RequestMatch { household: string; peerId: string | null; reason: string; strength: number; trust: 'confirmed' | 'unsure' | 'not paired'; via: string | null }
export interface MyRequest { notice: Notice; lifelineName: string | null; open: boolean; closedOn: string | null; to: string[]; matches: RequestMatch[] }
export interface IncomingRequest {
  notice: Notice; lifelineName: string | null; fromPeer: string; fromPeerName: string; posterPaired: boolean; open: boolean;
  myAnswer: RequestAnswer | null; weCould: string[]; relayed: boolean; canRelay: boolean;
}
export type NearbyEvent =
  | { kind: 'looking'; seconds: number }
  | { kind: 'swapped'; name: string; got: boolean; sent: boolean; note: string | null }
  | { kind: 'card'; id: string; name: string; path: string; paired: boolean; words: string[]; number: string }
  | { kind: 'problem'; text: string }
  | { kind: 'network'; text: string }
  | { kind: 'stopped'; reason: string }
  | { kind: 'table'; view: TableView }
  | { kind: 'unpaired'; count: number };
/** Prepare for a visit (src-tauri/src/community/visit.rs). */
export type VisitKind = 'bring' | 'ask' | 'talk' | 'promise';
export interface VisitItem {
  id: string | null; kind: VisitKind; what: string; lifeline: string | null;
  /** One of our own things from the inventory, with how many to bring; how many we have now is read fresh. */
  productId?: string | null; quantity?: number | null; onHand?: number | null; unit?: string | null;
  /** What it is at the Table (author, 2026-11-30): never guessed when it is set. */
  tableKind?: TableKind | null;
}

/** The Table (src-tauri/src/community/table.rs and exchange.rs). */
export type TableKind = 'good' | 'skill' | 'service' | 'loan' | 'info';
export const TABLE_KINDS: [TableKind, string][] = [
  ['good', 'Goods'],
  ['skill', 'Skills (teaching)'],
  ['service', 'Services (work)'],
  ['loan', 'Loans'],
  ['info', 'Information'],
];
export interface TableItem {
  id: string; kind: TableKind; what: string; quantity?: number | null; unit?: string | null; prepared?: boolean; requested?: boolean;
  due?: string | null; details?: string | null; categoryCode?: number | null; subcategory?: string | null; expiresOn?: string | null;
}
export interface TableReply { answer: 'yes' | 'no' | 'talk'; by: string; waiting: boolean }
export interface Placed { item: TableItem; reply: TableReply | null; placedBy: 'ours' | 'theirs'; handedOn: string | null }
export interface ListEntry { id: string; kind: TableKind; what: string; quantity: number | null; unit: string | null; details: string | null }
export type TableStatus = 'draft' | 'proposed_by_you' | 'proposed_by_them' | 'countered' | 'agreed' | 'completed' | 'cancelled';
/** Seats (2026-12-01): every household at the table, each pair on its own sealed table. */
export interface SeatsView { kind: 'table' | 'fellowship' | 'village'; focus: string | null; tables: TableView[]; unpaired: number; max: number }
/** Cut and choose (2026-12-01): one household divides a shared lot into two shares, the other chooses. */
export interface Division {
  id: string; what: string; shares: [string, string]; dividedBy: 'ours' | 'theirs'; by: string; dividerHolds: boolean;
  chosen: number | null; chosenBy: string | null;
}
export interface TableView {
  peerId: string; peer: string; phase: 'looking' | 'seated' | 'left' | 'closed'; note: string | null; news: boolean;
  /** "Wi-Fi" or "Bluetooth", once seated. */
  link?: string | null;
  /** Who goes?: errands a household at this table said it will go on. */
  goes?: { side: 'ours' | 'theirs'; errand: string; by: string }[];
  ours: Placed[]; theirs: Placed[]; theirLists: { offers: ListEntry[]; needs: ListEntry[] }; divisions: Division[];
  proposal: { bySide: 'ours' | 'theirs'; by: string; digest: string } | null; countered: boolean;
  agreed: { number: string; digest: string; ourBy: string; theirBy: string; on: string } | null;
  cancelled: string | null; said: { side: 'ours' | 'theirs'; text: string }[]; status: TableStatus; history: string[];
}
export interface TrayGood {
  productId: string; name: string; category: string; code: number; subcategory: string | null; unit: string; onHand: number;
  days: number | null; cue: 'ok' | 'low' | 'out'; kept: boolean; lock: string | null; reserve: boolean; givable: number;
}
export interface Tray {
  goods: TrayGood[]; skills: { skill: string; people: string[] }[];
  prepared: { id: string; list: VisitKind; what: string; productId: string | null; quantity: number | null; unit: string | null; tableKind: TableKind | null }[];
  firearmsAllowed: boolean;
}
export interface TheirSide {
  receivedOn: string | null; stale: boolean; coverage: { lifeline: string; days: number | null; status: string }[];
  offers: string[]; needs: string[]; skills: { skill: string; people: string[] }[];
  relationship: string; fingerprint: string[]; lastExchange: string | null;
}
export interface PutInput { item: TableItem; productId?: string | null; reason?: string | null }
export type PutRefusal = { kind: 'locked'; text: string } | { kind: 'warning'; warnings: string[] } | { kind: 'invalid'; text: string };
export interface PutResult { ok: boolean; refusal: PutRefusal | null }
export interface TablePreview {
  scenario: string; scenarioId: string; duration: string; days: number; summary: string;
  lines: { lifeline: string; before: number | null; after: number | null; cue: 'ok' | 'low' | 'out'; text: string }[];
}
export interface ExchangeLine {
  id: string; giver: 'ours' | 'theirs'; kind: TableKind; what: string; quantity: number | null; unit: string | null; due: string | null;
  details: string | null; categoryCode: number | null; subcategory: string | null; expiresOn: string | null; productId: string | null;
  floorReason: string | null; handedOn: string | null; arrivedOn: string | null; addedProductId: string | null;
}
export interface ExchangeView {
  id: string; peerId: string; peer: string; status: 'agreed' | 'completed' | 'cancelled'; onDate: string; number: string;
  ourBy: string; theirBy: string; notes: string | null; reviewNote: string | null; cancelReason: string | null; completedOn: string | null;
  lines: ExchangeLine[]; history: string[];
}
export interface SealLine { id: string; giver: 'ours' | 'theirs'; kind: TableKind; what: string; note: string }
export interface SealPlan { exchangeId: string; peer: string; number: string; today: SealLine[]; later: SealLine[] }
export interface ReceivedGood {
  lineId: string; exchangeId: string; peer: string; onDate: string; kind: TableKind; what: string; details: string | null; productId: string | null;
  name: string; categoryId: string | null; subcategoryId: string | null; quantity: number; unit: string | null; expiresOn: string | null;
}
export interface PutAway {
  lineId: string; name: string; categoryId: string; subcategoryId: string | null; quantity: number; unit: string | null; expiresOn: string | null;
  locationId: string | null; on: string;
}
export interface AddToInventory { lineId: string; name: string; quantity: number; unit: string | null; expiresOn: string | null; locationId: string | null; on: string }
export interface CategoryPreview { id: string; label: string; shared: boolean; allowed: boolean; lines: string[] }
export interface Visit {
  peerId: string; peer: string; level: string; categories: CategoryPreview[]; contacts: string[]; fresh: boolean;
  items: VisitItem[]; notes: string;
  loans: { what: string; direction: 'given' | 'received'; returnDue: string | null; overdue: boolean }[];
  requests: { side: 'ours' | 'theirs'; kind: 'need' | 'offer'; what: string; urgent: boolean; answered: boolean }[];
  theirNewsDays: number | null; agreedBy: string | null; agreedAt: string | null; changedSince: boolean;
}
export interface RequestBoard { mine: MyRequest[]; incoming: IncomingRequest[]; lifelines: [string, string][]; speaksFor: string | null }
export interface PostRequestInput { kind: 'need' | 'offer'; lifeline: string | null; what: string; note?: string | null; urgent: boolean; openDays?: number | null; relayOk: boolean; to: string[] }
export interface Received { receivedOn: string; madeAt: string; stale: boolean; daysOld: number; share: Share }
export interface CoopAdvice { trustCurrent: boolean; given: number; received: number; practiced: number; ready: boolean; notes: string[] }
export interface PeerView {
  id: string; name: string; groupName: string | null; fingerprint: string[]; level: 'community' | 'cooperation';
  pairedOn: string; trustConfirmedOn: string; trust: 'confirmed' | 'unsure'; closeCheckedOn: string | null; closeDue: boolean;
  revokedOn: string | null; lastSentAt: string | null; lastReceivedAt: string | null;
  shares: string[]; contacts: string[]; people: string[]; received: Received | null; advice: CoopAdvice;
}
export interface CommunityView {
  me: CommunitySelf | null; deciders: Deciders | null; decidersProblem: string | null; peers: PeerView[];
  categories: [string, string][]; aidKinds: [string, string][]; optouts: string[]; courierFolder: string;
}
export interface SendResult { written: string[]; nothingShared: string[]; folder: string }
export interface ReceiveResult { accepted: string[]; refused: { file: string; reason: string }[]; forOthers: number; waiting: string[]; cleared: number }
export interface Places { sharingFolder: string; folderNote: string | null; chosen: boolean; sticks: string[] }
export interface SwapResult {
  stick: string | null; received: string[]; left: string[]; nothingShared: string[]; waiting: string[];
  refused: { file: string; reason: string }[]; cleared: number;
}
export interface FoundCard { id: string; name: string; path: string; paired: boolean }
export interface MeetStep { stick: string | null; cards: FoundCard[] }
export interface LoanOut { entryId: string; peer: string; onDate: string; returnDue: string | null; arrivedOn: string | null; overdue: boolean }
export interface AidRow {
  id: string; peerId: string; peer: string; direction: 'given' | 'received'; kind: string; what: string; forWhom: string | null;
  onDate: string; returnDue: string | null; returnedOn: string | null; ours: boolean; fromGift: boolean; overdue: boolean;
  arrivedOn: string | null; productId: string | null; quantity: number | null;
}
export interface AidInput { peerId: string; direction: 'given' | 'received'; kind: string; what: string; forWhom?: string | null; onDate: string; returnDue?: string | null; productId?: string | null; quantity?: number | null }

// ------------------------------------------------------------- risk (author, 2026-12-07)

export type ToleranceLevel = 'cautious' | 'middle' | 'bold';
export interface RiskTolerance {
  tolerance: ToleranceLevel | null;
  /** The Hunker-Down case the register plans against. */
  case: 'worst' | 'likely' | 'best';
  length: 'long' | 'likely' | 'short';
}
export type Likelihood = 'highly_likely' | 'likely' | 'unlikely';
export type RiskResponse = 'accept' | 'avoid' | 'mitigate' | 'share' | 'transfer';
export interface RiskEntry {
  scenario: string;
  name: string;
  lengthDays: number;
  lengthLabel: string;
  first: string | null;
  day: number | null;
  severity: number;
  likelihood: Likelihood | null;
  score: number | null;
  band: string | null;
  withinTolerance: boolean | null;
  response: RiskResponse | null;
  ownerId: string | null;
  owner: string | null;
  nextStep: string | null;
  suggested: string | null;
  warning: string | null;
}
export interface RiskEntryInput {
  scenario: string;
  likelihood: Likelihood | null;
  response: RiskResponse | null;
  ownerId: string | null;
  nextStep: string | null;
}
export interface RiskChoice {
  n: number;
  a: string;
  b: string;
  difference: number;
}
export interface RiskAttitude {
  personId: string;
  name: string;
  choices: string | null;
  takenOn: string | null;
  safe: number | null;
  consistent: boolean | null;
  rRange: string | null;
  lean: string | null;
}
export interface RiskRegister {
  tolerance: RiskTolerance;
  accepts: string;
  entries: RiskEntry[];
  blocked: string | null;
  attitudes: RiskAttitude[];
  severityRule: string;
  bandRule: string;
  sources: string[];
}

// ------------------------------------------------------------ the second window (audit A1, 2026-12-11)
/** A thing to get, offered in the second window's Add to shopping trip. */
export interface AsideShopItem { productId: string | null; name: string; unit: string; amount: number | null }
/** What the second window shows: one action at a time, sent by the main window. */
export type AsideRequest =
  | { kind: 'goal'; title: string; goal: { title: string; notes: string; lifeline?: string | null; maslowTier?: number } }
  | { kind: 'shop'; title: string; why: string; items: AsideShopItem[] };
