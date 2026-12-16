/**
 * Tutorial explainers (author, 2026-12-05): every fold-up section on every screen says why it exists.
 * The sections are read from the source: each `<section class="card">` with its h2 heading (the same
 * sections the shell folds; see src/lib/sections.ts). A new section fails here until it has a note in
 * src/lib/sectionNotes.ts under the Tutorial stop of the screen that shows it, and a note whose section
 * is gone fails too.
 */
import { describe, it, expect } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, basename } from 'node:path';
import { SECTION_NOTES, type StopId } from '../src/lib/sectionNotes';
import { LESSONS } from '../src/lib/tutorial';

/** Which Tutorial stops show each file's sections. A new file with sections must be added here. */
const FILE_STOPS: Record<string, StopId[]> = {
  'Dashboard.svelte': ['dashboard'], 'DigestCard.svelte': ['dashboard'], 'MattersCard.svelte': ['dashboard'],
  'Household.svelte': ['household'], 'TakeOver.svelte': ['household'], 'RiskWeigh.svelte': ['household'], 'UndesignatedRoles.svelte': ['household'], 'SafetyLines.svelte': ['inventory'], 'Risk.svelte': ['risk'],
  'Medicines.svelte': ['medicines'],
  'Relationships.svelte': ['relationships'], 'ContactView.svelte': ['relationships'],
  'Community.svelte': ['community'], 'CommunityStart.svelte': ['community'], 'ExchangeRecords.svelte': ['community'],
  'VillageRequests.svelte': ['community'], 'VisitPrep.svelte': ['community'], 'PeerCard.svelte': ['community', 'fellowship'],
  'Fellowship.svelte': ['fellowship'], 'VillageGuide.svelte': ['villageguide'],
  'Inventory.svelte': ['inventory'], 'EntryForm.svelte': ['inventory'], 'JustReceived.svelte': ['inventory'], 'Locations.svelte': ['locations'], 'LocationsScreen.svelte': ['locations'],
  'LongevityCard.svelte': ['inventory'], 'VendorCard.svelte': ['inventory'], 'WaterPage.svelte': ['inventory'], 'MealsPage.svelte': ['inventory'],
  'StovesPage.svelte': ['fuel'], 'RadioPage.svelte': ['inventory'], 'RadioGuide.svelte': ['inventory'],
  'ShoppingTrip.svelte': ['shopping'],
  'Bugout.svelte': ['kits', 'bugout'], 'Vehicles.svelte': ['kits'], 'GrabList.svelte': ['bugout'],
  'Readiness.svelte': ['readiness'], 'DependsOn.svelte': ['readiness'],
  'TestRun.svelte': ['testrun'], 'EvacTest.svelte': ['bugouttest'], 'Network.svelte': ['network'],
  'Reports.svelte': ['reports'], 'StewardPanel.svelte': ['reports'],
  'Plans.svelte': ['plans'], 'TriggersCard.svelte': ['plans'], 'Tasks.svelte': ['tasks'],
  'Skills.svelte': ['skills'], 'SkillLibrary.svelte': ['skills'], 'Goals.svelte': ['goals'], 'Giving.svelte': ['giving'],
  'Library.svelte': ['library'], 'Calculator.svelte': ['calculator'], 'BooksCard.svelte': ['library'], 'RolePages.svelte': ['library'],
  'Settings.svelte': ['settings'], 'BackupCard.svelte': ['settings'], 'HouseholdNameCard.svelte': ['settings'], 'MoveSendCard.svelte': ['settings'], 'CurrencyCard.svelte': ['settings'], 'DataUpdatesCard.svelte': ['settings'],
  'WhereCard.svelte': ['settings'], 'ThresholdsCard.svelte': ['settings'], 'TableFirearms.svelte': ['settings'], 'MotionSoundCard.svelte': ['settings'],
  'About.svelte': ['about'], 'MenuMap.svelte': ['menumap'], 'Tutorial.svelte': ['tutorial'],
};

function svelteFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? svelteFiles(p) : p.endsWith('.svelte') ? [p] : [];
  });
}

