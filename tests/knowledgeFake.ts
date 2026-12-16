/**
 * Phase 4 in memory: guides, herb pages built from the fake catalog's
 * columns the way the backend builds them, finds and stock that apply the
 * same safety gates as src-tauri/src/knowledge/safety.rs, practice logs with
 * sign-offs, and the binder. The real rules are tested in Rust
 * (knowledge/tests.rs); these fakes let the screens be tested.
 */
import type {
  CatalogEntry, FindInput, FindRow, Gates, Guide, GuideInput, GuideRow, HerbPage, LibraryHit, Person, PersonSkill, PersonSkillInput,
  PracticeInput, PracticeRow, SafetyAck,
} from '../src/lib/api';

const FAMILY_GUIDES: Record<string, string[]> = { Water: ['g-water'], 'Fire, Heat and Light': ['g-co'], 'Gardening and Seed': ['m-tree-crops'] };
const FAMILY_WORDS: Record<string, string[]> = { Water: ['water'], 'Fire, Heat and Light': ['stove', 'heat', 'carbon'], 'Gardening and Seed': ['garden', 'tree', 'orchard'] };

export function gatesOf(c: CatalogEntry | undefined): Gates | null {
  if (!c) return null;
  const x = c.extra ?? {};
  const look = x['Look-alike warning'];
  const own = [c.name, c.what ?? '', c.tags ?? '', x['Group'] ?? ''].join(' ').toLowerCase();
  const g: Gates = {
    name: c.name,
    lookAlike: look && !/^none/i.test(look) ? look : null,
    fungus: !!x['Spore print (fungi)'],
    carrotFamily: /carrot family|carrot-family|apiaceae/.test(own),
    dangerous: /never/i.test(x['Group'] ?? '') || /^(DANGEROUS|DEADLY)/i.test(x['Combined clinical rating'] ?? ''),
    sporePrint: x['Spore print (fungi)'] ?? null,
  };
  return g.lookAlike || g.fungus || g.carrotFamily || g.dangerous ? g : null;
}

const complete = (a: SafetyAck | null | undefined) => {
  const m = a?.mushroom;
  return !!m && m.sporePrint && m.baseCup && m.crossSection && m.habitat && !!m.sporePrintColor?.trim();
};

/** Throws like the backend's check_stock. */
export function checkStock(g: Gates | null, a: SafetyAck | null | undefined) {
  if (!g) return;
  const out: string[] = [];
  if (g.dangerous) out.push(`${g.name} is kept for identification only and can't be stocked.`);
  if (g.lookAlike && !a?.lookAlikeSeen) out.push('Read the look-alike warning and confirm you have seen it.');
  if (g.fungus && !complete(a)) out.push('Complete every step of the mushroom identification checklist, including the spore print color.');
  if (g.carrotFamily && !a?.notForaged) out.push('Carrot-family plants can be logged only as bought or garden-grown, never foraged.');
  if (out.length) throw out.join(' ');
}

type Deps = {
  catalog: () => CatalogEntry[];
  people: () => Person[];
  productCatalog: (productId: string) => { catalogItemId: string | null; name: string } | null;
  personSkills: () => Promise<PersonSkill[]>;
  savePersonSkill: (s: PersonSkillInput) => Promise<string>;
};

