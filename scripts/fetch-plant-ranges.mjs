// Where each herb grows in North America, from USDA NRCS PLANTS (public domain,
// a U.S. government work). Run by hand, online, when the herb list changes:
//
//   node scripts/fetch-plant-ranges.mjs
//
// For every plant or lichen in data/reference/plants.json it finds the species
// by scientific name, follows a synonym to its accepted name, then reads the
// state and province list and native status. Writes data/reference/plant-ranges.json.
// Only state and province rows are kept (no counties). The app itself never goes
// online: the file is bundled.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const API = 'https://plantsservices.sc.egov.usda.gov/api/';
const plants = JSON.parse(readFileSync(join(root, 'data', 'reference', 'plants.json'), 'utf8')).items;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const bare = (s) => String(s ?? '').replace(/<[^>]+>/g, '').trim();
// Names PLANTS keeps differently from current usage in plants.json.
const ALIASES = { 'Salvia rosmarinus': ['Rosmarinus officinalis'] };
// PLANTS writes a hybrid as "Mentha ×piperita" (no space after the sign).
const plantsName = (sci) => sci.replace(/× /g, '×');

async function get(path) {
  const r = await fetch(API + path, { headers: { 'User-Agent': 'Mozilla/5.0' } });
  if (!r.ok) throw new Error(`${r.status} ${path}`);
  return r.json();
}

// The species record whose name begins with exactly this binomial (or trinomial).
async function find(sci) {
  const hits = await get(`PlantSearch?searchText=${encodeURIComponent(sci)}`);
  const want = sci.toLowerCase();
  const genus = !sci.includes(' ');
  const fit = hits.map((h) => h.Plant).filter((p) => {
    const name = bare(p.ScientificName).toLowerCase();
    return name === want || name.startsWith(want + ' ');
  });
  // Prefer the species rank over a variety or subspecies of the same name.
  // A one-word name (Usnea) is a genus: take the genus record.
  return fit.find((p) => p.Rank === (genus ? 'Genus' : 'Species')) ?? fit[0] ?? null;
}

async function ranges(id) {
  const body = { Field: null, SortBy: 'sortSciName', Offset: -1, Type: 'Distribution', MasterId: id };
  const r = await fetch(API + 'PlantProfile/getDownloadDistributionDocumentation', {
    method: 'POST',
    headers: { 'User-Agent': 'Mozilla/5.0', 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!r.ok) throw new Error(`${r.status} distribution ${id}`);
  const text = (await r.text()).replace(/^﻿/, '');
  const us = new Set();
  const canada = new Set();
  for (const line of text.split(/\r?\n/).slice(2)) {
    const [, country, state, , county] = line.split(',');
    if (!state || county) continue;
    if (country === 'United States') us.add(state);
    else if (country === 'Canada') canada.add(state);
  }
  return { us: [...us].sort(), canada: [...canada].sort() };
}

const out = {};
const missing = [];
for (const [item, v] of Object.entries(plants)) {
  if (v.kind !== 'plant' && v.kind !== 'lichen') continue;
  let rec = null;
  for (const sci of (v.sci ?? []).flatMap((n) => [plantsName(n), ...(ALIASES[n] ?? [])])) {
    let p = await find(sci);
    await pause(300);
    if (!p) continue;
    let profile = await get(`PlantProfile/${p.Id}`);
    await pause(300);
    if (profile.AcceptedId && profile.AcceptedId !== profile.Id) {
      profile = await get(`PlantProfile/${profile.AcceptedId}`);
      await pause(300);
    }
    if (!profile.HasDistributionData) continue;
    const r = await ranges(profile.Id);
    await pause(300);
    const native = {};
    for (const n of profile.NativeStatuses ?? []) (native[n.Region] ??= []).push(n.Type);
    rec = { sci, symbol: profile.Symbol, accepted: bare(profile.ScientificName), native, ...r };
    break;
  }
  if (rec) out[item] = rec;
  else missing.push(item);
  console.log(rec ? `ok   ${item}: ${rec.us.length} states, ${rec.canada.length} provinces` : `none ${item}`);
}

writeFileSync(
  join(root, 'data', 'reference', 'plant-ranges.json'),
  JSON.stringify(
    {
      about:
        'Where each herb grows in North America: U.S. states and Canadian provinces where USDA NRCS PLANTS records it, with native status by region (L48 = lower 48 states, AK, HI, CAN, PR, VI; "Native" or "Introduced"). Keyed by the catalog Item name. Source: USDA, NRCS. The PLANTS Database (plants.usda.gov), public domain. Fetched by scripts/fetch-plant-ranges.mjs.',
      fetched: new Date().toISOString().slice(0, 10),
      missing,
      items: out,
    },
    null,
    1,
  ) + '\n',
);
console.log(`\n${Object.keys(out).length} found, ${missing.length} not found: ${missing.join('; ')}`);
