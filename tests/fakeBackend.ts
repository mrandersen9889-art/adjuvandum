/**
 * An in-memory stand-in for the Rust backend, with the same shape as
 * src/lib/api. Lets the interface be tested without compiling Rust.
 * (The real backend has its own tests in src-tauri.)
 */
import type { Status, ChangeRow, AppInfo, Repair, Task } from '../src/lib/api';
import { planningFake } from './planningFake';
import { rhythmFake } from './rhythmFake';
import { peopleFake } from './peopleFake';
import { testrunFake } from './testrunFake';
import { riskFake } from './riskFake';
import { emergencyFake } from './emergencyFake';
import { bugoutFake } from './bugoutFake';
import { knowledgeFake, gatesOf, checkStock } from './knowledgeFake';
import { reportsFake } from './reportsFake';
import { complexityFake } from './complexityFake';
import { careersFake } from './careersFake';
import { communityFake } from './communityFake';
import { tableFake } from './tableFake';
import { waterFake } from './waterFake';
import { mealsFake } from './mealsFake';
import { stovesFake } from './stovesFake';
import { radioFake } from './radioFake';
import { stewardFake } from './stewardFake';
import { shopMedFake } from './shopMedFake';

// The same keys as src-tauri/src/welcome (wording shortened).
const UNDERSTANDINGS: [string, string, string][] = [
  ['not_advice', 'What Adjuvandum is', 'Adjuvandum is a planning aid. It is not medical, legal, financial or other professional advice.'],
  ['as_is', 'What Adjuvandum is', 'Adjuvandum is provided as is, without warranty of any kind.'],
  ['stockpile', 'What Adjuvandum is', 'I track my stockpile here, not everyday supplies.'],
  ['own_risk', 'Safety', 'Hazardous work described in the app is done at my own risk.'],
  ['foraging', 'Safety', 'No wild plant or mushroom is eaten on this app\'s word. Photos are never proof of identity.'],
  ['dosing', 'Safety', 'Medicine doses shown here come from published sources.'],
  ['children', 'Safety', 'As the adult in charge, I am responsible for the children in my care.'],
  ['laws', 'Law', 'Laws differ where I live and travel. I am responsible for following them.'],
  ['library', 'Knowledge and data', 'The Library is a tool to help me learn, not a substitute for my own judgment.'],
  ['data_dated', 'Knowledge and data', 'Reference data can be incomplete or out of date. The app is not a navigation device.'],
  ['vendors', 'Knowledge and data', 'Store and brand names are examples, not endorsements.'],
  ['pin_key', 'My data', 'My PIN and printed recovery key are the only way in. Keeping backups is my responsibility.'],
  ['updates_manual', 'My data', 'Adjuvandum never checks for updates on its own. A download is used only if it is complete; otherwise the app keeps the last complete data.'],
  ['village_sharing', 'My data', 'When I pair with another household, the app shares only what I turn on for that household.'],
  ['local_link', 'My data', "Meet nearby, the Table and Bluetooth talk only to the other household's computer."],
];

const LONGEVITY_DIMS = [
  { key: 'dependency', name: 'Dependency', what: 'What it needs to work.', levels: ['Grid power or a network', "A brand's own batteries, fuel or parts", 'Common supplies', 'Renewable inputs', 'Nothing but human effort'] },
  { key: 'shelf', name: 'Shelf life', what: 'Unused, in storage.', levels: ['Under 6 months', '6 to 12 months', '1 to 3 years', '3 to 10 years', 'Over 10 years'] },
  { key: 'service', name: 'Service life', what: 'In regular use.', levels: ['Under 1 year', '1 to 3 years', '3 to 10 years', '10 to 25 years', 'Over 25 years'] },
  { key: 'repair', name: 'Repairability', what: 'Fixed when it breaks.', levels: ['Sealed or throwaway', 'Specialist only', 'Special tools', 'Common tools', 'Simple to mend'] },
  { key: 'maintenance', name: 'Maintenance', what: 'Keeping it working.', levels: ['Frequent skilled service', 'Regular service', 'Periodic care', 'Occasional cleaning', 'Essentially none'] },
] as const;
const longevityMine: Record<string, Record<string, number>> = {};
function longevityOf(productId: string) {
  const W: Record<string, number> = { dependency: 25, shelf: 20, service: 20, repair: 20, maintenance: 15 };
  const base: Record<string, number> = { dependency: 3, shelf: 4, service: 2, repair: 1, maintenance: 3 };
  const mine = longevityMine[productId] ?? {};
  const ratings = LONGEVITY_DIMS.map((d) => {
    const value = mine[d.key] ?? base[d.key];
    return { key: d.key, name: d.name, value, source: mine[d.key] ? 'yours' : d.key === 'repair' ? 'material' : 'estimate', why: d.key === 'repair' ? 'Nonstick coatings wear off.' : null, level: d.levels[value - 1] };
  });
  const score = Math.round(ratings.reduce((a, r) => a + (r.value - 1) * 25 * W[r.key], 0) / 100);
  return {
    productId, product: 'Nonstick frying pan', subcategory: 'Cooking', consumable: false, score, ratings, notes: [],
    swap: { purpose: 'Cooking pan', spectrum: ['Nonstick pan (high)', 'Stainless steel pan (middle)', 'Cast-iron or carbon-steel pan (low)'] }, edited: !!longevityMine[productId],
  };
}

