// Builds the offline town and ZIP tables for "towns in reach" (Kits › Vehicles;
// user, 2026-11-21) from U.S. Census Bureau files (public domain):
//   2024 Gazetteer, places:  2024_Gaz_place_national.txt (internal point lat/lon)
//   2024 Gazetteer, ZCTAs:   2024_Gaz_zcta_national.txt  (ZIP code tabulation areas)
//   Vintage 2024 population estimates for cities and towns: sub-est2024.csv
//   OMB metro areas (July 2023 delineation): list1_2023.xlsx (counties), list2_2023.xlsx
//   (principal cities); Vintage 2024 metro populations: cbsa-est2024-alldata.csv
// Download them from www2.census.gov (see tools/towns-convert/README.md), then run:
//   node tools/towns-convert/convert.mjs <place.txt> <zcta.txt> <sub-est2024.csv> <list1.xlsx> <list2.xlsx> <cbsa-est2024-alldata.csv>
// Writes data/reference/towns.tsv (incorporated places of 2,500 people or more,
// the Census urban threshold) and data/reference/zcta.tsv. A town's "metro" column names
// its metropolitan area when it is a SUBURB: in a metro area of 500,000+ people (a major
// metro, user 2026-11-21) but not one of that area's OMB principal cities.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readSheet } from './xlsx.mjs';

const [placeFile, zctaFile, popFile, list1File, list2File, cbsaPopFile] = process.argv.slice(2);
if (!placeFile || !zctaFile || !popFile || !list1File || !list2File || !cbsaPopFile) {
  console.error('usage: node tools/towns-convert/convert.mjs <place.txt> <zcta.txt> <sub-est2024.csv> <list1.xlsx> <list2.xlsx> <cbsa-est2024-alldata.csv>');
  process.exit(1);
}
const out = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../data/reference');
const MIN_POP = 2500;
// The 50 states and DC (vehicles don't drive to territories).
const SKIP_STATES = new Set(['PR', 'GU', 'VI', 'AS', 'MP']);

const lines = (f) => fs.readFileSync(f, 'utf8').split(/\r?\n/).filter((l) => l.trim());
/** One CSV line, honoring quoted fields ("Abilene, TX"). */
const csv = (l) => [...l.matchAll(/("([^"]*)"|[^,]*)(,|$)/g)].slice(0, -1).map((m) => (m[2] ?? m[1]));
const MAJOR_METRO = 500_000;

// Population by state FIPS + place FIPS (SUMLEV 162 = incorporated place).
const pop = new Map();
const popRows = lines(popFile);
const ph = popRows[0].split(',');
const iS = ph.indexOf('STATE'), iP = ph.indexOf('PLACE'), iL = ph.indexOf('SUMLEV'), iE = ph.indexOf('POPESTIMATE2024');
// Each place's main county (the county holding most of its people; SUMLEV 157 = place part in a county).
const mainCounty = new Map();
for (const r of popRows.slice(1)) {
  const c = csv(r);
  if (c[iL] === '162') pop.set(c[iS] + c[iP], Number(c[iE]));
  if (c[iL] === '157') {
    const k = c[iS] + c[iP], n = Number(c[iE]);
    if (!mainCounty.has(k) || mainCounty.get(k)[1] < n) mainCounty.set(k, [c[iS] + c[ph.indexOf('COUNTY')], n]);
  }
}

// Metro areas: county -> CBSA (metropolitan only), principal cities, and populations.
const cbsaOfCounty = new Map(), cbsaTitle = new Map();
for (const r of readSheet(list1File).slice(3)) {
  if (r[4] !== 'Metropolitan Statistical Area' || !r[9] || !r[10]) continue;
  cbsaOfCounty.set(r[9] + r[10], r[0]);
  cbsaTitle.set(r[0], r[3]);
}
const principal = new Set(readSheet(list2File).slice(3).filter((r) => r[4] && r[5]).map((r) => r[0] + ':' + r[4] + r[5]));
const cbsaPop = new Map();
const cp = lines(cbsaPopFile);
const ch = csv(cp[0]);
for (const r of cp.slice(1)) {
  const c = csv(r);
  if (c[ch.indexOf('LSAD')] === 'Metropolitan Statistical Area') cbsaPop.set(c[0], Number(c[ch.indexOf('POPESTIMATE2024')]));
}
function metroOf(geoid) {
  const county = mainCounty.get(geoid)?.[0];
  const cbsa = county && cbsaOfCounty.get(county);
  if (!cbsa || (cbsaPop.get(cbsa) ?? 0) < MAJOR_METRO || principal.has(cbsa + ':' + geoid)) return '';
  return cbsaTitle.get(cbsa).replace(/ Metro Area$/, '');
}

// Names lose their legal suffix: "Lincoln city" -> "Lincoln".
const SUFFIX = / (city|town|village|borough|municipality|city and borough|consolidated government|metropolitan government|unified government|urban county)( \(balance\))?$/i;
// Consolidated cities read as their common name: "Louisville/Jefferson County metro
// government (balance)" -> "Louisville"; "Urban Honolulu CDP" -> "Honolulu";
// "San Buenaventura (Ventura)" -> "Ventura".
const cleanName = (n) =>
  n
    .replace(/ \(balance\)$/, '')
    .replace(/ (metro|metropolitan|unified|consolidated) government$/i, '')
    .replace(/ metro township$/, '')
    .replace(/ CDP$/, '')
    .replace(/\/.*$/, '')
    .replace(/^Urban (?=Honolulu)/, '')
    .replace(SUFFIX, '')
    .replace(/-(Davidson|Silver Bow)$/, '')
    .replace(/^.* \((.+)\)$/, '$1');
const towns = [];
const places = lines(placeFile);
const h = places[0].split('\t').map((s) => s.trim());
const col = (n) => h.indexOf(n);
const [cU, cG, cN, cLat, cLon] = ['USPS', 'GEOID', 'NAME', 'INTPTLAT', 'INTPTLONG'].map(col);
for (const r of places.slice(1)) {
  const c = r.split('\t').map((s) => s.trim());
  if (SKIP_STATES.has(c[cU])) continue;
  const p = pop.get(c[cG]);
  if (p == null || p < MIN_POP) continue;
  towns.push([c[cU], cleanName(c[cN]), Number(c[cLat]).toFixed(5), Number(c[cLon]).toFixed(5), p, metroOf(c[cG])]);
}
towns.sort((a, b) => a[0].localeCompare(b[0]) || a[1].localeCompare(b[1]));
fs.writeFileSync(path.join(out, 'towns.tsv'), ['state\tname\tlat\tlon\tpop2024\tmetro', ...towns.map((t) => t.join('\t'))].join('\n') + '\n');

const z = lines(zctaFile);
const zh = z[0].split('\t').map((s) => s.trim());
const [zG, zLat, zLon] = ['GEOID', 'INTPTLAT', 'INTPTLONG'].map((n) => zh.indexOf(n));
const zips = z.slice(1).map((r) => r.split('\t').map((s) => s.trim())).map((c) => [c[zG], Number(c[zLat]).toFixed(4), Number(c[zLon]).toFixed(4)]);
zips.sort((a, b) => a[0].localeCompare(b[0]));
fs.writeFileSync(path.join(out, 'zcta.tsv'), ['zip\tlat\tlon', ...zips.map((t) => t.join('\t'))].join('\n') + '\n');
console.log(`towns.tsv: ${towns.length} places of ${MIN_POP}+ people (${towns.filter((t) => t[5]).length} suburbs of a major metro); zcta.tsv: ${zips.length} ZIP areas`);