/** Each fold-up section's heading in a file, as written in the source (tags removed). */
function headings(src: string): string[] {
  const re = /<section[^>]*class="card[^"]*"[^>]*>\s*(?:<div[^>]*>\s*)?<h2[^>]*>([\s\S]*?)<\/h2>/g;
  return [...src.matchAll(re)].map((m) => m[1].replace(/<[^>]+>/g, '').replace(/\s+/g, ' ').trim());
}

const found = svelteFiles('src/lib').map((f) => ({ file: basename(f), titles: headings(readFileSync(f, 'utf8')) })).filter((x) => x.titles.length);

describe('Tutorial explainers for fold-up sections', () => {
  it('every section on every screen says why it exists', () => {
    const missing: string[] = [];
    for (const { file, titles } of found) {
      const stops = FILE_STOPS[file];
      expect(stops, `${file} has sections: add it to FILE_STOPS`).toBeTruthy();
      const notes = stops.flatMap((s) => SECTION_NOTES[s] ?? []);
      for (const t of titles) {
        const ok = t.includes('{') ? notes.some((n) => n.of === file) : notes.some((n) => n.title === t);
        if (!ok) missing.push(`${file}: ${t}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it('every note belongs to a real stop and a section that still exists', () => {
    const stale: string[] = [];
    for (const [stop, notes] of Object.entries(SECTION_NOTES) as [StopId, NonNullable<(typeof SECTION_NOTES)[StopId]>][]) {
      expect(LESSONS[stop], stop).toBeTruthy();
      const files = found.filter((x) => FILE_STOPS[x.file]?.includes(stop));
      for (const n of notes) {
        expect(n.why.length, n.title).toBeGreaterThan(20);
        const ok = n.of ? files.some((x) => x.file === n.of) : files.some((x) => x.titles.includes(n.title));
        if (!ok) stale.push(`${stop}: ${n.title}`);
      }
    }
    expect(stale).toEqual([]);
  });
});

describe('Sections that are not always there', () => {
  // Found by reading each section's {#if} in the source: these show only when the household's data calls for them.
  const CONDITIONAL: [StopId, string][] = [
    ['household', 'In memory'], ['household', 'What a person left'], ['dashboard', 'Trap alerts'], ['community', 'Set up this household'],
    ['fellowship', 'No one in your fellowship yet'], ['inventory', 'Nothing here yet'], ['inventory', 'Just received'], ['inventory', 'Where to buy it'],
    ['inventory', '2. Burner: cook it, if it is cooked'], ['inventory', '3. The meal: what it gives, and who ate it'], ['testrun', 'The result of a run'], ['testrun', 'The plan for this scenario'], ['testrun', 'SWOT for this scenario'],
    ['testrun', 'After-action review'], ['reports', 'Count'], ['reports', 'Settle what is still open'], ['reports', 'Close the period'],
    ['giving', 'Waiting for approval'], ['settings', 'Firearms at the Table'],
  ];
  it('say when they show, in words that finish "Shows only when ..."', () => {
    for (const [stop, title] of CONDITIONAL) {
      const n = SECTION_NOTES[stop]?.find((x) => x.title === title);
      expect(n?.onlyWhen, `: ${title}`).toMatch(/^[a-z].*\.$/);
    }
  });
});

describe('Tutorial page', () => {
  it('shows each stop’s section explainers under its lesson', async () => {
    const { render, screen, within } = await import('@testing-library/svelte');
    const { default: Tutorial } = await import('../src/lib/screens/Tutorial.svelte');
    render(Tutorial, { target: document.body.appendChild(document.createElement('main')) });
    const inventory = screen.getByRole('heading', { name: /^Inventory$/, level: 3 }).closest('li')!;
    const why = within(inventory).getByText(/Why each section here is there \(\d+\)/);
    expect(why.closest('details')!.textContent).toMatch(/1. Food: build a plate from stock.*portion by portion/);
    // A section that is not always there says when it shows (author, 2026-12-05).
    expect(why.closest('details')!.textContent).toMatch(/Just received \(not always shown\).*Shows only when goods received at the Table are waiting to be put away\./s);
    const household = screen.getByRole('heading', { name: /^Household$/, level: 3 }).closest('li')!;
    expect(household.textContent).toMatch(/In memory \(not always shown\).*Shows only when a household member is marked as having died\./s);
  });
});
