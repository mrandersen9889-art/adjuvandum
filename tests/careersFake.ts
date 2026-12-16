/**
 * Careers in memory (2026-11-23): a small slice of the O*NET search and of
 * the role book, enough to test the screens. The real matching is checked in
 * src-tauri (careers/tests.rs).
 */
import type { Bring, Career, CareerHit, CareerInput, PersonSkill, RoleBook, RoleFit, SurvivalRole } from '../src/lib/api';

const RUNGS = [
  { n: 1, key: 'inconvenience', name: 'Inconvenience', what: 'Hours to days.' },
  { n: 2, key: 'disruption', name: 'Disruption', what: 'Days to weeks.' },
  { n: 3, key: 'grid_down', name: 'Grid-down', what: 'Months.' },
  { n: 4, key: 'displacement', name: 'Displacement', what: 'Bugged out.' },
  { n: 5, key: 'collapse', name: 'Collapse', what: 'No return.' },
  { n: 6, key: 'starting_over', name: 'Starting over', what: 'Rebuilding.' },
];
const ROLES: SurvivalRole[] = [
  { key: 'medic', name: 'Medic', what: 'First aid and the sick room. Historically the infirmarian.', riasec: 'SI', families: ['First Aid and Medicine'], rungs: [1, 2, 3, 4, 5, 6], physical: 'light', minAge: 14, goals: ['Earn or renew a first aid and CPR certificate'], tasks: [{ name: 'Monthly: check the first-aid kits and expiry dates', everyDays: 30, kind: 'maintenance' }] },
  { key: 'water', name: 'Water steward', what: 'Water, filters, barrels.', riasec: 'RI', families: ['Water'], rungs: [1, 2, 3, 4, 5, 6], physical: 'normal', minAge: 6, goals: ['Store two weeks of water for everyone'], tasks: [{ name: 'Monthly: rotate stored water and check the filters', everyDays: 30, kind: 'maintenance' }] },
  { key: 'runner', name: 'Runner and helper', what: 'Fetches and carries.', riasec: 'RS', families: ['Games, Sport and Fitness'], rungs: [1, 2, 3, 4, 5, 6], physical: 'light', minAge: 6, goals: ['Learn the route to each meeting point on foot'], tasks: [{ name: 'Daily in an emergency: fetch water and carry messages', everyDays: 1, kind: 'routine' }] },
];
const OCC: CareerHit[] = [
  { code: '29-1141.00', title: 'Registered Nurses', matched: null, interests: 'SIC' },
  { code: '47-2111.00', title: 'Electricians', matched: null, interests: 'RCI' },
];

