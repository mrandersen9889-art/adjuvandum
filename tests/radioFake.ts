/** A fake of Inventory › Radio. The plans, the download's filtering and hear/talk marking are tested in Rust (src-tauri/src/radio). */
import type { RadioEntry, RadioGear, RadioView } from '../src/lib/api';

const SERVICES: [string, string, string][] = [
  ['noaa', 'NOAA Weather Radio', 'Weather and hazard alerts, 24 hours. Receive only.'],
  ['frs', 'FRS', 'Family Radio Service: no license.'],
  ['gmrs', 'GMRS', 'A license covers the family.'],
  ['ham_vhf_uhf', 'Ham 2 m / 70 cm', 'Needs an amateur license to talk.'],
  ['am', 'AM broadcast', 'News and Emergency Alert System alerts on any AM radio.'],
  ['fm', 'FM broadcast', 'Local news and Emergency Alert System alerts.'],
];

export function radioFake() {
  const gear: RadioGear[] = [];
  const own: RadioEntry[] = [];
  let local: RadioEntry[] = [];
  let counties: RadioView['counties'] = [];
  let same: string | null = null;
  const eas: Record<string, string> = {};
  let downloaded: string | null = null;
  let n = 0;
  const plan = (service: string, channel: string, f: number, purpose: string): RadioEntry => ({ service, serviceLabel: SERVICES.find((s) => s[0] === service)![1], channel, freqMhz: f, purpose, distanceMi: null, notes: null, source: 'plan', customId: null, canHear: false, canTalk: false });
  const mark = (e: RadioEntry): RadioEntry => ({ ...e, canHear: gear.some((g) => g.hears.includes(e.service) || g.talks.includes(e.service)), canTalk: gear.some((g) => g.talks.includes(e.service)) });
  const view = (): RadioView => ({
    home: 'Omaha, Nebraska', downloadedOn: downloaded, downloadNote: downloaded ? 'Downloaded about 17 MB; kept 1 weather radio transmitters.' : null,
    entries: [...own, ...local.map((e) => ({ ...e, eas: eas[e.channel] ?? null })), plan('noaa', 'WX2', 162.4, 'Weather radio channel'), plan('frs', '20', 462.675, 'Shared with GMRS')].map(mark),
    gear: structuredClone(gear), counties, county: counties.find((c) => c.same === same) ?? null, services: SERVICES,
  });
  const fake = {
    radioView: async () => view(),
    radioMarkEas: async (call: string, role: string | null) => {
      if (role) eas[call] = role;
      else delete eas[call];
      return view();
    },
    radioSaveToStick: async (folder: string) => `Saved the radio files (about 26 MB) to ${folder}Adjuvandum radio files. On the computer without internet: Inventory › Radio › Load radio files from a stick.`,
    radioLoadFromStick: async (_folder: string) => {
      const v = await fake.radioDownload();
      return { ...v, downloadNote: 'Loaded from a stick about 26 MB; kept 1 weather radio transmitters.' };
    },
    radioDownload: async () => {
      downloaded = '2026-11-30';
      local = [
        { ...plan('noaa', 'KIH61 Omaha', 162.4, 'Weather and hazard alerts'), source: 'local', distanceMi: 4 },
        { ...plan('am', 'KFAB', 1.11, 'Omaha, NE'), source: 'local', distanceMi: 9, notes: '50 kW day, 50 kW night (class A); class A: carries hundreds of miles at night' },
        { ...plan('fm', 'KIWR', 89.7, 'Council Bluffs, IA'), source: 'local', distanceMi: 3, notes: '100 kW (class C)' },
      ];
      counties = [{ same: '031055', county: 'Douglas', transmitters: 'KIH61 162.400 (Omaha)' }];
      return view();
    },
    radioGearSave: async (_id: string | null, g: { name: string; hears: string[]; talks: string[] }) => {
      gear.push({ id: `g-${++n}`, name: g.name, hears: [...g.hears], talks: [...g.talks], antenna: null, notes: null });
      return `g-${n}`;
    },
    radioGearDelete: async (id: string) => void gear.splice(gear.findIndex((g) => g.id === id), 1),
    radioCustomSave: async (service: string, freq: number, label: string) => {
      own.push({ ...plan(service, '', freq, label), source: 'ours', customId: `c-${++n}` });
      return `c-${n}`;
    },
    radioCustomDelete: async (id: string) => void own.splice(own.findIndex((o) => o.customId === id), 1),
    radioSetCounty: async (s: string) => {
      same = s;
    },
  };
  return fake;
}