export function makeFakeBackend(start: 'setup' | 'locked' | 'unlocked' = 'setup') {
  const s = {
    phase: start as Status['phase'],
    pin: start === 'setup' ? '' : 'household-pin',
    recovery: 'ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23-4567',
    pendingRecovery: '',
    failed: 0,
    log: [] as ChangeRow[],
    exports: [] as string[],
    // An already-unlocked household has been through "Before you begin"; a new one has not.
    acked: start !== 'setup',
    updated: false,
    backupMade: null as string | null,
    backupPlace: null as string | null,
    drillAt: null as string | null,
    restoredFrom: '',
    kept: [] as string[],
    broughtBack: '',
    kids: null as string | null,
    saver: false,
    usdaChecked: null as string | null,
    usdaWaiting: null as string | null,
    checks: [] as { on: string; source: string; status: string; message: string }[],
    usdaReply: 'updated' as 'updated' | 'format_changed' | 'up_to_date',
    kidsDone: [] as string[],
    kidsPracticed: [] as string[],
  };
  let practicing = false;
  const onMove = new Set<(p: unknown) => void>();
  const moved = (p: unknown) => onMove.forEach((cb) => cb(p));
  const hh = { homes: [{ id: 'home', label: 'Household 1', listed: true }], cur: 'home', last: 'home', saved: {} as Record<string, { pin: string; phase: Status['phase'] }> };
  function hhSwitch(id: string) {
    if (id === hh.cur) return;
    hh.saved[hh.cur] = { pin: s.pin, phase: s.phase === 'unlocked' ? 'locked' : s.phase };
    const n = hh.saved[id];
    s.pin = n.pin;
    s.phase = n.phase;
    hh.cur = id;
  }
  const status = (): Status => ({ phase: s.phase, lockoutSeconds: 0, kids: s.phase === 'unlocked' ? s.kids : null, practice: s.phase === 'unlocked' && practicing });
  let onLocked: ((st: Status) => void) | null = null;
  let aside: unknown = null;
  const log = (summary: string) =>
    s.log.unshift({ occurred_at: '2026-11-16T20:00:00Z', entity: 'security', entity_id: null, action: 'updated', summary });
  const norm = (k: string) => k.replace(/[\s-]/g, '').toUpperCase();
  const updatesView = () => ({
    usdaInUse: '2026-04-30',
    usdaBuiltIn: '2026-04-30',
    usdaWaiting: s.usdaWaiting,
    lastChecked: s.usdaChecked,
    lastReport: !s.usdaChecked
      ? null
      : s.usdaReply === 'format_changed'
        ? { status: 'format_changed' as const, current: '2026-04-30', newest: '2026-10-29', message: 'USDA changed the layout of Foundation Foods 2026-10-29: food.csv is missing. The food data you have (2026-04-30) stays in use until a software update reads the new layout.', added: 0, removed: 0, changed: 0, items: [] }
        : { status: 'updated' as const, current: '2026-04-30', newest: '2026-10-29', message: 'USDA Foundation Foods 2026-10-29 is ready (400 foods: 6 new, 1 removed, 12 with changed values). It is used from the next time Adjuvandum opens. Values you typed from labels are never changed.', added: 6, removed: 1, changed: 12, items: [{ product: 'Pinto beans', food: 'Beans, pinto, mature seeds, raw', before: 347, after: 352, others: ['iron_mg', 'vitamin_b12_ug'] }] },
    radioDownloadedOn: null,
    history: s.checks,
  });

  const api = {
    status: async () => status(),
    // The practice household itself is tested in Rust (src-tauri/src/practice.rs); here only the switch.
    practiceStart: async () => ((practicing = true), status()),
    practiceEnd: async () => ((practicing = false), status()),
    beginSetup: async (pin: string) => {
      s.pin = pin;
      return s.recovery;
    },
    finishSetup: async () => {
      s.phase = 'unlocked';
      hh.last = hh.cur;
      log('Encrypted database created; PIN and recovery key set');
      return status();
    },
    cancelSetup: async () => {},
    // Batch F: longevity, by the same standard (src-tauri/src/longevity, checked there).
    longevityStandard: async () => ({
      about: 'The Adjuvandum Longevity Standard.', weights: { dependency: 25, shelf: 20, service: 20, repair: 20, maintenance: 15 },
      dimensions: LONGEVITY_DIMS, consumableNote: 'A consumable is used up, not worn out.', sources: ['USDA FoodKeeper'],
    }),
    longevity: async (productId: string) => longevityOf(productId),
    saveLongevity: async (productId: string, ratings: Record<string, number> | null) => {
      if (ratings && Object.values(ratings).some((v) => v < 1 || v > 5)) throw 'Each rating is 1 to 5.';
      if (ratings) longevityMine[productId] = { ...ratings };
      else delete longevityMine[productId];
    },
    longevityScores: async () => Object.fromEntries(Object.keys(longevityMine).map((id) => [id, longevityOf(id).score])),
    acknowledgments: async () => ({
      needed: !s.acked, reason: s.acked ? null : s.updated ? 'update' : 'first', version: s.updated ? '0.2.0' : '0.1.0',
      acknowledgedVersion: s.acked || s.updated ? '0.1.0' : null, acknowledgedOn: s.acked || s.updated ? '2026-11-24' : null,
      understandings: UNDERSTANDINGS.map(([key, group, text]) => ({ key, group, text })),
      termsIntro: 'These are the terms on which Adjuvandum is used.', termsClosing: 'They are always here, in About › Terms of Use.',
    }),
    acknowledge: async (keys: string[]) => {
      const left = UNDERSTANDINGS.filter(([k]) => !keys.includes(k)).length;
      if (left) throw `Tick each statement to go on (${left} left).`;
      s.acked = true;
    },
    reviewAcknowledgments: async () => {
      s.acked = false;
      s.updated = false;
    },
    /** Test helper: pretend a major update came since the last acknowledgment. */
    _majorUpdate: () => {
      s.acked = false;
      s.updated = true;
    },
    // Several households on one computer (src-tauri/src/households.rs, tested there): each its own PIN.
    signInHouseholds: async () => {
      const set = (id: string) => (id === hh.cur ? s.phase !== 'setup' : hh.saved[id]?.phase !== 'setup');
      const cur = hh.homes.find((h) => h.id === hh.cur)!;
      const listed = hh.homes.filter((h) => h.listed && set(h.id)).sort((x) => (x.id === hh.last ? -1 : 0));
      return structuredClone({ listed, current: cur, several: hh.homes.filter((h) => set(h.id)).length > 1 });
    },
    householdChoose: async (id: string) => (hhSwitch(id), status()),
    householdChooseByName: async (name: string) => {
      const h = hh.homes.find((x) => x.label.toLowerCase() === name.trim().toLowerCase() && (x.id === hh.cur ? s.phase !== 'setup' : hh.saved[x.id]?.phase !== 'setup'));
      if (!h) throw 'No household by that name is set up on this computer. Check the spelling.';
      hhSwitch(h.id);
      return status();
    },
    householdAdd: async (label: string, listed: boolean) => {
      if (!label.trim()) throw 'Give the household a name to show at sign-in (a nickname is fine).';
      if (hh.homes.some((h) => h.label.toLowerCase() === label.trim().toLowerCase())) throw 'Another household on this computer has that name. Choose another.';
      const id = `hh-${hh.homes.length}`;
      hh.homes.push({ id, label: label.trim(), listed });
      hh.saved[id] = { pin: '', phase: 'setup' };
      hhSwitch(id);
      return status();
    },
    householdBack: async () => {
      const gone = hh.cur;
      hhSwitch(hh.last);
      if (hh.saved[gone]?.phase === 'setup') hh.homes.splice(hh.homes.findIndex((h) => h.id === gone), 1);
      return status();
    },
    householdRename: async (label: string, listed: boolean) => {
      const h = hh.homes.find((x) => x.id === hh.cur)!;
      Object.assign(h, { label: label.trim(), listed });
      return { ...h };
    },
    // Moving to a new device (src-tauri/src/moving.rs, tested there over a real connection): the other computer
    // is pretended. Its household is "The Okafors", PIN "old-device-pin".
    onMoveProgress: async (cb: (p: unknown) => void) => (onMove.add(cb), () => onMove.delete(cb)),
    moveReceiveStart: async () => {
      setTimeout(() => moved({ phase: 'done', text: 'The household file is here, still encrypted.', bytes: 10, total: 10, file: 'incoming' }), 400);
      return '123456';
    },
    moveSendStart: async (_way: string, code: string) => {
      if (code.replace(/[^0-9]/g, '').length !== 6) throw 'Type the 6-digit code the new computer shows.';
      setTimeout(() => moved({ phase: 'done', text: 'Moved. The new computer has the household; open it there with the same PIN.', bytes: 10, total: 10, file: null }), 0);
    },
    moveProgress: async () => ({ phase: '', text: '', bytes: 0, total: 0, file: null }),
    moveStop: async () => {},
    moveOpen: async (_path: string | null, secret: string) => {
      if (secret !== 'old-device-pin') throw 'That is not correct. 4 tries left before a 5-minute wait.';
      if (s.phase !== 'setup') {
        const id = `hh-${hh.homes.length}`;
        hh.homes.push({ id, label: 'The Okafors', listed: true });
        hh.saved[id] = { pin: secret, phase: 'locked' };
        hhSwitch(id);
      } else {
        hh.homes.find((h) => h.id === hh.cur)!.label = 'The Okafors';
        s.pin = secret;
      }
      s.phase = 'unlocked';
      hh.last = hh.cur;
      return status();
    },
    moveRemoveHere: async (pin: string) => {
      if (pin !== s.pin) throw 'That is not correct. 4 tries left before a 5-minute wait.';
      practicing = false;
      s.phase = 'setup';
      s.kids = null;
      onLocked?.(status());
      return status();
    },
    unlock: async (pin: string) => {
      if (pin !== s.pin) {
        s.failed++;
        throw `That is not correct. ${5 - s.failed} tries left before a 5-minute wait.`;
      }
      s.phase = 'unlocked';
      hh.last = hh.cur;
      return status();
    },
    recover: async (key: string, newPin: string) => {
      if (norm(key) !== norm(s.recovery)) throw 'That PIN or recovery key is not correct.';
      s.pin = newPin;
      s.phase = 'unlocked';
      return status();
    },
    lock: async () => {
      practicing = false;
      s.phase = 'locked';
      s.kids = null;
      return status();
    },
    // The second window (audit A1): what it was asked to show, read back by AsideWindow in tests.
    asideOpen: async (r: unknown) => {
      aside = structuredClone(r);
    },
    asideRequest: async () => structuredClone(aside),
    asideGo: async () => {},
    onAsideGo: async () => () => {},
    onAsideRequest: async () => () => {},
    onLocked: async (cb: (st: Status) => void) => {
      onLocked = cb;
      return () => (onLocked = null);
    },
    /** Test helper: Windows went to sleep or was locked (Windows key + L). */
    _systemLock: () => {
      s.phase = 'locked';
      s.kids = null;
      onLocked?.(status());
    },
    changePin: async (current: string, newPin: string) => {
      if (current !== s.pin) throw 'That is not correct.';
      s.pin = newPin;
      log('PIN changed');
    },
    beginNewRecoveryKey: async (pin: string) => {
      if (pin !== s.pin) throw 'That is not correct.';
      s.pendingRecovery = 'ZZZZ-YYYY-XXXX-WWWW-VVVV-UUUU-TTTT-SSSS';
      return s.pendingRecovery;
    },
    confirmNewRecoveryKey: async () => {
      s.recovery = s.pendingRecovery;
      log('New recovery key issued');
    },
    cancelNewRecoveryKey: async () => {
      s.pendingRecovery = '';
    },
    recentChanges: async (limit?: number) => s.log.slice(0, limit ?? s.log.length),
    exportChangeLog: async (path: string) => {
      s.exports.push(path);
      return s.log.length;
    },
    appInfo: async (): Promise<AppInfo> => ({
      name: 'Adjuvandum',
      version: '0.1.0',
      buildDate: '2026-11-16',
      dataDir: 'C:\\Users\\test\\AppData\\Local\\Adjuvandum',
      backupsDir: 'C:\\Users\\test\\AppData\\Local\\Adjuvandum\\backups',
    }),
    openDonationPage: async () => {},
    chooseSavePath: async (name: string) => `C:\\Users\\test\\Documents\\${name}`,
    // Phase 10: backups (the real checks are in src-tauri/src/backup/tests.rs).
    backupState: async () => ({ lastMade: s.backupMade, lastPlace: s.backupPlace, lastDrill: s.drillAt, drillSummary: s.drillAt ? 'Backup of 2026-12-02 checked: 2 people, 3 items, 4 lots, 0 photos; sound' : null }),
    chooseBackupSave: async (name: string) => `E:\\${name}`,
    chooseBackupOpen: async () => 'E:\\Adjuvandum backup 2026-12-02.adjbackup',
    makeBackup: async (path: string) => {
      s.backupMade = '2026-12-02T15:00:00Z';
      s.backupPlace = path;
      return { path, sizeBytes: 5_242_880, sameDrive: path.startsWith('C:') };
    },
    checkBackup: async (_path: string, key: string) => {
      if (norm(key) !== norm(s.recovery)) throw 'That recovery key does not open this backup. Use the recovery key that was current when the backup was made. 4 tries left before a 5-minute wait.';
      s.drillAt = '2026-12-02T15:05:00Z';
      return { made: '2026-12-02T15:00:00Z', appVersion: '0.1.0', schema: 'same' as const, people: 2, products: 3, lots: 4, photos: 0, guides: 1, lastChange: '2026-12-02T14:59:00Z', sound: true, sizeBytes: 5_242_880, household: 'Miller Household' };
    },
    previewBackup: async (_path: string, key: string) => {
      if (norm(key) !== norm(s.recovery)) throw 'That recovery key does not open this backup.';
      return { made: '2026-12-02T15:00:00Z', appVersion: '0.1.0', schema: 'same' as const, people: 2, products: 3, lots: 4, photos: 0, guides: 1, lastChange: '2026-12-02T14:59:00Z', sound: true, sizeBytes: 5_242_880, household: 'Miller Household' };
    },
    // Data a restore set aside (2026-12-03): one copy, Testy Family, old PIN 'testy-pin-1'.
    keptCopies: async () => s.kept.map((stamp) => ({ stamp, replaced: stamp.replace(/T(\d+)-(\d+)-(\d+)Z/, 'T$1:$2:$3Z'), sizeBytes: 3_145_728 })),
    checkKept: async (stamp: string, secret: string) => {
      if (!s.kept.includes(stamp)) throw 'That kept copy was not found.';
      if (secret !== 'testy-pin-1') throw 'That does not open this copy. Use the PIN (or recovery key) it had before the restore. 4 tries left before a 5-minute wait.';
      return { made: stamp, appVersion: '?', schema: 'same' as const, people: 3, products: 7, lots: 9, photos: 1, guides: 0, lastChange: '2026-12-03T14:00:00Z', sound: true, sizeBytes: 3_145_728, household: 'Testy Family' };
    },
    bringBackKept: async (stamp: string, secret: string) => {
      if (secret !== 'testy-pin-1') throw 'That does not open this copy.';
      s.kept = s.kept.filter((k) => k !== stamp).concat('2026-12-03T16-00-00Z');
      s.broughtBack = stamp;
      s.pin = secret;
      s.phase = 'unlocked';
      s.acked = true;
      return status();
    },
    restoreBackup: async (path: string, key: string, newPin: string) => {
      if (norm(key) !== norm(s.recovery)) throw 'That recovery key does not open this backup.';
      s.restoredFrom = path;
      s.pin = newPin;
      s.phase = 'unlocked';
      s.acked = true;
      return status();
    },
    powerSaver: async () => s.saver,
    // Phase 10: newer public data (the real conversion is tested in src-tauri/src/updates)
    dataUpdatesState: async () => updatesView(),
    checkNewerData: async (today: string) => {
      s.usdaChecked = today;
      if (s.usdaReply === 'updated') s.usdaWaiting = '2026-10-29';
      const v = updatesView();
      s.checks.unshift({ on: today, source: 'USDA foods', status: s.usdaReply, message: v.lastReport!.message });
      return updatesView();
    },
    // Phase 10: Kids' corner (the real rules are in src-tauri/src/kids/tests.rs).
    kidsStart: async () => {
      const kids = (await api.household()).filter((x: { ageYears: number | null }) => x.ageYears != null && x.ageYears < 14);
      if (!kids.length) throw 'No one in the household is under 14.';
      s.kids = 'all';
      return status();
    },
    kidsPage: async () => {
      const people = ((await api.household()) as { id: string; name: string; ageYears: number | null }[]).filter((x) => x.ageYears != null && x.ageYears < 14);
      const tasks = await api.tasks();
      const skillsAll = await api.personSkills();
      return people.map((p) => ({
        personId: p.id,
        name: p.name,
        age: p.ageYears!,
        chores: tasks.filter((t: Task) => (t.personIds ?? []).includes(p.id)).map((t: Task) => {
          const done = s.kidsDone.includes(t.id);
          return { id: t.id, name: t.name, kind: t.kind, due: t.due && !done, overdue: t.overdue && !done, doneToday: done, nextDue: t.nextDue, everyDays: t.everyDays };
        }),
        skills: skillsAll.filter((x: { personId: string }) => x.personId === p.id).map((x: { skill: string; level: number }) => ({
          skill: x.skill, family: null, level: Math.max(1, x.level), levelName: ['Novice', 'Practiced', 'Proficient', 'Can teach'][Math.max(1, x.level) - 1],
          lastPracticed: null, practicedToday: s.kidsPracticed.includes(`${p.id}:${x.skill}`), about: null, start: 'Tie it ten times with your eyes closed.',
        })),
      }));
    },
    kidsChoreDone: async (personId: string, taskId: string) => {
      const t = (await api.tasks()).find((x: Task) => x.id === taskId);
      if (!t || !(t.personIds ?? []).includes(personId)) throw 'That chore is not on this page.';
      if (s.kidsDone.includes(taskId)) throw 'Already done today. Well done!';
      s.kidsDone.push(taskId);
      return api.kidsPage();
    },
    kidsPracticed: async (personId: string, skill: string) => {
      s.kidsPracticed.push(`${personId}:${skill}`);
      return api.kidsPage();
    },
    kidsLeave: async (pin: string) => {
      if (pin !== s.pin) throw 'That is not correct. 4 tries left before a 5-minute wait.';
      s.kids = null;
      return status();
    },
    ...inventoryFake(),
  };
  return { api, state: s };
}

