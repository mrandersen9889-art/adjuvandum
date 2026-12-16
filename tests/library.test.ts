/**
 * Phase 4 on screen. "Done when": a herb page shows both evidence tiers and
 * its links; a fungus find cannot be saved until the checklist is complete.
 * (The backend's own checks are in src-tauri/src/knowledge/tests.rs.)
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import App from '../src/App.svelte';
import { useBackend, backend, expectNoA11yViolations, expectAllControlsFocusable } from './helpers';
import { go, resetNav } from '../src/lib/stores/nav.svelte';

vi.mock('../src/lib/api', async (orig) => (await import('./helpers')).mockApiModule(orig));
// jsdom has no print dialog; the real one is checked by hand in the app.
vi.mock('../src/lib/print', () => ({ printHtml: vi.fn(async () => {}) }));

beforeEach(() => {
  resetNav();
  useBackend('unlocked');
});

async function openLibrary() {
  const u = userEvent.setup();
  render(App);
  await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
  flushSync(() => go('library'));
  await screen.findByRole('heading', { name: 'Library', level: 1 });
  await screen.findByRole('heading', { name: 'Guides and cards' });
  return u;
}

describe('Library', () => {
  it('a herb page shows both evidence tiers, safety, and household conflicts', async () => {
    await backend.current.api.savePerson(null, { name: 'Kaia', allergies: 'Ragweed' } as never);
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Herbs and fungi' }));
    await u.click(await screen.findByRole('button', { name: 'Calendula' }));
    const t1 = await screen.findByRole('region', { name: 'Tier 1: clinical evidence' });
    const t2 = screen.getByRole('region', { name: 'Tier 2: traditional and field use' });
    expect(within(t1).getByText('Good: effective for burns (Natural Medicines)')).toBeTruthy();
    expect(within(t1).queryByText(/Traditional use/)).toBeNull();
    expect(within(t2).getByText(/Traditional use: minor skin inflammation/)).toBeTruthy();
    expect(within(t2).getByText(/Alton/)).toBeTruthy();
    expect(screen.getByText(/Kaia: allergy/)).toBeTruthy();
    expect(screen.getByRole('navigation', { name: 'Breadcrumb' }).textContent).toMatch(/Library.*Calendula/);
    await expectNoA11yViolations('herb page');
    expectAllControlsFocusable();
  });

  it('a photo opens larger when clicked, and closes back to where it was', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Herbs and fungi' }));
    await u.click(await screen.findByRole('button', { name: 'Calendula' }));
    const thumb = await screen.findByRole('button', { name: 'Enlarge photo: Calendula in flower' });
    await u.click(thumb);
    const big = await screen.findByRole('dialog', { name: 'Calendula in flower' });
    expect(within(big).getByRole('img', { name: 'Calendula in flower' })).toBeTruthy();
    expect(within(big).getByText(/never proof/i)).toBeTruthy();
    await u.click(within(big).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(thumb);
    // A click on the darkened page around the photo closes it too.
    await u.click(thumb);
    const again = await screen.findByRole('dialog', { name: 'Calendula in flower' });
    await u.click(again);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('look-alikes appear side by side and open their own page', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Herbs and fungi' }));
    await u.click(await screen.findByRole('button', { name: 'Morel' }));
    const side = await screen.findByRole('region', { name: 'Look-alikes, side by side' });
    expect(within(side).getByText('Dangerous')).toBeTruthy();
    await u.click(within(side).getByRole('button', { name: 'Open False morels' }));
    await screen.findByRole('heading', { name: /False morels/, level: 2 });
    expect(screen.getByText('Dangerous: know it on sight')).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: 'Morel', level: 2 });
  });

  it('a fungus find cannot be saved until the checklist is complete', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Finds' }));
    await u.click(await screen.findByRole('button', { name: 'Log a find' }));
    await u.selectOptions(await screen.findByLabelText('What it was identified as'), 'Morel');
    const checklist = await screen.findByRole('group', { name: /Mushroom identification checklist/ });

    await u.click(screen.getByRole('button', { name: 'Save find' }));
    expect((await backend.current.api.finds()).length).toBe(0);
    expect(screen.getAllByText(/mushroom identification checklist/i).length).toBeGreaterThan(1);

    // Every step but one: still refused.
    const boxes = within(checklist).getAllByRole('checkbox');
    for (const b of boxes.slice(0, 3)) await u.click(b);
    await u.type(screen.getByLabelText('Spore print color you saw'), 'cream');
    await u.click(screen.getByRole('checkbox', { name: 'I have read the look-alike warning' }));
    await u.click(screen.getByRole('button', { name: 'Save find' }));
    expect((await backend.current.api.finds()).length).toBe(0);

    await u.click(boxes[3]);
    await u.click(screen.getByRole('button', { name: 'Save find' }));
    await screen.findByRole('heading', { name: 'Finds' });
    expect((await backend.current.api.finds())[0].name).toBe('Morel');
  });

  it('an unidentified or dangerous find can only be a sighting', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Finds' }));
    await u.click(await screen.findByRole('button', { name: 'Log a find' }));
    await screen.findByLabelText('What it was identified as');
    expect((screen.getByRole('radio', { name: 'Harvested' }) as HTMLInputElement).disabled).toBe(true);
    await u.selectOptions(screen.getByLabelText('What it was identified as'), 'False morels');
    await screen.findByText('Dangerous', { exact: false, selector: 'h3' });
    expect((screen.getByRole('radio', { name: 'Harvested' }) as HTMLInputElement).disabled).toBe(true);
    await expectNoA11yViolations('find form');
    // And the backend refuses a harvested one even if the screen is skipped.
    await expect(backend.current.api.saveFind({ catalogItemId: null, kind: 'plant', foundOn: '2026-11-18', harvested: true, safety: { lookAlikeSeen: true, notForaged: true, mushroom: { sporePrint: false, sporePrintColor: '', baseCup: false, crossSection: false, habitat: false } } })).rejects.toMatch(/sighting/);
  });

  it('search opens a guide; a guide shows its source, steps and practice checklist', async () => {
    const u = await openLibrary();
    await u.type(screen.getByLabelText(/Search guides, herbs/), 'bleach');
    const results = await screen.findByRole('list', { name: 'Search results' });
    await u.click(within(results).getByRole('button', { name: /Make water safe/ }));
    await screen.findByRole('heading', { name: 'Make water safe in an emergency', level: 2 });
    expect(screen.getByText(/Source: CDC/)).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Practice checklist' })).toBeTruthy();
    await expectNoA11yViolations('guide page');
  });

  it('a carrot-family plant from the household garden can be harvested; a wild one cannot', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Finds' }));
    await u.click(await screen.findByRole('button', { name: 'Log a find' }));
    await u.selectOptions(await screen.findByLabelText('What it was identified as'), 'Fennel seed');
    const garden = await screen.findByRole('checkbox', { name: /from our own garden/ });
    const harvested = () => screen.getByRole('radio', { name: 'Harvested' }) as HTMLInputElement;
    expect(harvested().disabled).toBe(true);
    await u.click(garden);
    expect(harvested().disabled).toBe(false);
    await u.click(harvested());
    await u.click(screen.getByRole('checkbox', { name: 'I have read the look-alike warning' }));
    await u.click(screen.getByRole('button', { name: 'Save find' }));
    await screen.findByText('Harvested (garden)');
    // Untick the garden box and a harvest is refused again.
    expect(await backend.current.api.saveFind({ catalogItemId: 'ci-fennel', kind: 'plant', foundOn: '2026-11-18', harvested: true, safety: { lookAlikeSeen: true, notForaged: false, mushroom: { sporePrint: false, sporePrintColor: '', baseCup: false, crossSection: false, habitat: false } } }).catch((e) => String(e))).toMatch(/never foraged/);
  });

  it('a guide lists who in the household knows its skill, without adding a link', async () => {
    const api = backend.current.api;
    const jacob = await api.savePerson(null, { name: 'Jacob' } as never);
    await api.savePersonSkill({ personId: jacob, skill: 'Water purification', level: 4 });
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Make water safe in an emergency' }));
    const who = await screen.findByRole('region', { name: 'Who knows Water purification' });
    expect(within(who).getByText(/Jacob: Can teach/)).toBeTruthy();
  });

  it('a household note is saved, opened and printed as a quick card', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Add a note, recipe, guide or document' }));
    await u.selectOptions(await screen.findByLabelText('What is it?'), 'quick_card');
    await u.type(screen.getByLabelText('Title'), 'Shutoff valves');
    await u.type(screen.getByLabelText('Text'), 'Water: basement, north wall.');
    await expectNoA11yViolations('guide editor');
    await u.click(screen.getByRole('button', { name: 'Save' }));
    await screen.findByRole('heading', { name: 'Shutoff valves', level: 2 });
    await u.click(screen.getByRole('button', { name: 'Print this card' }));
    const k = (backend.current.api as unknown as { __knowledge: () => { exports: { only: string[] | null }[]; printed: (string[] | null)[] } }).__knowledge();
    // Print goes straight to the print dialog: no file is saved.
    await vi.waitFor(() => expect(k.printed).toHaveLength(1));
    expect(k.printed[0]).toHaveLength(1);
    expect(k.exports).toHaveLength(0);
    await u.click(screen.getByRole('button', { name: 'Save as a file' }));
    await vi.waitFor(() => expect(k.exports).toHaveLength(1));
  });

  it('practice is signed off only by someone at Can teach, and moves the learner up', async () => {
    const api = backend.current.api;
    const jacob = await api.savePerson(null, { name: 'Jacob' } as never);
    const kate = await api.savePerson(null, { name: 'Kaia' } as never);
    await api.savePersonSkill({ personId: jacob, skill: 'Water purification', level: 4 });
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Practice' }));
    await u.selectOptions(await screen.findByLabelText('Who practiced'), 'Kaia');
    await u.selectOptions(screen.getByLabelText('Guide (optional)'), 'Make water safe in an emergency');
    const steps = await screen.findByRole('group', { name: /Practice checklist/ });
    for (const b of within(steps).getAllByRole('checkbox')) await u.click(b);
    await u.click(screen.getByRole('button', { name: 'Log practice' }));
    const signBtn = await screen.findByRole('button', { name: /Sign off: Kaia/ });
    const log = signBtn.closest('li')!;
    await u.selectOptions(within(log).getByLabelText('Signed off by'), 'Jacob');
    await u.click(signBtn);
    await screen.findByText(/Signed off by Jacob/);
    expect(screen.getByText(/Novice → Practiced/)).toBeTruthy();
    const skills = await api.personSkills();
    expect(skills.find((s) => s.personId === kate && s.skill === 'Water purification')?.level).toBe(2);
    await expectNoA11yViolations('practice');
  });

  it('the binder is saved for printing and remembers when', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Binder' }));
    expect(await screen.findByText('Not printed yet.')).toBeTruthy();
    expect(screen.getByText(/not encrypted/)).toBeTruthy();
    await u.click(screen.getByRole('button', { name: 'Print the binder' }));
    await screen.findByText(/Last saved for printing 2026-11-18/);
  });
});

describe('Manuals', () => {
  it('a work kept for this household only says so until its date', async () => {
    useBackend('unlocked');
    const { default: GuideView } = await import('../src/lib/components/GuideView.svelte');
    render(GuideView, { props: { id: 'm-qa', open: () => {}, onpractice: () => {}, ondeleted: () => {} } as never });
    expect(await screen.findByText(/For this household only until \d{4}-01-01: do not share copies of it before then\./)).toBeTruthy();
    expect(screen.queryByText(/free to share/)).toBeNull();
  });


  it('are grouped on shelves by subject, with skill coverage and gaps', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    // Branch first, with its definition; an empty branch (Sacred Theology here) is not shown.
    expect(await screen.findByRole('heading', { name: 'V. Productive Knowledge', level: 3 })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'I. Sacred Theology' })).toBeNull();
    expect(screen.getByText(/Knowledge for making: the arts whose end is a work outside the maker/)).toBeTruthy();
    await u.click(screen.getByText('Agriculture'));
    expect(screen.getByRole('heading', { name: 'Orchards and grafting', level: 4 })).toBeTruthy();
    expect(await screen.findByRole('button', { name: /Tree Crops/ })).toBeTruthy();
    expect(screen.getByText(/Still missing: Textiles and Sewing/)).toBeTruthy();
    await expectNoA11yViolations('manuals by shelf');
  });

  /** Author, 2026-12-07: the Ordinis crosswalk; the library by Maslow level and trade, as Doce Me reads it. */
  it('can be ordered by need: Maslow level, then trade', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    await u.click(await screen.findByRole('button', { name: 'By need (Maslow level and trade)' }));
    expect(screen.getByRole('heading', { name: '1. Physiological', level: 3 })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: '2. Safety' })).toBeNull();
    expect(screen.queryByRole('heading', { name: 'V. Productive Knowledge' })).toBeNull();
    const lvl = screen.getByRole('heading', { name: '1. Physiological', level: 3 }).closest('section')!;
    await u.click(within(lvl).getByText('Water'));
    expect(within(lvl).getByRole('button', { name: 'Make water safe in an emergency' })).toBeTruthy();
    await expectNoA11yViolations('manuals by need');
    await u.click(screen.getByRole('button', { name: 'By branch of knowledge' }));
    expect(await screen.findByRole('heading', { name: 'V. Productive Knowledge', level: 3 })).toBeTruthy();
  });

  it('list a book on a second shelf as "shelved in", without moving it', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    await u.click(await screen.findByText('Agriculture'));
    expect(screen.getByRole('heading', { name: 'Also useful (shelved elsewhere)', level: 4 })).toBeTruthy();
    expect(screen.getByText(/(shelved in The Quadrivium › Geometry)/)).toBeTruthy();
    // Still on its own shelf too: two buttons, one book.
    expect(screen.getAllByRole('button', { name: "Euclid's Elements", hidden: true })).toHaveLength(2);
    await u.click(screen.getAllByRole('button', { name: "Euclid's Elements" })[0]);
    expect(await screen.findByRole('heading', { name: "Euclid's Elements" })).toBeTruthy();
    await expectNoA11yViolations('a cross-listed book');
  });

  it('keep the seven liberal arts on one shelf, the Trivium and Quadrivium in order', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    const arts = await screen.findByRole('region', { name: 'II. The Arts of Learning' });
    const subjects = within(arts).getAllByText(/^(Introduction to the liberal arts|The Trivium|The Quadrivium)$/).map((s) => s.textContent);
    expect(subjects).toEqual(['Introduction to the liberal arts', 'The Trivium', 'The Quadrivium']);
    await u.click(within(arts).getByText('The Trivium'));
    await u.click(within(arts).getByText('The Quadrivium'));
    expect(within(arts).getAllByRole('heading', { level: 4 }).map((h) => h.textContent)).toEqual(['Grammar', 'Geometry']);
    expect(within(arts).getByRole('button', { name: 'The Seven Liberal Arts (Abelson)', hidden: true })).toBeTruthy();
    await expectNoA11yViolations('the seven liberal arts shelf');
  });

  it('show an old method\'s evidence note, with its sources, on the manual', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    await u.click(await screen.findByText('Agriculture'));
    await u.click(screen.getByRole('button', { name: /The Soil: Its Nature/ }));
    const ev = await screen.findByRole('region', { name: 'Evidence: what modern research says' });
    expect(within(ev).getByText('Supported.')).toBeTruthy();
    expect(within(ev).getByText(/On-farm composting methods/)).toBeTruthy();
    expect(screen.getByText(/Shelf: Productive Knowledge › Agriculture › Soil and compost/)).toBeTruthy();
    await expectNoA11yViolations('an evidence note');
  });
});

