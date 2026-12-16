/**
 * A fake of the Phase 9 Community commands for the screen tests. The sealing,
 * signatures, pairing words and expiry are tested for real in Rust
 * (src-tauri/src/community/tests.rs); this fake only mirrors their rules
 * closely enough to drive the screen: both deciders must agree, the six words
 * must match, the town is cooperation-only, and only the writer changes an entry.
 */
import type { AidInput, AidRow, CommunitySelf, CommunityView, Deciders, IncomingRequest, MyRequest, NearbyEvent, PeerView, PostRequestInput, Visit, VisitItem } from '../src/lib/api';

type Member = { id: string; name: string; headOfHousehold?: boolean; missingSince?: string | null };

export const FAKE_PEER_WORDS = 'acid acorn acre acts afar affix';

export function communityFake(members: () => Member[]) {
  let me: CommunitySelf | null = null;
  const peers: PeerView[] = [];
  const ledger: AidRow[] = [];
  const optouts = new Set<string>();
  const nearbyListeners = new Set<(e: NearbyEvent) => void>();
  let nearbyMode: string | null = null;
  const mine: MyRequest[] = [];
  const incoming: IncomingRequest[] = [];
  const LIFELINES: [string, string][] = [['food_water_shelter', 'Food, Water, Shelter'], ['health', 'Health and Medical'], ['energy', 'Energy']];
  const stick = { present: true, theirCard: false };
  const visits = new Map<string, { items: VisitItem[]; notes: string; agreedBy: string | null; agreedAt: string | null; changed: boolean }>();
  const PREVIEW: Record<string, string[]> = {
    coverage: ['Water: 12 days', 'Food: 30 days', 'For 2 people'], offers: ['Eggs, Firewood'], needs: ['Nothing short at the moment'],
    skills: ['Canning: 1 person'], employability: ['John: Electrician'], town: ['Shared only within the Fellowship'], contacts: ['None ticked yet'], ledger: ['No help recorded between us yet'],
  };
  let n = 0;
  const T = '2026-11-25';

  const deciders = (): Deciders | null => {
    const heads = members().filter((m) => m.headOfHousehold);
    if (!heads.length) return null;
    const here = heads.filter((m) => !m.missingSince);
    if (heads.length === 2 && here.length === 1) {
      const away = heads.find((m) => m.missingSince)!;
      return { people: here.map(({ id, name }) => ({ id, name })), why: `${here[0].name} decides alone: ${away.name} is missing.` };
    }
    return { people: here.map(({ id, name }) => ({ id, name })), why: here.length === 2 ? 'Both spouses agree together.' : `${here[0]?.name} decides as head of the household.` };
  };
  const check = (agreed: string[]) => {
    const d = deciders();
    if (!d) throw 'Mark a head of household on the Household screen first: the heads decide what is shared.';
    const miss = d.people.filter((p) => !agreed.includes(p.id));
    if (miss.length) throw d.people.length === 2 ? `Both ${d.people[0].name} and ${d.people[1].name} need to agree: tick both names to show you have talked it over.` : `${miss[0].name} needs to agree first.`;
  };
  const peer = (id: string) => {
    const p = peers.find((x) => x.id === id && !x.revokedOn);
    if (!p) throw 'That household is not paired, or was revoked.';
    return p;
  };
  const advice = () => ({
    trustCurrent: true, given: 0, received: 0, practiced: 0, ready: false,
    notes: ['Advised: help going both ways, about 3 times in a year (now 0 given, 0 received).', 'Practice within your own family first, and then with each family you would stand beside.'],
  });

  const fake = {
    community: async (): Promise<CommunityView> => ({
      me,
      deciders: deciders(),
      decidersProblem: deciders() ? null : 'Mark a head of household on the Household screen first: the heads decide what is shared.',
      peers: me ? peers.map((p) => ({ ...p })) : [],
      categories: [
        ['coverage', 'Days of coverage per lifeline'], ['offers', 'What we have extra (by category)'], ['needs', 'What we lack (by lifeline)'],
        ['skills', 'Skills (with names only in the fellowship)'], ['employability', "Each person's work, roles and what they can teach"],
        ['town', 'Our town (fellowship only)'], ['contacts', 'Outside contacts, ticked one by one'], ['ledger', 'The aid ledger between us'],
      ],
      aidKinds: [['gift', 'Gift'], ['loan', 'Loan (to be returned)'], ['help', 'Help or work'], ['practice', 'Practiced together']],
      optouts: [...optouts],
      courierFolder: 'Adjuvandum courier',
    }),
    communityCreate: async (name: string, group: string | null) => {
      if (!name.trim()) throw 'Give the household a name others will know it by, for example "Smith, Elm St."';
      me = { householdId: 'K7QM-2XRA-9TBC', name: name.trim(), groupName: group, fingerprint: ['maple', 'river', 'quilt', 'harbor', 'cider', 'lantern'], keySavedAt: null, createdAt: T };
      return me;
    },
    communityUpdate: async (name: string, group: string | null) => {
      me = { ...me!, name, groupName: group };
      return me;
    },
    communityCard: async () => '{"adjcard":1}',
    communitySaveCard: async () => {},
    chooseCommunitySave: async (name: string) => `E:\\${name}`,
    chooseCommunityFile: async (kind: string) => `E:\\their ${kind}`,
    chooseFolder: async () => 'E:\\',
    communityPair: async (_path: string, words: string, agreed: string[]) => {
      if (words.trim().toLowerCase().split(/[\s,]+/).join(' ') !== FAKE_PEER_WORDS) throw 'Those words do not match this card. Ask them to read their six words again; if they still differ, do not pair: the card may not be theirs.';
      check(agreed);
      const p: PeerView = {
        id: `ABCD-EFGH-${++n}`, name: 'Jones, Oak Ave.', groupName: null, fingerprint: FAKE_PEER_WORDS.split(' '), level: 'community', pairedOn: T,
        trustConfirmedOn: T, trust: 'confirmed', closeCheckedOn: null, closeDue: false, revokedOn: null, lastSentAt: null, lastReceivedAt: null,
        shares: [], contacts: [], people: [], received: null, advice: advice(),
      };
      peers.push(p);
      return p;
    },
    communitySetShares: async (id: string, categories: string[], contacts: string[], agreed: string[]) => {
      const p = peer(id);
      if (categories.includes('town') && p.level !== 'cooperation') throw 'The town is shared only within the fellowship.';
      check(agreed);
      p.shares = [...categories].sort();
      p.contacts = categories.includes('contacts') ? contacts : [];
      return p;
    },
    communitySetLevel: async (id: string, level: 'community' | 'cooperation', agreed: string[]) => {
      const p = peer(id);
      check(agreed);
      p.level = level;
      if (level === 'community') p.shares = p.shares.filter((s) => s !== 'town');
      return p;
    },
    communityReconfirm: async (id: string) => Object.assign(peer(id), { trust: 'confirmed', trustConfirmedOn: T }),
    communityCloseCheck: async (id: string, still: boolean, agreed: string[]) => {
      const p = peer(id);
      if (!still) {
        check(agreed);
        p.level = 'community';
      }
      p.closeDue = false;
      return p;
    },
    communityRevoke: async (id: string, by: string) => {
      const p = peer(id);
      if (!deciders()?.people.some((d) => d.id === by)) throw 'Only someone who decides for the household can revoke a pairing.';
      Object.assign(p, { revokedOn: T, shares: [], contacts: [], received: null });
      return p;
    },
    communityLinkPerson: async (id: string, personId: string, on: boolean) => {
      const p = peer(id);
      p.people = on ? [...new Set([...p.people, personId])] : p.people.filter((x) => x !== personId);
      return p;
    },
    communitySend: async (folder: string) => {
      const live = peers.filter((p) => !p.revokedOn);
      return { written: live.filter((p) => p.shares.length).map((p) => p.name), nothingShared: live.filter((p) => !p.shares.length).map((p) => p.name), folder: `${folder}Adjuvandum courier` };
    },
    communityReceive: async () => ({ accepted: [], refused: [{ file: 'To Smith from Brown.adjx', reason: 'The package claiming to be from Brown was altered or is not really from them. It was refused.' }], forOthers: 2, waiting: [], cleared: 1 }),
    communityOpenPackage: async () => 'Jones, Oak Ave.',
    communitySavePackage: async () => {},
    communityLedger: async () => ledger.map((r) => ({ ...r })),
    communityAddAid: async (a: AidInput) => {
      const p = peer(a.peerId);
      if (!a.what.trim()) throw 'Say what was given or done.';
      const id = `aid-${++n}`;
      ledger.unshift({ id, peerId: p.id, peer: p.name, direction: a.direction, kind: a.kind, what: a.what, forWhom: a.forWhom ?? null, onDate: a.onDate, returnDue: a.returnDue ?? null, returnedOn: null, ours: true, fromGift: false, overdue: !!a.returnDue && a.returnDue < T, arrivedOn: null, productId: a.productId ?? null, quantity: a.quantity ?? null });
      return id;
    },
    communityAidReturned: async (id: string, on: string = T) => {
      Object.assign(ledger.find((r) => r.id === id)!, { returnedOn: on, overdue: false });
    },
    communityRemoveAid: async (id: string) => {
      ledger.splice(ledger.findIndex((r) => r.id === id), 1);
    },
    communitySaveKey: async (_p: string, rec: string) => {
      if (rec.replace(/[\s-]/g, '').length !== 32) throw "That is not this installation's current recovery key.";
      me = { ...me!, keySavedAt: `${T}T12:00:00Z` };
    },
    communityRestoreKey: async () => me!,
    setMissing: async (personId: string, since: string | null) => {
      const m = members().find((x) => x.id === personId);
      if (m) m.missingSince = since;
    },
    // ----- simple mode -----
    /** For tests: whether a stick is plugged in, and whether the other household's card is on it. */
    _setStick: (present: boolean, theirCard: boolean) => {
      stick.present = present;
      stick.theirCard = theirCard;
    },
    communityPlaces: async () => ({ sharingFolder: 'C:\\Users\\x\\Documents\\Adjuvandum Community', folderNote: null, chosen: false, sticks: ['E:\\'] }),
    communitySetFolder: async () => {},
    communityMeet: async () => {
      const st = stick;
      const cards = st.present && st.theirCard ? [{ id: 'ABCD-EFGH-JKLM', name: 'Jones, Oak Ave.', path: 'E:\\Adjuvandum courier\\cards\\Jones.adjcard', paired: peers.some((x) => x.name === 'Jones, Oak Ave.' && !x.revokedOn) }] : [];
      return { stick: st.present ? 'E:\\' : null, cards };
    },
    communityMeetFinish: async (path: string, words: string, agreed: string[], categories: string[]) => {
      const p = await fake.communityPair(path, words, agreed);
      return fake.communitySetShares(p.id, categories.filter((c) => c !== 'town'), [], agreed);
    },
    communitySwap: async () => {
      const live = peers.filter((p) => !p.revokedOn);
      if (!stick.present) return { stick: null, received: [], left: live.filter((p) => p.shares.length).map((p) => p.name), nothingShared: [], waiting: [], refused: [], cleared: 0 };
      return { stick: 'E:\\', received: live.map((p) => p.name), left: live.filter((p) => p.shares.length).map((p) => p.name), nothingShared: live.filter((p) => !p.shares.length).map((p) => p.name), waiting: [], refused: [], cleared: 0 };
    },
    communityAidArrived: async (id: string, on: string = T) => {
      Object.assign(ledger.find((r) => r.id === id)!, { arrivedOn: on });
    },
    communityPackageText: async (id: string) => `{"adjx":1,"to":"${id}"}`,
    communityAcceptText: async () => 'Jones, Oak Ave.',
    communityCardIn: async () => ({ id: 'ABCD-EFGH-JKLM', name: 'Jones, Oak Ave.', path: 'C:\\cards\\Jones.adjcard', paired: peers.some((x) => x.name === 'Jones, Oak Ave.' && !x.revokedOn) }),
    communityLoansOut: async () => {
      const out: Record<string, string[]> = {};
      for (const r of ledger.filter((x) => x.productId && x.kind === 'loan' && x.ours && !x.returnedOn)) (out[r.productId!] ??= []).push(r.peer);
      return out;
    },
    communityLoansFor: async (productId: string) =>
      ledger.filter((r) => r.productId === productId && r.kind === 'loan' && r.ours && !r.returnedOn).map((r) => ({ entryId: r.id, peer: r.peer, onDate: r.onDate, returnDue: r.returnDue, arrivedOn: r.arrivedOn, overdue: r.overdue })),
    /** For tests: an entry the other household wrote (we received it). */
    _theirEntry: (what: string, kind = 'loan') => {
      const p = peers[0];
      ledger.unshift({ id: `aid-${++n}`, peerId: p.id, peer: p.name, direction: 'received', kind, what, forWhom: null, onDate: T, returnDue: null, returnedOn: null, ours: false, fromGift: false, overdue: false, arrivedOn: null, productId: null, quantity: null });
    },
    // ----- nearby -----
    onNearby: async (cb: (e: NearbyEvent) => void) => {
      nearbyListeners.add(cb);
      return () => nearbyListeners.delete(cb);
    },
    communityNearbyStart: async (mode: 'swap' | 'meet') => {
      if (!me) throw 'Set up this household for the village first.';
      nearbyMode = mode;
    },
    communityNearbyStop: async () => {
      nearbyMode = null;
    },
    /** For tests: what the nearby window would report, and whether it is open. */
    _nearby: (e: NearbyEvent) => nearbyListeners.forEach((f) => f(e)),
    _nearbyMode: () => nearbyMode,
    /** For the Table fake: the paired households. */
    _peers: () => peers,
    // ----- stage 2: requests -----
    communityRequests: async () => ({ mine: mine.map((r) => ({ ...r })), incoming: incoming.map((i) => ({ ...i })), lifelines: LIFELINES, speaksFor: me?.groupName ?? null }),
    communityPostRequest: async (input: PostRequestInput, agreed: string[]) => {
      if (!input.what.trim()) throw 'Say in a few words what is needed or offered.';
      if (!input.to.length) throw 'Choose at least one household to send it to.';
      check(agreed);
      const id = `rq-${++n}`;
      mine.unshift({
        notice: { id, origin: me!.householdId, originName: me!.name, kind: input.kind, lifeline: input.lifeline, what: input.what, note: input.note ?? null, urgent: input.urgent, postedOn: T, untilOn: '2026-12-09', closed: false, relayOk: input.relayOk, via: null },
        lifelineName: LIFELINES.find(([k]) => k === input.lifeline)?.[1] ?? null, open: true, closedOn: null, to: input.to.map((p) => peer(p).name), matches: [],
      });
      return id;
    },
    communityCloseRequest: async (id: string) => {
      const r = mine.find((x) => x.notice.id === id)!;
      Object.assign(r, { open: false, closedOn: T, notice: { ...r.notice, closed: true } });
    },
    communityRemoveRequest: async (id: string) => {
      mine.splice(mine.findIndex((x) => x.notice.id === id), 1);
    },
    communityAnswerRequest: async (id: string, note: string | null, withdrawn = false) => {
      const i = incoming.find((x) => x.notice.id === id)!;
      i.myAnswer = { requestId: id, origin: i.notice.origin, from: me!.householdId, fromName: me!.name, note, onDate: T, withdrawn, via: null };
    },
    communityRelayRequest: async (id: string, on: boolean) => {
      incoming.find((x) => x.notice.id === id)!.relayed = on;
    },
    /** For tests: an urgent need from the first paired household arrived with Swap news, and a match on one of ours. */
    _theirNeed: (what: string) => {
      const p = peers[0];
      incoming.unshift({
        notice: { id: `in-${++n}`, origin: p.id, originName: p.name, kind: 'need', lifeline: 'food_water_shelter', what, note: null, urgent: true, postedOn: T, untilOn: '2026-12-09', closed: false, relayOk: true, via: null },
        lifelineName: 'Food, Water, Shelter', fromPeer: p.id, fromPeerName: p.name, posterPaired: true, open: true, myAnswer: null, weCould: ['Our Food, Water, Shelter is sound (20 days).'], relayed: false, canRelay: !!me?.groupName,
      });
      for (const r of mine) r.matches = [{ household: p.name, peerId: p.id, reason: 'Said they can help: Two cases on the porch', strength: 4, trust: 'confirmed', via: null }];
    },
    communityVisit: async (id: string): Promise<Visit> => {
      const p = peer(id);
      const s = visits.get(id);
      const labels: [string, string][] = (await fake.community()).categories;
      return {
        peerId: id, peer: p.name, level: p.level, contacts: [...p.contacts], fresh: !s?.agreedAt && p.shares.length === 0,
        categories: labels.map(([k, label]) => ({ id: k, label, shared: p.shares.includes(k), allowed: k !== 'town' || p.level === 'cooperation', lines: PREVIEW[k] })),
        items: (s?.items ?? []).map((i) => ({ ...i })), notes: s?.notes ?? '', loans: [], requests: [], theirNewsDays: null,
        agreedBy: s?.agreedBy ?? null, agreedAt: s?.agreedAt ?? null, changedSince: !!s?.agreedAt && s.changed,
      };
    },
    communityVisitDraft: async (id: string, items: VisitItem[], notes: string): Promise<Visit> => {
      peer(id);
      const s = visits.get(id) ?? { items: [], notes: '', agreedBy: null, agreedAt: null, changed: false };
      const list = items.map((i) => ({ ...i, id: i.id ?? `vi-${++n}` }));
      s.changed ||= JSON.stringify(list) !== JSON.stringify(s.items) || notes !== s.notes;
      visits.set(id, { ...s, items: list, notes });
      return fake.communityVisit(id);
    },
    communityVisitAgree: async (id: string, categories: string[], contacts: string[], items: VisitItem[], notes: string, agreed: string[]): Promise<Visit> => {
      await fake.communitySetShares(id, categories, contacts, agreed);
      await fake.communityVisitDraft(id, items, notes);
      const d = deciders()!;
      Object.assign(visits.get(id)!, { agreedBy: d.people.map((x) => x.name).join(' and '), agreedAt: `${T}T10:00:00Z`, changed: false });
      return fake.communityVisit(id);
    },
    communitySetOptout: async (personId: string, out: boolean) => {
      if (out) optouts.add(personId);
      else optouts.delete(personId);
    },
  };
  return fake;
}
