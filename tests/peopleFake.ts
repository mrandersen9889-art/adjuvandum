/**
 * Phase 5 in memory: outside contacts with relationships, skills, resources,
 * availability by scenario and a help log, plus search across everyone. The
 * real rules are checked in src-tauri (people/tests.rs); this lets the
 * Relationships screen be tested.
 */
import type {
  AvailabilityRow, Contact, ContactInput, HelpInput, MapNode, PeopleOptions, Person, PersonMatch, PersonSkill, PersonSkillInput, Rating, ResourceInput, SocialMap, Trust,
} from '../src/lib/api';

const LEVELS = ['Novice', 'Practiced', 'Proficient', 'Can teach'];

export function peopleFake(
  household: () => Person[],
  plan: { personSkills: () => Promise<PersonSkill[]>; savePersonSkill: (x: PersonSkillInput) => Promise<string>; deletePersonSkill: (id: string) => Promise<void> },
) {
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const options: PeopleOptions = {
    circles: [
      { key: 'c2', label: 'Extended family' }, { key: 'c7', label: 'Close friends' }, { key: 'c6', label: 'Friends' }, { key: 'c3', label: 'Neighbors' }, { key: 'c4', label: 'Parish, town and civic' },
    ],
    roles: [
      { key: 'uncle', label: 'Uncle', family: true }, { key: 'aunt', label: 'Aunt', family: true },
      { key: 'friend', label: 'Friend', family: false }, { key: 'neighbor', label: 'Neighbor', family: false }, { key: 'priest', label: 'Priest/Pastor', family: false },
    ],
    scenarios: [
      { id: 'winter_storm', name: 'Winter storm or blizzard', availabilityHint: 'Roads may be impassable.' },
      { id: 'pandemic', name: 'Pandemic', availabilityHint: 'A nurse or doctor may be on hospital duty.' },
    ],
    needs: [{ key: 'water', label: 'Water' }, { key: 'heat', label: 'Heat' }, { key: 'medicine', label: 'Medicine' }],
    trust: [{ key: 'yes', label: 'Yes, they would show up' }, { key: 'likely', label: 'Likely' }, { key: 'unsure', label: 'Unsure' }, { key: 'no', label: 'No, not in a crisis' }],
    orgKinds: [{ key: 'parish', label: 'Parish or church' }, { key: 'emergency_services', label: 'Emergency services (fire, police, EMS, emergency management)' }],
  };
  // Groups and knows-links (Phase 8).
  const groups: { id: string; name: string; notes: string | null; members: string[] }[] = [];
  const knows: [string, string][] = [];
  const nameOf = (id: string) => find(id)?.name ?? household().find((p) => p.id === id)?.name ?? '';
  const stale = new Set<string>();
  const contacts: (Contact & { deleted?: boolean })[] = [];
  const metThrough: Record<string, string> = {};
  const positions: Record<string, [number, number]> = {};
  const tierHistory: Record<string, { circleId: string; fromOn: string }[]> = {};
  const died: Record<string, string> = {};
  const avail: { personId: string; scenario: string; rating: Rating; reason: string | null }[] = [];
  const LABEL: Record<string, string> = { uncle: 'Uncle', aunt: 'Aunt', friend: 'Friend', neighbor: 'Neighbor', priest: 'Priest/Pastor' };

  const live = () => contacts.filter((c) => !c.deleted);
  const find = (id: string) => live().find((c) => c.id === id);
  const isContact = (id: string) => !!find(id);
  const sync = (c: Contact) => {
    c.availability = avail.filter((a) => a.personId === c.id).map(({ scenario, rating, reason }) => ({ scenario, rating, reason }));
    c.groups = groups.filter((g) => g.members.includes(c.id)).map((g) => ({ id: g.id, name: g.name }));
    c.knows = knows.filter((k) => k.includes(c.id)).map((k) => (k[0] === c.id ? k[1] : k[0])).map((id) => ({ id, name: nameOf(id) }));
    return structuredClone(c);
  };

  const self = {
    peopleOptions: async () => options,
    /** Contacts for the emergency fake's calling tiers (not an api call). */
    outsideForCalling: () => live().map((c) => ({ id: c.id, name: c.name, circle: c.circle, trust: c.trust })),
    contactGroups: async () => groups.map((g) => ({ id: g.id, name: g.name, notes: g.notes, members: g.members.map((id) => ({ id, name: nameOf(id) })) })),
    saveContactGroup: async (id: string | null, name: string, notes: string | null = null) => {
      if (!name.trim()) throw 'A group needs a name.';
      if (groups.some((g) => g.id !== id && g.name.toLowerCase() === name.trim().toLowerCase())) throw `There is already a group called "${name.trim()}".`;
      if (id) return void Object.assign(groups.find((g) => g.id === id)!, { name: name.trim(), notes }), id;
      const g = { id: nid('grp'), name: name.trim(), notes, members: [] as string[] };
      groups.push(g);
      return g.id;
    },
    deleteContactGroup: async (id: string) => void groups.splice(groups.findIndex((g) => g.id === id), 1),
    setGroupMember: async (groupId: string, personId: string, on: boolean) => {
      const g = groups.find((x) => x.id === groupId)!;
      g.members = g.members.filter((m) => m !== personId);
      if (on) g.members.push(personId);
    },
    setKnows: async (a: string, b: string, on: boolean) => {
      if (a === b) throw 'Choose two different people.';
      const i = knows.findIndex((k) => k.includes(a) && k.includes(b));
      if (i >= 0) knows.splice(i, 1);
      if (on) knows.push([a, b]);
    },
    contacts: async () => live().map(sync),
    personDetail: async (id: string): Promise<Contact> => {
      const c = find(id);
      if (c) return sync(c);
      const p = household().find((x) => x.id === id)!;
      return { ...blank(p.id, p.name, 'household', 'Household'), household: true };
    },
    saveContact: async (id: string | null, x: ContactInput) => {
      const prev = id ? find(id) : undefined;
      if (!x.name.trim()) throw 'Each person needs a name.';
      const circle = options.circles.find((c) => c.key === x.circleId)!.label;
      const est = x.distanceMiles != null ? { walk: Math.round((x.distanceMiles * 60) / 2.4), drive: Math.max(1, Math.round(x.distanceMiles * 2)) } : null;
      const fields = {
        name: x.name.trim(), circleId: x.circleId, circle, sex: x.sex ?? null, trade: x.trade || null, address: x.address || null, phone: x.phone || null,
        radio: x.radio || null, meetingPoint: x.meetingPoint || null, distanceMiles: x.distanceMiles ?? null, walkMinutes: x.walkMinutes ?? null,
        driveMinutes: x.driveMinutes ?? null, walkEstimate: x.walkMinutes == null ? est?.walk ?? null : null, driveEstimate: x.driveMinutes == null ? est?.drive ?? null : null,
        mayNeed: x.mayNeed || null, notes: x.notes || null, consent: x.consent, consentOn: x.consent ? (prev?.consentOn ?? '2026-11-19') : null, stays: prev?.stays ?? [],
        trust: x.trust ?? null, trustLabel: options.trust.find((t) => t.key === x.trust)?.label ?? 'Not rated', contactKind: x.contactKind ?? 'person',
        orgKind: x.contactKind === 'organization' ? (x.orgKind ?? null) : null,
        orgLabel: x.contactKind === 'organization' && x.orgKind ? (options.orgKinds.find((o) => o.key === x.orgKind)?.label ?? 'Organization') : null,
      };
      if (id) {
        Object.assign(find(id)!, fields);
        return id;
      }
      const c: Contact = { ...blank(nid('ct'), fields.name, fields.circleId, circle), ...fields };
      contacts.push(c);
      return c.id;
    },
    removeContact: async (id: string) => void (find(id)!.deleted = true),
    // Trust as counted (people/trust.rs): ids in `stale` count as unsure until reconfirmed.
    trustState: async (id: string) => {
      const c = find(id)!;
      const st = stale.has(id);
      return { stored: c.trust, effective: st ? 'unsure' : c.trust, stale: st, confirmedOn: st ? '2025-10-01' : '2026-11-18', lastHelp: null,
        note: st ? 'Not confirmed or tested since 2025-10-01: counts as unsure until you reconfirm with them.' : null };
    },
    reconfirmTrust: async (id: string) => void stale.delete(id),
    setContactRelation: async (contactId: string, memberId: string | null, role: string | null) => {
      const c = find(contactId)!;
      if (role && memberId === null && options.roles.find((r) => r.key === role)?.family) throw 'A family relationship belongs to one person: choose who.';
      const members = memberId ? household().filter((p) => p.id === memberId) : household();
      c.relations = c.relations.filter((r) => !members.some((m) => m.id === r.memberId));
      if (role) for (const m of members) c.relations.push({ memberId: m.id, member: m.name, role, label: LABEL[role] ?? role });
    },
    saveResource: async (_id: string | null, r: ResourceInput) => {
      if (!r.name.trim()) throw 'Name the tool or resource (truck, generator, well...).';
      const id = nid('res');
      find(r.personId)!.resources.push({ id, name: r.name.trim(), serves: r.serves, notes: r.notes ?? null });
      return id;
    },
    deleteResource: async (id: string) => {
      for (const c of contacts) c.resources = c.resources.filter((r) => r.id !== id);
    },
    setAvailability: async (personId: string, scenario: string, rating: Rating | null, reason: string | null) => {
      const i = avail.findIndex((a) => a.personId === personId && a.scenario === scenario);
      if (i >= 0) avail.splice(i, 1);
      if (rating) avail.push({ personId, scenario, rating, reason: reason || null });
    },
    availability: async (scenario: string): Promise<AvailabilityRow[]> =>
      [...household().map((p) => ({ id: p.id, name: p.name, circle: 'Household', household: true })), ...live().map((c) => ({ id: c.id, name: c.name, circle: c.circle, household: false }))].map((p) => {
        const own = avail.find((a) => a.personId === p.id && a.scenario === scenario);
        const def = avail.find((a) => a.personId === p.id && a.scenario === 'default');
        const pick = own ?? def;
        const rating = pick?.rating ?? 'not rated';
        return { personId: p.id, name: p.name, circle: p.circle, household: p.household, rating, reason: pick?.reason ?? null, fromDefault: !own && !!def, counted: rating === 'yes' || rating === 'likely' };
      }),
    logHelp: async (h: HelpInput) => {
      if (!h.what.trim()) throw 'Say what the help was.';
      const id = nid('help');
      find(h.personId)!.help.unshift({ id, direction: h.direction, onDate: h.onDate, what: h.what.trim(), hours: h.hours ?? null, notes: null });
      return id;
    },
    deleteHelp: async (id: string) => {
      for (const c of contacts) c.help = c.help.filter((h) => h.id !== id);
    },
    peopleSearch: async (query: string): Promise<PersonMatch[]> => {
      const q = query.trim().toLowerCase();
      const out: PersonMatch[] = [];
      const add = (personId: string, name: string, circle: string, household: boolean, why: string, level: number) => {
        const m = out.find((x) => x.personId === personId);
        if (m) {
          m.why.push(why);
          m.level = Math.max(m.level, level);
        } else out.push({ personId, name, circle, household, why: [why], level });
      };
      for (const s of await plan.personSkills()) if (s.skill.toLowerCase().includes(q)) add(s.personId, s.person, 'Household', true, `Skill: ${s.skill} (${s.levelName})`, s.level);
      for (const c of live()) {
        if (c.name.toLowerCase().includes(q)) add(c.id, c.name, c.circle, false, 'Name', 0);
        for (const s of c.skills) if (s.skill.toLowerCase().includes(q)) add(c.id, c.name, c.circle, false, `Skill: ${s.skill} (${s.levelName})`, s.level);
        for (const r of c.resources) if (r.name.toLowerCase().includes(q) || r.serves.includes(q)) add(c.id, c.name, c.circle, false, `Has: ${r.name}`, 0);
      }
      return out.sort((a, b) => b.level - a.level || a.name.localeCompare(b.name));
    },
    // Contacts keep their skills here; household skills go to the planning fake.
    savePersonSkill: async (x: PersonSkillInput) => {
      if (!isContact(x.personId)) return plan.savePersonSkill(x);
      if (!x.skill.trim()) throw 'Name the skill.';
      const c = find(x.personId)!;
      const id = nid('cps');
      c.skills = c.skills.filter((s) => s.skill !== x.skill);
      c.skills.push({ id, skill: x.skill, level: x.level, levelName: LEVELS[x.level - 1] });
      return id;
    },
    deletePersonSkill: async (id: string) => {
      const c = contacts.find((x) => x.skills.some((s) => s.id === id));
      if (c) c.skills = c.skills.filter((s) => s.id !== id);
      else await plan.deletePersonSkill(id);
    },
    // Batch A: a lighter entry, in the outer tier, linked to whoever knows them.
    quickContact: async (q: { name: string; trade?: string | null; skills?: string[]; metThrough?: string | null; contactKind?: string | null }) => {
      const id = await self.saveContact(null, { name: q.name, circleId: 'c4', trade: q.trade ?? null, consent: false, contactKind: (q.contactKind ?? 'person') as never } as ContactInput);
      for (const sk of q.skills ?? []) await self.savePersonSkill({ personId: id, skill: sk, level: 2 } as PersonSkillInput);
      if (q.metThrough) await self.setKnows(id, q.metThrough, true);
      if (q.metThrough) metThrough[id] = q.metThrough;
      return id;
    },
    // The Social Map (2026-11-23).
    socialMap: async (): Promise<SocialMap> => {
      const order = ['hh', 'c2', 'c7', 'c6', 'c3', 'c4'];
      const names = ['Household', 'Extended family', 'Close friends', 'Friends', 'Neighbors', 'Parish, town and civic'];
      const node = (id: string, name: string, kind: MapNode['kind'], circleId: string, trust: Trust | null, help: number): MapNode => ({
        id, name, kind, circleId, circle: names[order.indexOf(circleId)], rank: order.indexOf(circleId), trust,
        trustLabel: trust ? options.trust.find((t) => t.key === trust)!.label : 'Not rated', strength: help === 0 ? 0 : help < 3 ? 1 : 2, exchanges: help,
        indirect: !!metThrough[id], metThrough: metThrough[id] ?? null, x: positions[id]?.[0] ?? null, y: positions[id]?.[1] ?? null,
        history: tierHistory[id] ?? [{ circleId, fromOn: '2026-11-01' }],
        diedOn: died[id] ?? null,
      });
      const nodes = [
        ...household().map((p) => node(p.id, p.name, 'member', 'hh', null, 0)),
        ...contacts.filter((c) => !c.deleted || died[c.id]).map((c) => node(c.id, c.name, c.contactKind as MapNode['kind'], c.circleId, c.trust, c.help.length)),
      ];
      return {
        rings: order.map((circleId, rank) => ({ circleId, name: names[rank], rank })),
        zones: [
          { key: 'micro', name: 'Microsystem', caption: 'the home and the people of daily life', fromRank: 0, toRank: 2 },
          { key: 'meso', name: 'Mesosystem', caption: 'where the settings meet: friends and neighbors', fromRank: 3, toRank: 4 },
          { key: 'exo', name: 'Exosystem', caption: 'settings that shape the home from outside', fromRank: 5, toRank: 5 },
          { key: 'macro', name: 'Macrosystem', caption: 'culture, law and economy', fromRank: 6, toRank: 6 },
        ],
        nodes,
        links: [
          ...contacts.flatMap((c) => c.relations.map((r) => ({ a: c.id, b: r.memberId, kind: 'relation' as const, label: r.label }))),
          ...knows.map(([a, b]) => ({ a, b, kind: metThrough[a] === b || metThrough[b] === a ? 'through' as const : 'knows' as const, label: null })),
        ],
        since: nodes.flatMap((x) => x.history.map((h) => h.fromOn)).sort()[0] ?? null,
      };
    },
    setMapPosition: async (id: string, x: number, y: number) => void (positions[id] = [x, y]),
    tidySocialMap: async () => void Object.keys(positions).forEach((k) => delete positions[k]),
    /** Tests: a person's tier history, and where they were placed. */
    setTierHistory: (id: string, spans: { circleId: string; fromOn: string }[]) => void (tierHistory[id] = spans),
    mapPositions: () => ({ ...positions }),
    /** Every contact still listed (for other fakes). */
    _all: () => live(),
    /** Tests: make a contact's rating stale (counts as unsure until reconfirmed). */
    markStale: (id: string) => void stale.add(id),
    /** Tests: record a contact's death (they leave the lists but stay on the map until that day). */
    markDied: (id: string, on: string) => {
      died[id] = on;
      find(id)!.deleted = true;
    },
  };
  return self;
}

function blank(id: string, name: string, circleId: string, circle: string): Contact {
  return {
    id, name, circleId, circle, household: false, sex: null, trade: null, address: null, phone: null, radio: null, meetingPoint: null, distanceMiles: null,
    walkMinutes: null, driveMinutes: null, walkEstimate: null, driveEstimate: null, mayNeed: null, notes: null, consent: false, consentOn: null, stays: [],
    relations: [], skills: [], resources: [], availability: [], help: [],
    trust: null, trustLabel: 'Not rated', contactKind: 'person', orgKind: null, orgLabel: null, groups: [], knows: [],
  };
}