describe('Search, filtered', () => {
  it('narrows results by kind, and manuals by branch of knowledge', async () => {
    const u = await openLibrary();
    await u.type(screen.getByRole('searchbox', { name: /Search guides/ }), 'soil');
    const results = () => screen.queryAllByRole('list', { name: 'Search results' }).flatMap((l) => within(l).queryAllByRole('button').map((b) => b.textContent ?? ''));
    await screen.findByRole('list', { name: 'Search results' });
    const filters = screen.getByRole('group', { name: 'Filter by' });
    await u.click(within(filters).getByRole('button', { name: 'Filter by Manuals' }));
    expect(within(filters).getByRole('button', { name: 'Filter by Manuals' }).getAttribute('aria-pressed')).toBe('true');
    await u.selectOptions(await screen.findByRole('combobox', { name: 'Branch of knowledge' }), 'Productive Knowledge');
    await screen.findByText(/The Soil: Its Nature/);
    await u.selectOptions(screen.getByRole('combobox', { name: 'Branch of knowledge' }), 'Sacred Theology');
    await screen.findByText('Nothing found.');
    expect(results()).toEqual([]);
    await u.click(within(filters).getByRole('button', { name: 'Filter by Herbs and fungi' }));
    expect(screen.queryByRole('combobox', { name: 'Branch of knowledge' })).toBeNull();
    await expectNoA11yViolations('the search filter');
  });
});