export function careersFake(
  everyone: () => { id: string; name: string; household: boolean; birthDate: string | null; organization: boolean }[],
  personSkills: () => Promise<PersonSkill[]>,
) {
  let n = 0;
  const careers: Career[] = [];
  const taken: Record<string, string[]> = {};
  const work: Record<string, { status: string | null; pick: string | null }> = {};
  const ageOf = (b: string | null) => (b ? Math.floor((Date.parse('2026-11-23') - Date.parse(b)) / (365.25 * 86_400_000)) : null);
  const book: RoleBook = {
    status: 'draft, needs review', rungs: RUNGS, roles: ROLES,
    workStatus: [['employed', 'Employed'], ['student', 'Student'], ['retired', 'Retired']],
    interests: [['R', 'Realistic: hands-on'], ['I', 'Investigative: ideas'], ['A', 'Artistic: making'], ['S', 'Social: helping'], ['E', 'Enterprising: leading'], ['C', 'Conventional: order']],
    attribution: 'O*NET 30.3 Database (CC BY 4.0).',
  };
  return {
    careerSearch: async (q: string): Promise<CareerHit[]> => {
      const s = q.trim().toLowerCase();
      if (s.length < 2) return [];
      if ('rn'.startsWith(s)) return [{ ...OCC[0], matched: 'RN' }];
      return OCC.filter((o) => o.title.toLowerCase().includes(s));
    },
    roleBook: async () => structuredClone(book),
    saveCareer: async (id: string | null, c: CareerInput) => {
      if (!c.title.trim()) throw 'Name the career or the work.';
      const who = everyone();
      const emp = c.kind === 'current' && c.employerId ? who.find((p) => p.id === c.employerId) : undefined;
      if (c.employerId && c.kind === 'current' && !emp?.organization) throw 'The employer must be an organization in Relationships.';
      const row: Career = { id: id ?? `car-${++n}`, personId: c.personId, kind: c.kind, code: c.code ?? null, title: c.title.trim(), employerId: emp?.id ?? null, employer: emp?.name ?? null, interests: OCC.find((o) => o.code === c.code)?.interests ?? '' };
      const i = careers.findIndex((x) => x.id === row.id);
      if (i >= 0) careers[i] = row;
      else careers.push(row);
      return row.id;
    },
    deleteCareer: async (id: string) => void careers.splice(careers.findIndex((c) => c.id === id), 1),
    setWork: async (personId: string, status: string | null, pick: string | null) => {
      if (pick && pick.length > 3) throw 'Choose up to three interest types.';
      work[personId] = { status, pick };
    },
    takeRole: async (personId: string, role: string, on: boolean) => {
      const p = everyone().find((x) => x.id === personId);
      if (!p?.household) throw 'Roles are taken up by household members.';
      const t = (taken[personId] ??= []);
      if (on && !t.includes(role)) t.push(role);
      if (!on) taken[personId] = t.filter((r) => r !== role);
    },
    whatTheyBring: async (personId: string): Promise<Bring> => {
      const p = everyone().find((x) => x.id === personId)!;
      const age = ageOf(p.birthDate);
      const stage = age == null || age >= 14 ? 'full' : age >= 6 ? 'helper' : age >= 4 ? 'chores' : 'none';
      const mine = careers.filter((c) => c.personId === personId);
      const nurse = mine.some((c) => c.code === '29-1141.00');
      const t = taken[personId] ?? [];
      const roles: RoleFit[] =
        stage === 'full' || stage === 'helper'
          ? ROLES.filter((r) => stage === 'full' || r.minAge <= 6).map((r) => ({
              key: r.key, name: r.name, what: r.what, score: r.key === 'medic' && nurse ? 0.8 : 0.1,
              why: r.key === 'medic' && nurse ? ['From Registered Nurses: patient, nurse, health'] : [],
              taken: t.includes(r.key), rungs: r.rungs, families: r.families, goals: r.goals, tasks: r.tasks,
            }))
          : [];
      roles.sort((a, b) => Number(b.taken) - Number(a.taken) || b.score - a.score);
      const skills = await personSkills();
      const held = skills.filter((s) => s.personId === personId);
      const specialties = held.filter((s) => s.level >= 3).map((s) => {
        const others = skills.filter((o) => o.personId !== personId && o.skill === s.skill && o.level >= 2).map((o) => o.person ?? '');
        return { skill: s.skill, level: s.level, others, want: 1, measure: `share:${s.skill}|${personId}` };
      });
      return {
        personId, name: p.name, member: p.household, age, stage, careers: mine.map((c) => ({ ...c })),
        workStatus: work[personId]?.status ?? null, interestPick: work[personId]?.pick ?? null,
        interests: work[personId]?.pick || (nurse ? 'SIC' : ''), interestsFrom: work[personId]?.pick ? 'pick' : nurse ? 'careers' : '', ability: null,
        roles, byRung: RUNGS.map((g) => [g.n, roles.filter((r) => r.taken || r.score >= 0.3).filter((r) => r.rungs.includes(g.n)).map((r) => r.key)]),
        skills: nurse && !held.some((s) => s.skill === 'Wound care') ? [{ name: 'Wound care', family: 'First Aid and Medicine', role: 'Medic' }] : [],
        chores: stage === 'chores' ? ['Set and clear the table', 'Water the garden with a small can'] : [],
        specialties, shareWant: 1,
      };
    },
  };
}
