// Builds data/reference/foodkeeper.tsv from the USDA FSIS FoodKeeper data (public domain, CC0):
// how long each food keeps unopened, in the pantry, the refrigerator and the freezer, in days.
// The longevity score's shelf life for food comes from here (batch F, spec "Longevity defaults").
//
//   node tools/foodkeeper-convert/convert.mjs [data/source/foodkeeper.json]
//
// Source: https://www.fsis.usda.gov/shared/data/EN/foodkeeper.json (catalog.data.gov "FSIS - FoodKeeper Data");
// downloaded by hand into data/source/ because the FSIS server refuses scripts. FoodKeeper times are for best
// QUALITY, not safety: food kept longer may still be safe but lose flavor and nutrients.
import fs from 'node:fs';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..', '..');
const src = process.argv[2] ?? path.join(root, 'data', 'source', 'foodkeeper.json');
const j = JSON.parse(fs.readFileSync(src, 'utf8'));
const sheet = (n) => j.sheets.find((s) => s.name === n).data.map((r) => Object.assign({}, ...r));
const version = sheet('Version').find((v) => v.Current_Version === 'Yes') ?? sheet('Version').at(-1);
const cats = new Map(sheet('Category').map((c) => [c.ID, c.Subcategory_Name ? `${c.Category_Name} / ${c.Subcategory_Name}` : c.Category_Name]));

const PER = { Hours: 1 / 24, Days: 1, Weeks: 7, Months: 30.44, Years: 365.25, Year: 365.25 };
const INDEFINITE = 36500; // "Indefinitely": counted as 100 years.
/** The longest time a food keeps in one place, unopened: the plain figure, or the "from date of purchase" one. */
function days(p, plain, dop) {
  let best = null;
  for (const pre of [plain, dop]) {
    const metric = p[`${pre}_Metric`];
    if (metric === 'Indefinitely') return INDEFINITE;
    const max = p[`${pre}_Max`] ?? p[`${pre}_Min`];
    if (PER[metric] && typeof max === 'number') best = Math.max(best ?? 0, Math.round(max * PER[metric]));
  }
  return best;
}
const clean = (s) => String(s ?? '').replace(/[\t\r\n]+/g, ' ').trim();
const rows = sheet('Product').map((p) => [
  p.ID,
  clean(cats.get(p.Category_ID)),
  clean(p.Name),
  clean(p.Name_subtitle),
  clean(p.Keywords),
  days(p, 'Pantry', 'DOP_Pantry') ?? '',
  days(p, 'Refrigerate', 'DOP_Refrigerate') ?? '',
  days(p, 'Freeze', 'DOP_Freeze') ?? '',
]);
const out = path.join(root, 'data', 'reference', 'foodkeeper.tsv');
fs.writeFileSync(
  out,
  [
    `# USDA FSIS FoodKeeper data, version ${version.Data_Version_Number} (${version.Modified_Date}). Public domain (CC0).`,
    '# Days each food keeps UNOPENED for best quality (not safety). 36500 = indefinitely. Blank = not given.',
    'id\tcategory\tname\tsubtitle\tkeywords\tpantry_days\tfridge_days\tfreezer_days',
    ...rows.map((r) => r.join('\t')),
  ].join('\n') + '\n',
);
console.log(`${rows.length} foods, version ${version.Data_Version_Number} -> ${out}`);