describe('Hobbies on the profile; skills on the Skills screen (audit P2)', () => {
  it('the profile keeps hobbies only, and its yellow Skills link opens Skills with the person chosen', async () => {
    const api = backend.current.api;
    const jacob = await api.savePerson(null, { name: 'Jacob', skillsHobbies: 'Carpentry, Knitting' } as never);
    await api.savePersonSkill({ personId: jacob, skill: 'First aid', level: 3 } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('household'));
    const card = (await screen.findByRole('heading', { name: 'Jacob', level: 2 })).closest('section')!;
    expect(card.textContent).toMatch(/Hobbies:\s*Carpentry\s*Knitting/);
    // Typing a skill name as a hobby leaves the Skills list alone.
    expect((await api.personSkills()).map((s) => s.skill)).toEqual(['First aid']);
    await u.click(await within(card).findByRole('button', { name: 'Skills: 1 for Jacob on the Skills screen. Open it.' }));
    await screen.findByRole('heading', { name: 'Skills', level: 1 });
    await vi.waitFor(() => expect((document.getElementById('sk-person') as HTMLSelectElement).selectedOptions[0]?.textContent).toBe('Jacob'));
    await expectNoA11yViolations('skills from the profile');
  });
});

describe("The Library's books (2026-12-03)", () => {
  it('shows what is here by download, adds books from a folder, and copies them to a stick', async () => {
    const u = await openLibrary();
    await u.click(screen.getByRole('button', { name: 'Manuals' }));
    const card = await screen.findByRole('region', { name: 'Books on this computer' });
    expect(await within(card).findByText(/2 of the Library's 4 books/)).toBeTruthy();
    const packs = within(card).getByRole('list', { name: 'The six downloads' });
    expect(within(packs).getByText('All here')).toBeTruthy();
    expect(within(packs).getByText('0 of 2')).toBeTruthy();
    expect(within(card).getByRole('heading', { name: 'How to add the books' })).toBeTruthy();
    expect(within(card).getAllByRole('listitem').some((li) => /Select Folder/.test(li.textContent ?? ''))).toBe(true);

    backend.current.api.chooseFolder = async () => 'E:/Downloads';
    await u.click(within(card).getByRole('button', { name: "Add the Library's books" }));
    expect(await within(card).findByText(/Added 1 book\./)).toBeTruthy();
    expect(within(card).getByText(/A Latin Grammar\. Download that part again/)).toBeTruthy();
    expect(await within(card).findByText(/3 of the Library's 4 books/)).toBeTruthy();

    backend.current.api.chooseFolder = async () => 'F:/';
    await u.click(within(card).getByRole('button', { name: 'Copy the books to a stick' }));
    expect(await within(card).findByText(/Copied 3 books into F:\/Adjuvandum Library/)).toBeTruthy();
    await expectNoA11yViolations('books on this computer');
    expectAllControlsFocusable();
  });
});

describe('The books beside the installer (author, 2026-12-04)', () => {
  it('after unlock, a notice opens the Library, where one press adds them from that folder', async () => {
    useBackend('unlocked');
    let waiting: string | null = 'E:/Downloads';
    backend.current.api.booksWaiting = async () => waiting;
    backend.current.api.booksWaitingClear = async () => void (waiting = null);
    const u = userEvent.setup();
    render(App);
    const notice = await screen.findByRole('region', { name: "The Library's books are waiting" });
    expect(notice.textContent).toMatch(/beside the installer, in E:\/Downloads/);
    await expectNoA11yViolations('books waiting notice');
    await u.click(within(notice).getByRole('button', { name: 'Open the Library to add them' }));
    expect(screen.queryByRole('region', { name: "The Library's books are waiting" })).toBeNull();
    const box = await screen.findByRole('region', { name: 'Books beside the installer' });
    expect(box.textContent).toMatch(/E:\/Downloads/);
    // Added from that folder: the backend forgets the note (here, by hand in the fake).
    backend.current.api.chooseFolder = async () => { throw new Error('no folder dialog: the folder is known'); };
    await u.click(within(box).getByRole('button', { name: 'Add the books from there' }));
    const card = screen.getByRole('region', { name: 'Books on this computer' });
    expect(await within(card).findByText(/Added 1 book\./)).toBeTruthy();
    await u.click(within(screen.getByRole('region', { name: 'Books beside the installer' })).getByRole('button', { name: "Don't ask again" }));
    expect(screen.queryByRole('region', { name: 'Books beside the installer' })).toBeNull();
    expect(waiting).toBeNull();
  });
});

/** Audit L2 and A3 (author, 2026-12-11). */
describe('Skills that nobody holds well, and where the assessment screens sit', () => {
  it('a Novice-only skill points to practice and to a goal', async () => {
    const api = backend.current.api;
    const jacob = await api.savePerson(null, { name: 'Jacob' } as never);
    await api.savePersonSkill({ personId: jacob, skill: 'Canning', level: 1 } as never);
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('skills'));
    await u.click(await screen.findByRole('button', { name: 'Make learning Canning a goal' }));
    expect(await screen.findByText(/^Goal made: Learn Canning to Practiced/, { selector: 'p.success' })).toBeTruthy();
    expect((await api.goals()).some((g: { title: string }) => g.title === 'Learn Canning to Practiced')).toBe(true);
    await u.click(screen.getByRole('button', { name: 'Practice Canning in the Library' }));
    await screen.findByRole('heading', { name: 'Library', level: 1 });
    await vi.waitFor(() => expect(screen.getByRole('button', { name: 'Practice' }).getAttribute('aria-pressed')).toBe('true'));
  });

  it('each assessment screen says where it sits', async () => {
    const u = userEvent.setup();
    render(App);
    await screen.findByRole('heading', { name: 'Dashboard', level: 1 });
    flushSync(() => go('risk'));
    const where = await screen.findByRole('navigation', { name: 'Where this sits' });
    expect(where.textContent?.replace(/\s+/g, ' ')).toMatch(/You are here: 3 Risk: what matters most/);
    await u.click(within(where).getByRole('button', { name: 'Readiness' }));
    expect(await screen.findByRole('heading', { name: 'Readiness', level: 1 })).toBeTruthy();
    await expectNoA11yViolations('where this sits');
  });
});
