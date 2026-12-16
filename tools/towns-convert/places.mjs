// Builds data/reference/places.tsv: every Census place (incorporated towns and
// Census-designated places, any size) in the 50 states and DC, with its internal
// point and land area. Used to find a ZIP code from a town and state (Setup, Settings, Bug Out).
//
//   node tools/towns-convert/places.mjs <2024_Gaz_place_national.txt>
//
// Source: U.S. Census Bureau, 2024 Gazetteer, places (public domain):
// https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_place_national.zip
import fs from 'node:fs';
import path from 'node:path';

const [src] = process.argv.slice(2);
if (!src) throw new Error('usage: node tools/towns-convert/places.mjs <2024_Gaz_place_national.txt>');
const STATES = new Set('AL AK AZ AR CA CO CT DE DC FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY'.split(' '));
// The legal or statistical type the Gazetteer adds to each name ("Omaha city", "Elkhorn CDP").
const SUFFIX = / (CDP|city|town|village|borough|municipality|city and borough|unified government|metropolitan government|metro government|consolidated government|urban county|corporation|plantation|township)( \(balance\))?$/;

const rows = fs.readFileSync(src, 'utf8').split(/\r?\n/).filter((l) => l.trim()).map((l) => l.split('\t').map((c) => c.trim()));
const head = rows.shift();
const col = (n) => head.indexOf(n);
const [cS, cN, cLat, cLon, cArea] = [col('USPS'), col('NAME'), col('INTPTLAT'), col('INTPTLONG'), col('ALAND_SQMI')];
const seen = new Set();
const out = [];
for (const r of rows) {
  if (!STATES.has(r[cS])) continue;
  const name = r[cN].replace(/ \(balance\)$/, '').replace(SUFFIX, '').trim();
  const key = `${r[cS]}|${name.toLowerCase()}`;
  // A name used twice in a state (a city and a CDP) keeps the first, which the Gazetteer lists by GEOID.
  if (seen.has(key)) continue;
  seen.add(key);
  out.push([r[cS], name, Number(r[cLat]).toFixed(5), Number(r[cLon]).toFixed(5), Number(r[cArea]).toFixed(2)]);
}
out.sort((a, b) => a[0].localeCompare(b[0]) || a[1].localeCompare(b[1]));
const dest = path.join(import.meta.dirname, '..', '..', 'data', 'reference', 'places.tsv');
fs.writeFileSync(dest, ['state\tname\tlat\tlon\tland_sqmi', ...out.map((r) => r.join('\t'))].join('\n') + '\n');
console.log(`${out.length} places -> ${dest}`);