export function knowledgeFake(d: Deps) {
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const books = { have: new Set(['a', 'b']), listener: null as ((p: [number, number, string]) => void) | null };
  const guides: (Guide & { deleted?: boolean })[] = [
    ...([['m-euclid', 'Euclid\x27s Elements', 'The Quadrivium › Geometry'], ['m-abelson', 'The Seven Liberal Arts (Abelson)', 'Introduction to the liberal arts'], ['m-latin', 'New Latin Grammar', 'The Trivium › Grammar']] as const).map(
      ([id, title, part]): Guide => ({
        id, kind: 'manual', kindLabel: 'Manual', title, summary: null, skillName: null, origin: 'seed', source: 'archive.org', hasFile: true, modifiedAt: '2026-11-24T00:00:00Z',
        topic: `The Arts of Learning › ${part}`, commercialOk: true, body: null, steps: [], practiceChecklist: [], sourceUrl: null,
        license: 'Public domain in the U.S.', resourcePath: `${id}.pdf`, fileName: null, fileMime: null, fileSize: null, links: [], people: [],
      }),
    ),
    {
      id: 'm-tree-crops', kind: 'manual', kindLabel: 'Manual', title: 'Tree Crops: A Permanent Agriculture (J. Russell Smith, 1929)', summary: 'Nut and fruit trees.',
      skillName: 'Permaculture design', origin: 'seed', source: 'J. Russell Smith', hasFile: true, modifiedAt: '2026-11-18T00:00:00Z',
      topic: 'Productive Knowledge › Agriculture › Orchards and grafting', commercialOk: true, body: null, steps: [], practiceChecklist: [], sourceUrl: null,
      license: 'Public domain in the U.S.', resourcePath: 'tree-crops-1929.pdf', fileName: null, fileMime: null, fileSize: null, links: [], people: [],
    },
    {
      id: 'm-king-soil', kind: 'manual', kindLabel: 'Manual', title: 'The Soil: Its Nature, Relations, and Fundamental Principles of Management (F. H. King, 1895)', summary: 'How soil holds water, air and plant food.',
      skillName: null, origin: 'seed', source: 'Internet Archive scan', hasFile: true, modifiedAt: '2026-11-24T00:00:00Z',
      topic: 'Productive Knowledge › Agriculture › Soil and compost', commercialOk: true, body: null, steps: [], practiceChecklist: [], sourceUrl: null,
      license: 'Public domain in the U.S. (published 1895, before 1931)', resourcePath: 'king-soil-1895.pdf', fileName: null, fileMime: null, fileSize: null, links: [], people: [],
      evidence: {
        verdict: 'supported', text: 'Composting and manuring raise soil organic matter and feed soil life.',
        sources: [{ title: 'On-farm composting methods (Land and Water Discussion Paper 2, 2003)', org: 'Food and Agriculture Organization of the United Nations (FAO)', country: 'International', url: 'https://www.fao.org/4/y5104e/y5104e00.htm' }],
      },
    },
    {
      id: 'g-water', kind: 'guide', kindLabel: 'Guide', title: 'Make water safe in an emergency', summary: 'Boil, bleach, tablets or filter.', skillName: 'Water purification',
      origin: 'seed', source: 'CDC, "How to Make Water Safe in an Emergency"', hasFile: false, modifiedAt: '2026-11-18T00:00:00Z', topic: null, commercialOk: true,
      body: null, steps: ['Bring clear water to a rolling boil for 1 minute.', 'For 5%-9% bleach, 8 drops per gallon; wait 30 minutes.'],
      practiceChecklist: ['Read the bleach label', 'Treat one gallon'], sourceUrl: 'cdc.gov/water-emergency', license: null, resourcePath: null,
      fileName: null, fileMime: null, fileSize: null, links: [], people: [],
    },
    {
      id: 'g-co', kind: 'quick_card', kindLabel: 'Quick card', title: 'Carbon monoxide: never indoors', summary: 'One-page card.', skillName: 'Carbon monoxide safety',
      origin: 'seed', source: 'CDC', hasFile: false, modifiedAt: '2026-11-18T00:00:00Z', topic: null, commercialOk: true, body: 'GENERATOR: outdoors only, more than 20 feet from windows.',
      steps: [], practiceChecklist: [], sourceUrl: null, license: null, resourcePath: null, fileName: null, fileMime: null, fileSize: null, links: [], people: [],
    },
  ];
  const finds: (FindRow & { deleted?: boolean })[] = [];
  const logs: PracticeRow[] = [];
  const exports: { path: string; only: string[] | null }[] = [];
  let printedAt: string | null = null;
  const printed: (string[] | null)[] = [];
  const LEVEL = ['Novice', 'Practiced', 'Proficient', 'Can teach'];
  const row = (g: Guide): GuideRow => {
    const { body: _b, steps: _s, practiceChecklist: _p, sourceUrl: _u, license: _l, resourcePath: _r, fileName: _f, fileMime: _m, fileSize: _z, links: _k, ...r } = g;
    return r;
  };
  const herbs = () => d.catalog().filter((c) => c.subcategoryId === 'sub-herbs');
  const herbRow = (c: CatalogEntry) => ({
    id: c.id, name: c.name, group: c.extra['Group'] ?? 'Herbs', fungus: !!c.extra['Spore print (fungi)'], dangerous: !!gatesOf(c)?.dangerous, active: true,
    rating: c.extra['Combined clinical rating'] ?? null,
  });

  return {
    __knowledge: () => ({ exports, finds, logs, printed }),
    safetyGates: async (q: { catalogItemId?: string | null; productId?: string | null; name?: string | null }) => {
      let id = q.catalogItemId ?? null;
      let name = q.name ?? null;
      if (!id && q.productId) {
        const p = d.productCatalog(q.productId);
        id = p?.catalogItemId ?? null;
        name = p?.name ?? null;
      }
      const c = id ? d.catalog().find((x) => x.id === id) : herbs().find((x) => x.name.toLowerCase() === (name ?? '').trim().toLowerCase().replace(/s$/, ''));
      return gatesOf(c);
    },
    // The Library's books (2026-12-03): pack 1 here; 'E:/Downloads' holds pack 2 and one damaged book.
    booksStatus: async () => ({
      have: books.have.size,
      total: 4,
      bytesHere: books.have.size * 50_000_000,
      packs: [
        { number: 1, name: 'Sacred Theology', zip: 'Adjuvandum-Library-1-Sacred-Theology.zip', have: books.have.has('a') ? 2 : 0, total: 2 },
        { number: 2, name: 'The Arts of Learning', zip: 'Adjuvandum-Library-2-Arts-of-Learning.zip', have: books.have.has('c') ? 1 : 0, total: 2 },
      ],
    }),
    booksProgress: async () => null,
    booksWaiting: async () => null as string | null,
    booksWaitingClear: async () => {},
    onBooksProgress: async (cb: (p: [number, number, string]) => void) => {
      books.listener = cb;
      return () => (books.listener = null);
    },
    addBooks: async (folder: string) => {
      if (folder !== 'E:/Downloads') return { added: 0, already: 0, damaged: [] };
      books.listener?.([0, 1, 'Seven Liberal Arts']);
      const added = books.have.has('c') ? 0 : 1;
      books.have.add('c');
      return { added, already: 1 - added, damaged: ['A Latin Grammar'] };
    },
    copyBooks: async (folder: string) => ({ copied: books.have.size, already: 0, damaged: [], folder: folder + 'Adjuvandum Library' }),
    libraryOverview: async () => ({
      guides: guides.filter((g) => !g.deleted).map(row),
      herbs: herbs().map(herbRow),
      unmatched: [],
      photosListed: 0,
      photosInstalled: false,
      binder: { printedAt, changedSince: [], catalogChanged: false },
      coverage: [
        { family: 'Water', skills: ['Water purification'], guides: [['g-water', 'Make water safe in an emergency']] as [string, string][] },
        { family: 'Textiles and Sewing', skills: ['Sewing and mending'], guides: [] as [string, string][] },
      ],
      byNeed: [
        { tier: 1, name: 'Physiological', trades: [{ name: 'Water', books: [{ id: 'g-water', title: 'Make water safe in an emergency', home: true }] }] },
        { tier: 2, name: 'Safety', trades: [] },
        { tier: 3, name: 'Belonging', trades: [] },
        { tier: 4, name: 'Esteem', trades: [] },
        { tier: 5, name: 'Self-actualization', trades: [{ name: 'Science and Nature Study', books: [{ id: 'm-euclid', title: 'Euclid', home: true }] }] },
      ],
      branches: [
        { name: 'Sacred Theology', numeral: 'I', definition: 'Knowledge received from God\'s revelation.', basis: 'St Thomas Aquinas, Summa Theologiae I, q. 1.', subjects: [{ name: 'Holy Scripture', about: 'The Bible.', sections: [] }] },
        {
          name: 'The Arts of Learning', numeral: 'II', definition: 'The tools of all study: the seven liberal arts kept whole.', basis: 'Hugh of St Victor, Didascalicon.',
          subjects: [
            { name: 'Introduction to the liberal arts', about: 'What the seven arts are.', sections: [] },
            { name: 'The Trivium', about: 'The arts of the word.', sections: ['Grammar', 'Logic', 'Rhetoric'] },
            { name: 'The Quadrivium', about: 'The arts of number.', sections: ['Arithmetic', 'Geometry', 'Music', 'Astronomy'] },
          ],
        },
        {
          name: 'Theoretical Knowledge', numeral: 'III', definition: 'Knowledge sought for its own sake.', basis: 'Aristotle, Metaphysics VI.1.',
          subjects: [{ name: 'Natural philosophy and the sciences', about: 'Nature studied by reason.', sections: ['Method', 'Life and natural history'] }],
        },
        {
          name: 'Productive Knowledge', numeral: 'V', definition: 'Knowledge for making: the arts whose end is a work outside the maker.', basis: 'Hugh of St Victor, Didascalicon II.20–27.',
          subjects: [{ name: 'Agriculture', about: 'Working the land.', sections: ['Soil and compost', 'Orchards and grafting', 'Also useful (shelved elsewhere)'], also: [{ section: 'Also useful (shelved elsewhere)', key: 'manual-euclid', id: 'm-euclid' }] }],
        },
      ],
    }),
    librarySearch: async (q: string, group: string | null = null, branch: string | null = null): Promise<LibraryHit[]> => {
      const t = q.toLowerCase();
      const out: LibraryHit[] = [];
      for (const g of guides.filter((x) => !x.deleted)) {
        const text = [g.title, g.summary, g.body, ...g.steps].join(' ');
        if (text.toLowerCase().includes(t)) {
          const manual = g.kind === 'manual';
          out.push({ kind: 'guide', id: g.id, title: g.title, label: g.kindLabel, snippet: g.summary ?? '', dangerous: false,
            group: manual ? 'manuals' : 'guides', branch: manual ? (g.topic ?? '').split(' › ')[0] || null : null });
        }
      }
      for (const c of herbs()) {
        const text = [c.name, c.what, ...Object.values(c.extra)].join(' ');
        if (text.toLowerCase().includes(t)) {
          const g = gatesOf(c);
          out.push({ kind: 'catalog_item', id: c.id, title: c.name, label: g?.dangerous ? 'Fungus: dangerous' : 'Herb or plant', snippet: c.what ?? '', dangerous: !!g?.dangerous, group: 'herbs', branch: null });
        }
      }
      return out.filter((h) => (!group || h.group === group) && (!branch || h.branch === branch));
    },
    guide: async (id: string) => {
      // A sample work kept for this household only until a date: opened directly only, so it changes no shelf in the other tests.
      if (id === 'm-qa') return {
        id, kind: 'manual', kindLabel: 'Manual', title: 'A sample work for this household only', summary: 'A sample.',
        skillName: null, origin: 'seed', source: 'A sample source', hasFile: true, modifiedAt: '2026-12-01T00:00:00Z',
        topic: 'Sacred Theology › Moral and social teaching', commercialOk: false, householdUntil: `${new Date().getFullYear() + 1}-01-01`, body: null, steps: [], practiceChecklist: [], sourceUrl: null,
        license: 'Sample license.', resourcePath: 'sample-household-only.txt', fileName: null, fileMime: null, fileSize: null, links: [], people: [],
      } as never;
      const g = guides.find((x) => x.id === id && !x.deleted);
      if (!g) throw 'That guide no longer exists.';
      const skills = await d.personSkills();
      const people = skills
        .filter((s) => g.skillName && s.skill.toLowerCase() === g.skillName.toLowerCase())
        .sort((a, b) => b.level - a.level)
        .map((s) => ({ personId: s.personId, person: s.person, level: s.level, levelName: LEVEL[s.level - 1] }));
      return { ...g, people };
    },
    // Library recommendations: a few families, each with the fake guides that serve it.
    skillFamilies: async () => Object.keys(FAMILY_GUIDES),
    suggestFamilies: async (text: string) => Object.keys(FAMILY_GUIDES).filter((f) => FAMILY_WORDS[f].some((w) => text.toLowerCase().includes(w))),
    reads: async (families: string[]) =>
      guides.filter((g) => families.some((f) => FAMILY_GUIDES[f]?.includes(g.id))).map((g) => ({ ...row(g), families: families.filter((f) => FAMILY_GUIDES[f]?.includes(g.id)) })),
    guidesForSkill: async (skill: string) => guides.filter((g) => g.skillName?.toLowerCase() === skill.toLowerCase()).map(row),
    saveGuide: async (id: string | null, g: GuideInput) => {
      if (!g.title.trim()) throw 'Give it a title.';
      const KL: Record<string, string> = { guide: 'Guide', quick_card: 'Quick card', document: 'Document', recipe: 'Family recipe', note: 'Note' };
      const fields = {
        kind: g.kind, kindLabel: KL[g.kind], title: g.title, summary: g.summary ?? null, skillName: g.skillName ?? null, source: g.source ?? null,
        body: g.body ?? null, steps: g.steps ?? [], practiceChecklist: g.practiceChecklist ?? [], sourceUrl: g.sourceUrl ?? null,
        modifiedAt: '2026-11-18T01:00:00Z',
      };
      if (id) {
        const e = guides.find((x) => x.id === id)!;
        if (e.origin === 'seed') throw "Built-in guides can't be changed.";
        Object.assign(e, fields, g.fileName ? { fileName: g.fileName, fileMime: g.fileMime, hasFile: true, fileSize: 10 } : {});
        return id;
      }
      const nidg = nid('guide');
      guides.push({
        topic: null, commercialOk: true,
        id: nidg, origin: 'household', hasFile: !!g.fileName, license: null, resourcePath: null, fileName: g.fileName ?? null, fileMime: g.fileMime ?? null,
        fileSize: g.fileName ? 10 : null, links: [], people: [], ...fields,
      });
      return nidg;
    },
    deleteGuide: async (id: string) => {
      const g = guides.find((x) => x.id === id)!;
      if (g.origin === 'seed') throw "Built-in guides can't be removed.";
      g.deleted = true;
    },
    guideFile: async () => ({ mime: 'application/pdf', base64: 'JVBERi0=' }),
    herbPage: async (id: string): Promise<HerbPage> => {
      const c = d.catalog().find((x) => x.id === id)!;
      const x = c.extra;
      const claim = (label: string, origin: string, key: string) => (x[key] ? [{ label, origin, text: x[key] }] : []);
      const g = gatesOf(c) ?? { name: c.name, lookAlike: null, fungus: false, carrotFamily: false, dangerous: false, sporePrint: null };
      const lookAlikes = (x['Look-alikes'] ?? '').split(';').filter(Boolean).map((nm) => {
        const o = d.catalog().find((y) => y.name === nm.trim())!;
        return { id: o.id, name: o.name, dangerous: !!gatesOf(o)?.dangerous, warning: o.extra['Look-alike warning'] ?? null, photos: [] };
      });
      return {
        id, name: c.name, what: c.what, group: x['Group'] ?? null, scientific: x['Scientific'] ? [x['Scientific']] : [], family: null, active: true, gates: g,
        tier1: [...claim('Combined clinical rating', 'Combined', 'Combined clinical rating'), ...claim('U.S. evidence', 'U.S. (NIH / Natural Medicines)', 'U.S. evidence (NIH / Natural Medicines)')],
        tier2: [...claim('EU traditional use', 'EU (EMA)', 'EU traditional or established use (EMA)'), ...claim('Survival-medicine literature', 'U.S. (survival literature)', 'Survival-literature use')],
        cautions: x['Cautions and interactions'] ?? null, avoidFor: x['Avoid for'] ?? null,
        householdWarnings: d.people().filter((p) => (p.allergies ?? '').toLowerCase().includes('ragweed') && /ragweed/i.test(x['Avoid for'] ?? '')).map((p) => `${p.name}: allergy "Ragweed"`),
        facts: [], source: c.source, sourceOrigins: null, lookAlikes,
        photos: c.name === 'Calendula' ? [{ id: 'ph-cal', caption: 'Calendula in flower', credit: 'A. Grower, CC0', sourceUrl: null, household: false, part: null, takenOn: null, place: null }] : [], guides: [], links: [], finds: finds.filter((f) => f.catalogItemId === id && !f.deleted),
      };
    },
    finds: async () => finds.filter((f) => !f.deleted),
    saveFind: async (f: FindInput) => {
      const c = f.catalogItemId ? d.catalog().find((x) => x.id === f.catalogItemId) : undefined;
      const g = gatesOf(c);
      const fungus = f.kind === 'fungus' || !!g?.fungus;
      const out: string[] = [];
      if (fungus && !complete(f.safety)) out.push('Complete every step of the mushroom identification checklist, including the spore print color.');
      if (!c && f.harvested) out.push('An unidentified find can be recorded only as a sighting, never harvested.');
      if (g?.lookAlike && !f.safety.lookAlikeSeen) out.push('Read the look-alike warning and confirm you have seen it.');
      if (f.harvested && g?.carrotFamily && !f.safety.notForaged) out.push('Carrot-family plants are never foraged.');
      if (f.harvested && g?.dangerous) out.push(`${g.name} is dangerous.`);
      if (out.length) throw out.join(' ');
      const id = nid('find');
      finds.unshift({
        id, catalogItemId: f.catalogItemId, name: c?.name ?? `Unidentified ${fungus ? 'mushroom' : 'plant'}`, kind: fungus ? 'fungus' : 'plant', foundOn: f.foundOn,
        place: f.place ?? null, person: d.people().find((p) => p.id === f.personId)?.name ?? null, harvested: f.harvested, amount: f.amount ?? null,
        notes: f.notes ?? null, sporePrintColor: f.safety.mushroom.sporePrintColor, gardenGrown: f.harvested && !!g?.carrotFamily && f.safety.notForaged,
      });
      return id;
    },
    deleteFind: async (id: string) => {
      finds.find((f) => f.id === id)!.deleted = true;
    },
    photoData: async () => 'data:image/png;base64,iVBORw0KGgo=',
    addPhoto: async () => nid('photo'),
    deletePhoto: async () => {},
    practiceLogs: async () => logs,
    logPractice: async (p: PracticeInput) => {
      const skills = await d.personSkills();
      if (!skills.some((s) => s.personId === p.personId && s.skill.toLowerCase() === p.skill.toLowerCase())) {
        await d.savePersonSkill({ personId: p.personId, skill: p.skill, level: 1 });
      }
      const g = guides.find((x) => x.id === p.guideId);
      const id = nid('log');
      logs.unshift({
        id, personId: p.personId, person: d.people().find((x) => x.id === p.personId)!.name, skill: p.skill, guideId: p.guideId ?? null, guide: g?.title ?? null,
        practicedOn: p.practicedOn, minutes: p.minutes ?? null, stepsDone: p.stepsDone, checklist: g?.practiceChecklist ?? [], notes: p.notes ?? null,
        signedOffBy: null, signedOffAt: null, levelBefore: null, levelAfter: null,
      });
      return id;
    },
    signOffPractice: async (id: string, signerId: string) => {
      const r = logs.find((l) => l.id === id)!;
      if (signerId === r.personId) throw 'Someone else has to sign off your practice.';
      const skills = await d.personSkills();
      const sk = (pid: string) => skills.find((s) => s.personId === pid && s.skill.toLowerCase() === r.skill.toLowerCase());
      if ((sk(signerId)?.level ?? 0) < 4) throw `Only someone at "Can teach" in ${r.skill} can sign this off.`;
      if (r.checklist.some((c) => !r.stepsDone.includes(c))) throw 'Not every practice step is done yet.';
      const before = sk(r.personId)?.level ?? 1;
      const after = Math.min(4, before + 1);
      await d.savePersonSkill({ personId: r.personId, skill: r.skill, level: after });
      Object.assign(r, { signedOffBy: d.people().find((p) => p.id === signerId)!.name, signedOffAt: '2026-11-18', levelBefore: before, levelAfter: after });
      return after;
    },
    deletePractice: async () => {},
    binderHtml: async (only: string[] | null) => {
      printed.push(only);
      return '<!doctype html><title>Binder</title><p>§1</p>';
    },
    binderPrinted: async () => {
      printedAt = '2026-11-18T12:00:00Z';
    },
    chooseHtmlPath: async (name: string) => `C:\\Users\\test\\${name}`,
    exportBinder: async (path: string, only: string[] | null) => {
      exports.push({ path, only });
      if (!only) printedAt = '2026-11-18T12:00:00Z';
    },
  };
}