/**
 * Phase 1: a small in-memory inventory. Enough to exercise every screen:
 * two categories, a few catalog entries (including a mushroom and a
 * carrot-family plant, for the safety gates), products, lots, links, people.
 */
import type {
  Category, FieldDef, Hit, LinkView, LocationRow, ProductInput, LotInput, Split, Person, PersonInput, Needs, EntityType, CatalogEntry,
} from '../src/lib/api';

export function inventoryFake() {
  const cats: Category[] = [
    { id: 'cat1', code: 1, name: 'Food and Water', subcategories: [{ id: 'sub-canned', name: 'Canned' }, { id: 'sub-water', name: 'Water' }] },
    { id: 'cat2', code: 2, name: 'Medicine and Medical Supplies', subcategories: [{ id: 'sub-herbs', name: 'Herbs and teas' }] },
    { id: 'cat3', code: 3, name: 'Utilities', subcategories: [] },
  ];
  const catalog: CatalogEntry[] = [
    { id: 'ci-beans', name: 'Canned beans', categoryId: 'cat1', subcategoryId: 'sub-canned', what: 'Cooked beans', howUsed: 'Protein', tags: null, source: 'Curated', extra: {}, links: [] },
    { id: 'ci-morel', name: 'Morel', categoryId: 'cat2', subcategoryId: 'sub-herbs', what: 'Edible spring mushroom', howUsed: null, tags: 'Fungi', source: 'Mycological references', extra: { 'Spore print (fungi)': 'Cream', 'Look-alike warning': 'False morels (Gyromitra) are deadly.', Group: 'Fungi: edible (expert ID required)', 'Look-alikes': 'False morels' }, links: [] },
    { id: 'ci-false-morel', name: 'False morels', categoryId: 'cat2', subcategoryId: 'sub-herbs', what: 'Wrinkled, brain-like caps', howUsed: null, tags: 'Fungi; Poisonous', source: 'Michigan DNR', extra: { 'Spore print (fungi)': 'Cream', 'Look-alike warning': 'Mistaken for true morels.', Group: 'Fungi: deadly (never eat)', 'Combined clinical rating': 'DEADLY: never eat' }, links: [] },
    { id: 'ci-fennel', name: 'Fennel seed', categoryId: 'cat2', subcategoryId: 'sub-herbs', what: 'Carrot family (Apiaceae) seed', howUsed: null, tags: null, source: 'Curated', extra: { Group: 'Digestive', 'Look-alike warning': 'Poison hemlock and water hemlock are in the same family.' }, links: [] },
    { id: 'ci-calendula', name: 'Calendula', categoryId: 'cat2', subcategoryId: 'sub-herbs', what: 'Pot marigold', howUsed: 'Salve on burns', tags: 'Herbs', source: 'RxList (Natural Medicines)', extra: { Group: 'Skin and wound', 'Look-alike warning': 'None significant when bought or garden-grown', 'Combined clinical rating': 'Good: effective for burns (Natural Medicines)', 'U.S. evidence (NIH / Natural Medicines)': 'Good: effective for burns; possibly effective for wounds', 'EU traditional or established use (EMA)': 'Traditional use: minor skin inflammation and wound healing', 'Survival-literature use': 'Survival lit. (Alton): teas, creams and salves', 'Cautions and interactions': 'Daisy-family allergy', 'Avoid for': 'Ragweed or daisy allergy; pregnancy (oral)', Scientific: 'Calendula officinalis' }, links: [] },
    { id: 'ci-yarrow', name: 'Wild carrot', categoryId: 'cat2', subcategoryId: 'sub-herbs', what: 'Carrot family (Apiaceae) plant', howUsed: null, tags: null, source: 'Curated', extra: { 'Look-alike warning': 'Poison hemlock.' }, links: [] },
  ];
  const fields: FieldDef[] = [
    { key: 'servings_per_container', label: 'Servings per container', kind: 'number', unit: null, options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'serving_size_measure', label: 'Serving size, household measure', kind: 'text', unit: null, options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'serving_size_g', label: 'Serving size, grams', kind: 'number', unit: 'g', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'calories', label: 'Calories', kind: 'number', unit: 'kcal', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'total_fat_g', label: 'Total fat', kind: 'number', unit: 'g', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'saturated_fat_g', label: 'Saturated fat', kind: 'number', unit: 'g', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'sodium_mg', label: 'Sodium', kind: 'number', unit: 'mg', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'protein_g', label: 'Protein', kind: 'number', unit: 'g', options: null, help: null, section: 'Nutrition Facts', collapsed: false },
    { key: 'magnesium_mg', label: 'Magnesium', kind: 'number', unit: 'mg', options: null, help: null, section: 'Micronutrients: electrolytes', collapsed: true },
    { key: 'storage_type', label: 'Storage', kind: 'choice', unit: null, options: ['Shelf-stable', 'Refrigerated', 'Frozen'], help: null, section: 'Food', collapsed: false },
  ];
  type P = ProductInput & { id: string; keepKind?: 'used_up' | 'kept' | null; lots: { id: string; quantity: number; onHand: number; locationId: string | null; acquiredOn: string; expiresOn: string | null }[] };
  const products: P[] = [];
  const repairs: Record<string, Repair[]> = {};
  const locations: { id: string; parentId: string | null; name: string; kind: string; forHunker: boolean; forBugout: boolean }[] = [];
  const links: { id: string; fromType: EntityType; fromId: string; linkType: string; toType: EntityType; toId: string }[] = [];
  const people: (Person & { deleted?: boolean })[] = [];
  const relations: { personId: string; otherId: string; role: string; memberKind: string | null; adopted: boolean }[] = [];
  // Batch A fakes.
  const memorials: { personId: string; name: string; household: boolean; diedOn: string; note: string | null; lastRoles: string[]; associated: string[] }[] = [];
  const handed: Record<string, string> = {};
  let houseSaved: string[] = [];
  const living = () => people.filter((p) => !p.deleted);
  const supremeId = (): string | null => {
    const heads = living().filter((p) => p.headOfHousehold);
    const hus = heads.find((h) => relations.some((r) => r.personId === h.id && r.role === 'husband' && living().some((p) => p.id === r.otherId)));
    return (hus ?? heads[0])?.id ?? null;
  };
  const staysChosen: Record<string, string[]> = {};
  const houseOrder = () => {
    const sup = supremeId();
    const byDefault = [...living().filter((p) => p.id === sup), ...living().filter((p) => p.headOfHousehold && p.id !== sup), ...living().filter((p) => !p.headOfHousehold)];
    const order = [...houseSaved.map((id) => byDefault.find((p) => p.id === id)).filter((p) => !!p), ...byDefault.filter((p) => !houseSaved.includes(p.id))] as typeof byDefault;
    const oldest = living().find((p) => (p.ageYears ?? 0) >= 18 && !p.needsCare);
    return {
      custom: houseSaved.length > 0,
      people: order.map((p) => {
        const minor = p.ageYears != null && (p.ageYears as number) < 18;
        const adults = living().filter((a) => a.id !== p.id && (a.ageYears ?? 0) >= 18 && !a.needsCare);
        const parents = adults.filter((a) => relations.some((r) => r.personId === a.id && r.otherId === p.id && ['father', 'mother', 'parent'].includes(r.role)));
        const chosen = (staysChosen[p.id] ?? []).map((id) => adults.find((a) => a.id === id)).filter((a) => !!a) as typeof adults;
        const placed = !(minor || p.needsCare) ? [] : chosen.length ? chosen : minor && parents.length ? parents : oldest && oldest.id !== p.id ? [oldest] : [];
        return {
          id: p.id, name: p.name, phone: null, age: p.ageYears ?? null, stage: '', head: !!p.headOfHousehold, supreme: p.id === sup, needsCare: !!p.needsCare,
          staysWith: placed.length ? placed.map((a) => a.name).join(' and ') : null,
          staysReason: !placed.length ? null : chosen.length ? 'chosen by the household' : minor && parents.length ? (parents.length === 1 ? 'a parent' : 'their parents') : minor ? 'oldest adult able to give care (no parent or kin recorded)' : 'next of kin (needs care)',
          staysWithIds: placed.map((a) => a.id),
          staysCustom: chosen.length > 0,
        };
      }),
    };
  };
  const leftOf = (id: string) => {
    const cands = living().filter((p) => p.id !== id && (p.ageYears ?? 0) >= 18).map((p) => ({ id: p.id, name: p.name, why: p.headOfHousehold ? 'head of household, 0 duties now' : '0 duties now' }));
    const ref = `role-of-${id}`;
    return handed[ref] ? [] : [{ kind: 'duty', refId: ref, what: 'Shutoffs (lead) in every plan', candidates: cands }];
  };

  const LABEL: Record<string, string> = {
    husband: 'Husband', wife: 'Wife', spouse: 'Spouse', father: 'Father', mother: 'Mother', parent: 'Parent', son: 'Son', daughter: 'Daughter', child: 'Child',
    grandparent: 'Grandparent', grandchild: 'Grandchild', sibling: 'Sibling', sibling_in_law: 'Sibling-in-law', other_relative: 'Other relative',
    household_member: 'Household member', hosts: 'Host',
  };
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const plan = planningFake(() => people.filter((p) => !p.deleted), () => products);
  const people8 = peopleFake(() => people.filter((p) => !p.deleted), plan);
  const community = communityFake(() => people.filter((p) => !p.deleted) as never);
  const em = emergencyFake(() => people.filter((p) => !p.deleted), () => people8.outsideForCalling());
  const rhythm8 = rhythmFake(() => people.filter((p) => !p.deleted), () => products);

  const pathOf = (id: string): string => {
    const l = locations.find((x) => x.id === id)!;
    return l.parentId ? `${pathOf(l.parentId)} › ${l.name}` : l.name;
  };
  const rowsOfLocations = (): LocationRow[] =>
    locations.map((l) => ({ ...l, path: pathOf(l.id), depth: pathOf(l.id).split(' › ').length - 1 }));
  const nameOf = (t: EntityType, id: string) =>
    t === 'product' ? products.find((p) => p.id === id)?.name ?? '' : t === 'catalog_item' ? catalog.find((c) => c.id === id)?.name ?? '' : t === 'location' ? pathOf(id) : people.find((p) => p.id === id)?.name ?? '';
  const LABELS: Record<string, [string, string]> = {
    needs: ['Needs', 'Used by'], substitute_for: ['Substitute for', 'Can be replaced by'], works_with: ['Works with', 'Works with'],
    look_alike_of: ['Look-alike of', 'Look-alike of'], teaches: ['Teaches', 'Taught by'], source: ['Source of', 'Comes from'],
    stored_at: ['Stored at', 'Stores'], part_of: ['Part of', 'Has part'], led_to: ['Led to', 'Came from'],
  };
  const linksFor = (t: EntityType, id: string): LinkView[] =>
    links
      .filter((l) => (l.fromType === t && l.fromId === id) || (l.toType === t && l.toId === id))
      .map((l) => {
        const mine = l.fromType === t && l.fromId === id;
        const [ot, oid] = mine ? [l.toType, l.toId] : [l.fromType, l.fromId];
        return { id: l.id, linkType: l.linkType, label: LABELS[l.linkType][mine ? 0 : 1], otherType: ot, otherId: oid, otherName: nameOf(ot, oid), origin: 'household' as const };
      });
  // One USDA reference food, per 100 g: 91 kcal, 6.03 g protein, 138 mg sodium.
  const USDA_BEANS = { fdcId: 175238, description: 'Beans, black, mature seeds, canned, low sodium', category: 'Legumes and Legume Products', source: 'SR Legacy' };
  const PER100: Record<string, number> = { calories: 91, protein_g: 6.03, sodium_mg: 138 };
  const nutritionOf = (a: Record<string, unknown>) => {
    const g = Number(a.serving_size_g) || 0;
    const ref = !!a.reference_fdc_id;
    return {
      perServing: Object.keys(PER100).map((k) =>
        a[k] !== undefined ? { key: k, amount: Number(a[k]), from: 'label' as const }
        : ref && g ? { key: k, amount: (PER100[k] * g) / 100, from: 'usda' as const }
        : { key: k, amount: null, from: 'unknown' as const }),
      reference: ref ? USDA_BEANS.description : null,
      servingSizeG: g || null,
      note: ref && !g ? 'Enter the serving size in grams.' : null,
    };
  };
  const onHand = (p: P) => p.lots.reduce((s, l) => s + l.onHand, 0);
  const addLots = (p: P, lot: LotInput, splits: Split[]) => {
    const parts = splits.length ? splits : [{ locationId: null, quantity: lot.quantity }];
    if (Math.abs(parts.reduce((s, x) => s + x.quantity, 0) - lot.quantity) > 1e-9) throw 'The locations do not add up.';
    return parts.map((sp) => {
      const id = nid('lot');
      p.lots.push({ id, quantity: sp.quantity, onHand: sp.quantity, locationId: sp.locationId, acquiredOn: lot.acquiredOn, expiresOn: lot.expiresOn ?? null });
      return id;
    });
  };

  const reduceStockBase = async (productId: string, quantity: number, reason: string) => {
    if (!['used', 'donated', 'spoiled', 'expired', 'broken', 'lost', 'stolen'].includes(reason)) throw 'Choose a reason.';
    const p = products.find((x) => x.id === productId)!;
    if (onHand(p) < quantity) throw `Only ${onHand(p)} on hand; can't take away ${quantity}.`;
    let left = quantity;
    const taken = [];
    for (const l of p.lots) {
      const q = Math.min(left, l.onHand);
      if (q <= 0) continue;
      l.onHand -= q;
      left -= q;
      taken.push({ lotId: l.id, quantity: q });
    }
    return taken;
  };

  return {
    categories: async () => cats,
    templateFields: async (categoryId: string) => (categoryId === 'cat1' ? fields : categoryId === 'cat2' ? [{ key: 'strength', label: 'Strength', kind: 'text', section: 'Medicine', help: null, unit: null, options: [] }] as never[] : []),
    search: async (q: string, kinds: EntityType[]): Promise<Hit[]> => {
      const t = q.toLowerCase();
      const hits: Hit[] = [];
      if (kinds.includes('product')) for (const p of products) if (p.name.toLowerCase().includes(t)) hits.push({ kind: 'product', id: p.id, name: p.name, detail: 'Yours' });
      if (kinds.includes('catalog_item')) for (const c of catalog) if (c.name.toLowerCase().includes(t)) hits.push({ kind: 'catalog_item', id: c.id, name: c.name, detail: 'Catalog' });
      if (kinds.includes('location')) for (const l of rowsOfLocations()) if (l.path.toLowerCase().includes(t)) hits.push({ kind: 'location', id: l.id, name: l.name, detail: l.path });
      return hits;
    },
    catalogEntry: async (id: string) => catalog.find((c) => c.id === id)!,
    products: async () =>
      products.map((p) => ({
        id: p.id, name: p.name, brand: p.brand ?? null, category: cats.find((c) => c.id === p.categoryId)!.name, subcategory: null, unit: p.unit ?? 'each',
        onHand: onHand(p), incomplete: !!p.incomplete, critical: !!p.critical, belowReorderPoint: false, daysOfCoverage: null,
        needsSpare: !!p.critical && onHand(p) < 2, singlePlace: false, nextExpiry: null,
        categoryCode: cats.find((c) => c.id === p.categoryId)!.code, perishable: [1, 2].includes(cats.find((c) => c.id === p.categoryId)!.code),
        needsDate: false, keepKind: p.keepKind ?? null,
      })),
    setKeepKind: async (id: string, kind: 'used_up' | 'kept' | null) => {
      products.find((x) => x.id === id)!.keepKind = kind;
    },
    productDetail: async (id: string) => {
      const p = products.find((x) => x.id === id)!;
      const total = onHand(p);
      return {
        catalogItemId: null, brand: null, subcategoryId: null, unit: 'each', condition: null, notes: null, minOnHand: null, burnRateEstimate: null,
        leadTimeDays: null, renewable: 'unknown', critical: false, redundancyTarget: null, safetyStock: null, usesCount: null, planTag: null,
        heldFor: 'household', incomplete: false, attributes: {}, keepKind: p.keepKind ?? null,
        ...p,
        repairs: structuredClone(repairs[id] ?? []),
        needsRepair: (repairs[id] ?? []).filter((r) => !r.fixedOn).reduce((s, r) => s + r.quantity, 0),
        category: cats.find((c) => c.id === p.categoryId)!.name, subcategory: null,
        fields: p.categoryId === 'cat1' ? fields : [],
        lots: p.lots.map((l) => ({ ...l, location: l.locationId ? pathOf(l.locationId) : null, dateType: l.expiresOn ? 'best_by' : 'none', costCents: null })),
        flow: (() => {
          const upp = Number(p.attributes?.units_per_package) > 0 ? Number(p.attributes!.units_per_package) : null;
          const rate = p.burnRateEstimate ?? null;
          const perContainer = rate === null ? null : rate / (upp ?? 1);
          return {
            onHand: total, burnRateActual: null, burnRateEstimate: rate, burnRate: rate, leadTimeDays: null, safetyStock: 0, reorderPoint: 0, belowReorderPoint: false,
            daysOfCoverage: perContainer ? total / (perContainer / 7) : null, critical: !!p.critical, redundancyTarget: p.critical ? 2 : null, hasSpare: p.critical ? total >= 2 : null,
            unitsPerPackage: upp, unitName: (p.attributes?.unit_name as string) ?? null, onHandUnits: upp ? total * upp : null, burnRateContainers: perContainer,
          };
        })(),
        dispersal: { places: [], atRisk: false },
        links: linksFor('product', id),
      };
    },
    createEntry: async (product: ProductInput, lot: LotInput | null, splits: Split[]) => {
      checkStock(gatesOf(catalog.find((c) => c.id === product.catalogItemId)), product.safety);
      if (!product.name.trim()) throw 'A product needs a name.';
      const p: P = { ...product, id: nid('prod'), lots: [] };
      products.push(p);
      if (lot) addLots(p, lot, splits);
      return p.id;
    },
    updateProduct: async (id: string, product: ProductInput) => {
      Object.assign(products.find((p) => p.id === id)!, product);
    },
    deleteProduct: async (id: string) => {
      products.splice(products.findIndex((p) => p.id === id), 1);
    },
    addLots: async (productId: string, lot: LotInput, splits: Split[]) => {
      const p = products.find((x) => x.id === productId)!;
      checkStock(gatesOf(catalog.find((c) => c.id === p.catalogItemId)), lot.safety);
      return addLots(p, lot, splits);
    },
    giveFromStock: async (g: { productId: string; quantity: number; recipient?: string; personId?: string | null; approvedBy?: string | null }) => {
      const p = products.find((x) => x.id === g.productId)!;
      if (!g.approvedBy) throw "Every gift needs a head of household's approval.";
      if (!g.personId && !g.recipient?.trim()) throw 'Who received it? Choose a contact or type a name.';
      let left = g.quantity;
      for (const l of p.lots) {
        const q = Math.min(left, l.onHand);
        l.onHand -= q;
        left -= q;
      }
      return `Gave ${g.quantity} each of ${p.name} to ${g.recipient || 'a contact'}.`;
    },
    setAsideForRepair: async (productId: string, quantity: number, whatWrong: string | null) => {
      const p = products.find((x) => x.id === productId)!;
      if (p.categoryId === 'cat1' || p.categoryId === 'cat2') throw "Food, water and medicine can't be repaired.";
      const id = nid('repair');
      (repairs[productId] ??= []).push({ id, productId, quantity, whatWrong, sinceOn: '2026-11-20', fixedOn: null, fixNotes: null });
      return id;
    },
    fixRepair: async (id: string, notes: string | null) => {
      for (const list of Object.values(repairs)) for (const r of list) if (r.id === id) Object.assign(r, { fixedOn: '2026-11-20', fixNotes: notes });
    },
    takeStock: async (productId: string, quantity: number, reason: string, _on: string, place: string | null, detail: string | null) => {
      if (!['used', 'spoiled', 'expired', 'broken', 'lost', 'stolen', 'count_correction'].includes(reason)) throw 'Choose a reason.';
      if (detail && (detail !== 'pet_food' || reason !== 'used')) throw 'A kind of use goes with Used.';
      const p = products.find((x) => x.id === productId)!;
      const here = p.lots.filter((l) => place == null || (l.locationId ?? '') === place);
      if (here.reduce((s, l) => s + l.onHand, 0) < quantity - 1e-9) throw `Not enough there.`;
      let left = quantity;
      const taken = [];
      for (const l of here) {
        const q = Math.min(left, l.onHand);
        if (q <= 0) continue;
        l.onHand -= q;
        left -= q;
        taken.push({ lotId: l.id, quantity: q });
      }
      return taken;
    },
    moveLot: async (lotId: string, locationId: string | null, quantity: number | null) => {
      for (const p of products) {
        const l = p.lots.find((x) => x.id === lotId);
        if (!l) continue;
        const q = quantity ?? l.onHand;
        const same = p.lots.find((t) => t !== l && t.locationId === locationId && t.acquiredOn === l.acquiredOn && t.expiresOn === l.expiresOn);
        if (same) {
          same.onHand += q;
          same.quantity += q;
          l.onHand -= q;
          l.quantity -= q;
          return same.id;
        }
        if (quantity === null || quantity >= l.onHand) {
          l.locationId = locationId;
          return l.id;
        }
        l.onHand -= quantity;
        l.quantity -= quantity;
        const id = nid('lot');
        p.lots.push({ ...l, id, quantity, onHand: quantity, locationId });
        return id;
      }
      throw 'That lot no longer exists.';
    },
    updateLotDates: async (lotId: string, acquiredOn: string, expiresOn: string | null) => {
      for (const p of products) {
        const l = p.lots.find((x) => x.id === lotId);
        if (l) Object.assign(l, { acquiredOn, expiresOn });
      }
    },
    usdaSearch: async (q: string) => (q.toLowerCase().includes('bean') ? [USDA_BEANS] : []),
    usdaFood: async (id: number) => ({ ...USDA_BEANS, fdcId: id, portions: [{ label: '1 cup', grams: 240 }] }),
    seedGuide: async (key: string) => (key === 'usda-scaling-card' ? ['g-usda-scaling', 'How USDA figures are scaled to your serving'] as [string, string] : null),
    previewNutrition: async (a: Record<string, unknown>) => nutritionOf(a),
    productNutrition: async (id: string) => nutritionOf(products.find((p) => p.id === id)?.attributes ?? {}),
    locations: async () => rowsOfLocations(),
    createLocation: async (parentId: string | null, name: string, kind: string) => {
      const id = nid('loc');
      const parent = locations.find((l) => l.id === parentId);
      locations.push({ id, parentId, name, kind, forHunker: parent ? parent.forHunker : kind !== 'vehicle', forBugout: parent ? parent.forBugout : kind === 'vehicle' });
      return id;
    },
    setLocationUse: async (id: string, hunker: boolean, bugout: boolean) => {
      if (!hunker && !bugout) throw 'Tick at least one: hunkering down, bugging out, or both.';
      Object.assign(locations.find((l) => l.id === id)!, { forHunker: hunker, forBugout: bugout });
    },
    linksFor: async (t: EntityType, id: string) => linksFor(t, id),
    addLink: async (fromType: EntityType, fromId: string, linkType: string, toType: EntityType, toId: string) => {
      const id = nid('link');
      links.push({ id, fromType, fromId, linkType, toType, toId });
      return id;
    },
    removeLink: async (id: string) => {
      links.splice(links.findIndex((l) => l.id === id), 1);
    },
    household: async () => {
      return people.filter((p) => !p.deleted).map((p) => {
        const age = p.ageYears as number | null;
        const stage = age == null ? ['unknown', 'Life stage unknown (no date of birth)'] : age < 14 ? ['child', 'Child'] : age < 18 ? ['transitional', 'Transitional adult'] : age < 21 ? ['adult', 'Adult'] : age < 26 ? ['maturity', 'Maturity'] : ['unique', 'Unique person'];
        return { ...p, lifeStage: stage[0], lifeStageLabel: stage[1], supremeHead: supremeId() === p.id };
      });
    },
    // Batch A: headship, the household calling order, death records (simplified).
    supremeHead: async () => {
      const id = supremeId();
      const p = people.find((x) => x.id === id);
      return p ? { id: p.id, name: p.name, reason: 'husband' } : null;
    },
    householdOrder: async () => houseOrder(),
    saveHouseholdOrder: async (ids: string[]) => {
      houseSaved = [...ids];
      return houseOrder();
    },
    /** Tests: set a household member's age. */
    setAge: (id: string, years: number) => void (people.find((p) => p.id === id)!.ageYears = years),
    setStaysWith: async (person: string, adults: string[]) => {
      if (adults.length) staysChosen[person] = [...adults];
      else delete staysChosen[person];
      return houseOrder();
    },
    personHoldings: async (id: string) => leftOf(id),
    recordDeath: async (id: string, diedOn: string, note: string | null) => {
      const p = people.find((x) => x.id === id && !x.deleted);
      if (!p) throw 'That person is no longer listed.';
      const d = new Date(), now = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      if (diedOn > now) throw "The date of death can't be in the future.";
      const left = leftOf(id);
      p.deleted = true;
      memorials.push({ personId: id, name: p.name, household: true, diedOn, note, lastRoles: left.map((l) => l.what), associated: [] });
      return left;
    },
    leftOpen: async (id: string) => leftOf(id),
    takeOver: async (kind: string, refId: string, personId: string) => {
      handed[refId] = personId;
    },
    memorials: async () => [...memorials],
    undoDeath: async (id: string) => {
      memorials.splice(memorials.findIndex((m) => m.personId === id), 1);
      people.find((x) => x.id === id)!.deleted = false;
    },
    savePerson: async (id: string | null, p: PersonInput) => {
      if (!p.name.trim()) throw 'Each person needs a name.';
      let pid = id;
      if (id) Object.assign(people.find((x) => x.id === id)!, p);
      else {
        pid = nid('person');
        people.push({ ...p, id: pid, ageYears: 22, weightUpdatedOn: null, tier: 'Family', livingSince: null, missingSince: null, lifeStage: '', lifeStageLabel: '', supremeHead: false });
      }
      // Hobbies only (audit P2): nothing typed on the profile touches the Skills list.
      return pid!;
    },
    householdRelations: async () =>
      relations
        .filter((r) => !people.find((p) => p.id === r.personId)?.deleted && !people.find((p) => p.id === r.otherId)?.deleted)
        .map((r) => ({ ...r, other: people.find((p) => p.id === r.otherId)!.name, label: LABEL[r.role] })),
    setRelation: async (personId: string, otherId: string, role: string | null, memberKind: string | null, adopted: boolean) => {
      for (let i = relations.length - 1; i >= 0; i--) {
        const r = relations[i];
        if ((r.personId === personId && r.otherId === otherId) || (r.personId === otherId && r.otherId === personId)) relations.splice(i, 1);
      }
      if (!role) return;
      const sex = people.find((p) => p.id === otherId)?.sex ?? null;
      const by = (m: string, f: string, n: string) => (sex === 'male' ? m : sex === 'female' ? f : n);
      const inv: Record<string, string> = {
        husband: by('husband', 'wife', 'spouse'), wife: by('husband', 'wife', 'spouse'), spouse: by('husband', 'wife', 'spouse'),
        father: by('son', 'daughter', 'child'), mother: by('son', 'daughter', 'child'), parent: by('son', 'daughter', 'child'),
        son: by('father', 'mother', 'parent'), daughter: by('father', 'mother', 'parent'), child: by('father', 'mother', 'parent'),
        grandparent: 'grandchild', grandchild: 'grandparent', household_member: 'hosts', hosts: 'household_member',
      };
      relations.push({ personId, otherId, role, memberKind, adopted }, { personId: otherId, otherId: personId, role: inv[role] ?? role, memberKind, adopted });
    },
    removePerson: async (id: string) => {
      people.find((p) => p.id === id)!.deleted = true;
    },
    ...plan,
    ...knowledgeFake({
      catalog: () => catalog,
      people: () => people.filter((p) => !p.deleted),
      productCatalog: (id) => {
        const p = products.find((x) => x.id === id);
        return p ? { catalogItemId: p.catalogItemId ?? null, name: p.name } : null;
      },
      personSkills: () => plan.personSkills(),
      savePersonSkill: (x) => plan.savePersonSkill(x),
    }),
    ...rhythm8,
    ...reportsFake(() => rhythm8.honestyReport()),
    ...people8,
    ...testrunFake(),
    ...riskFake(() => people as never),
    ...em,
    ...complexityFake(() => people.filter((p) => !p.deleted), () => products, em._plans),
    ...bugoutFake(() => people.filter((p) => !p.deleted), () => products),
    ...shopMedFake(
      () => products as never,
      () => people.filter((p) => !p.deleted),
      (id, quantity, expiresOn) => addLots(products.find((x) => x.id === id)!, { quantity, acquiredOn: '2026-11-24', expiresOn } as LotInput, []),
    ),
    ...careersFake(
      () => [
        ...people.filter((p) => !p.deleted).map((p) => ({ id: p.id, name: p.name, household: true, birthDate: p.birthDate ?? null, organization: false })),
        ...people8._all().map((c) => ({ id: c.id, name: c.name, household: false, birthDate: null, organization: c.contactKind === 'organization' })),
      ],
      () => plan.personSkills(),
    ),
    ...community,
    ...tableFake(() => community._peers(), () => people.filter((p) => !p.deleted && p.headOfHousehold).map((p) => p.id)),
    // Library › Skills and roles: the real ladders and step logic are tested in Rust (careers/pages.rs).
    rolePages: async () => [
      {
        key: 'water', name: 'Water steward', what: 'Stored water, filters, rain barrels and the well: enough, and clean.', families: ['Water'], minAge: 6, physical: 'normal',
        settings: ['Inconvenience', 'Disruption', 'Grid-down'], goals: ['Store two weeks of water for everyone'], tasks: ['Monthly: check stored water'],
        steps: [
          { level: 1, levelName: 'Novice', title: 'Water helper', expected: 'Fills, labels and rotates stored water.', skills: [{ name: 'Water storage and rotation', holders: ['Mary'] }], reachedBy: ['Mary'] },
          { level: 2, levelName: 'Practiced', title: 'Water keeper', expected: 'Keeps two weeks stored.', skills: [{ name: 'Building water filters', holders: [] }], reachedBy: [] },
          { level: 3, levelName: 'Proficient', title: 'Water steward', expected: 'Finds and treats wild water.', skills: [{ name: 'Finding and assessing wild water', holders: [] }], reachedBy: [] },
          { level: 4, levelName: 'Can teach', title: 'Water master', expected: 'Teaches purification.', skills: [{ name: 'Gray-water reuse', holders: [] }], reachedBy: [] },
        ],
        takenBy: [{ name: 'Mary', step: 'Water helper', next: 'Water keeper' }],
        reading: [{ id: 'g-water', title: 'Make water safe in an emergency', kind: 'guide' }],
      },
    ],
    ...radioFake(),
    ...mealsFake(),
    // reduceStock: the stoves fake takes fuel used up on a burner, and hands everything else to reduceStockBase.
    ...stovesFake(reduceStockBase),
    ...stewardFake(() => people.filter((p) => !p.deleted && p.headOfHousehold).map((p) => p.id)),
    ...waterFake((id) => rowsOfLocations().find((l) => l.id === id)?.path ?? null),
    // Settings › Currency (2026-12-01): a few of the 25, enough to drive the screens.
    ...(() => {
      let household = 'USD';
      const list = [
        { code: 'USD', name: 'US dollar', symbol: '$', digits: 2, usedIn: 'United States' },
        { code: 'CAD', name: 'Canadian dollar', symbol: '$', digits: 2, usedIn: 'Canada' },
        { code: 'MXN', name: 'Mexican peso', symbol: '$', digits: 2, usedIn: 'Mexico' },
        { code: 'EUR', name: 'Euro', symbol: '€', digits: 2, usedIn: 'Guadeloupe, Martinique, Saint Pierre and Miquelon' },
      ];
      return {
        currencies: async () => ({ household, list }),
        setCurrency: async (code: string) => {
          if (!list.some((c) => c.code === code)) throw `Unknown currency "${code}". Choose one from the list.`;
          household = code;
        },
      };
    })(),
    personNeeds: async (): Promise<Needs> => ({
      energy: { kcal: 2275, low: 2034, high: 2516, basis: 'NASEM 2023, Dietary Reference Intakes for Energy, Table 5-16 (women 19+)', notes: [], missing: [] },
      macros: { proteinG: 50.4, carbsPct: [45, 65], fatPct: [20, 35], proteinPct: [10, 35], carbsG: [256, 370], fatG: [51, 88], basis: 'IOM 2002/2005' },
      micros: { lifeStage: 'Females 19–30 years', basis: 'DRI', needs: [{ key: 'iron_mg', name: 'Iron', amount: 18, unit: 'mg', kind: 'RDA', note: null }] },
    }),
  };
}
