// Builds data/reference/onet-occupations.tsv and onet-titles.tsv from the
// O*NET 30.3 Database text files (CC BY 4.0, https://www.onetcenter.org/license_db.html).
//
//   node tools/onet-convert/convert.mjs <folder with the db_30_3_text files>
//
// occupations: code, title, job zone, the six interest scores (R I A S E C, 1-7),
//   the most important elements (essential and transferable skills, knowledge,
//   work activities; importance 3.0 and up, top 25 as id:importance), and
//   keywords: the words most distinctive of the occupation's core tasks and
//   description (tf-idf against all occupations).
// titles: every alternate job title O*NET lists, for search ("RN", "lineman").
//
// Plain Node, no packages. The source files are read as data only.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const src = process.argv[2];
if (!src) {
  console.error('Give the folder holding the O*NET text files.');
  process.exit(1);
}
const out = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../data/reference');

function read(name) {
  const text = fs.readFileSync(path.join(src, `${name}.txt`), 'utf8');
  const [head, ...rows] = text.split(/\r?\n/).filter((l) => l.length);
  const cols = head.split('\t');
  return rows.map((l) => {
    const v = l.split('\t');
    return Object.fromEntries(cols.map((c, i) => [c, v[i] ?? '']));
  });
}
const clean = (s) => s.replace(/[\t\r\n]+/g, ' ').trim();

const occ = new Map();
for (const r of read('Occupation Data')) {
  occ.set(r['O*NET-SOC Code'], { code: r['O*NET-SOC Code'], title: clean(r.Title), desc: clean(r.Description), zone: '', ri: {}, el: [], words: [] });
}
for (const r of read('Job Zones')) {
  const o = occ.get(r['O*NET-SOC Code']);
  if (o) o.zone = r['Job Zone'];
}
const LETTER = { Realistic: 'R', Investigative: 'I', Artistic: 'A', Social: 'S', Enterprising: 'E', Conventional: 'C' };
for (const r of read('Career Interest Types')) {
  const o = occ.get(r['O*NET-SOC Code']);
  if (o && r['Scale ID'] === 'OI' && LETTER[r['Element Name']]) o.ri[LETTER[r['Element Name']]] = Number(r['Data Value']);
}
for (const f of ['Essential Skills', 'Transferable Skills', 'Knowledge', 'Work Activities']) {
  for (const r of read(f)) {
    const o = occ.get(r['O*NET-SOC Code']);
    if (!o || r['Scale ID'] !== 'IM' || r['Recommend Suppress'] === 'Y') continue;
    const v = Number(r['Data Value']);
    if (v >= 3.0) o.el.push([r['Element ID'], v]);
  }
}

// Keywords: core tasks + description, tf-idf across occupations.
const STOP = new Set(
  ('a about above after again against all also am an and any are as at be because been before being below between both but by can could did do does doing down during each ' +
    'either etc few for from further had has have having he her here hers him his how i if in into is it its itself just me more most my no nor not of off on once only or other ' +
    'our out over own same she should so some such than that the their them then there these they this those through to too under until up use used using very was we were what ' +
    'when where which while who whom why will with would you your may must such various related activities activity work works working worker workers duties duty including ' +
    'perform performs performing ensure ensuring provide provides providing maintain maintaining according specified specifications appropriate necessary information ' +
    'others other ones new based within following required requirements regarding determine determining assist assisting prepare preparing review reviewing establish ' +
    'conduct conducting develop developing coordinate coordinating plan planning direct directing manage managing monitor monitoring identify identifying make making ' +
    'records record report reports reporting procedures procedure policies policy staff personnel organization organizations operations operation program programs ' +
    'services service customers customer clients client needs problems problem issues issue methods method systems system data area areas order orders type types ' +
    'materials material equipment tools tool products product processes process standards standard techniques technique quality safety level levels').split(' '),
);
const stem = (w) => w.replace(/(ies)$/, 'y').replace(/(sses)$/, 'ss').replace(/([^s])s$/, '$1');
const tokens = (s) => s.toLowerCase().replace(/[^a-z\s-]/g, ' ').split(/[\s-]+/).filter((w) => w.length > 2 && !STOP.has(w)).map(stem).filter((w) => !STOP.has(w));
const tasks = new Map();
for (const r of read('Task Statements')) {
  if (r['Task Type'] && r['Task Type'] !== 'Core') continue;
  const c = r['O*NET-SOC Code'];
  tasks.set(c, `${tasks.get(c) ?? ''} ${r.Task}`);
}
const df = new Map();
const tf = new Map();
for (const o of occ.values()) {
  const words = tokens(`${o.title} ${o.title} ${o.desc} ${tasks.get(o.code) ?? ''}`);
  const counts = new Map();
  for (const w of words) counts.set(w, (counts.get(w) ?? 0) + 1);
  tf.set(o.code, counts);
  for (const w of counts.keys()) df.set(w, (df.get(w) ?? 0) + 1);
}
const N = occ.size;
for (const o of occ.values()) {
  const counts = tf.get(o.code);
  const scored = [...counts].map(([w, n]) => [w, n * Math.log(N / (df.get(w) ?? 1))]).sort((a, b) => b[1] - a[1]);
  o.words = scored.slice(0, 20).map(([w]) => w);
}

const lines = ['code\ttitle\tzone\tR\tI\tA\tS\tE\tC\telements\tkeywords'];
for (const o of [...occ.values()].sort((a, b) => a.code.localeCompare(b.code))) {
  const el = o.el.sort((a, b) => b[1] - a[1]).slice(0, 25).map(([id, v]) => `${id}:${v.toFixed(2)}`).join(',');
  const ri = ['R', 'I', 'A', 'S', 'E', 'C'].map((k) => (o.ri[k] != null ? o.ri[k].toFixed(2) : ''));
  lines.push([o.code, o.title, o.zone, ...ri, el, o.words.join(',')].join('\t'));
}
fs.writeFileSync(path.join(out, 'onet-occupations.tsv'), lines.join('\n') + '\n');

const seen = new Set();
const titles = ['title\tcode'];
for (const r of read('Job Titles')) {
  const code = r['O*NET-SOC Code'];
  if (!occ.has(code)) continue;
  for (const t of [r['Job Title'], r['Short Title']]) {
    const tt = clean(t ?? '');
    if (!tt || tt === 'n/a' || tt.toLowerCase() === occ.get(code).title.toLowerCase()) continue;
    const key = `${tt.toLowerCase()}|${code}`;
    if (seen.has(key)) continue;
    seen.add(key);
    titles.push(`${tt}\t${code}`);
  }
}
fs.writeFileSync(path.join(out, 'onet-titles.tsv'), titles.join('\n') + '\n');
console.log(`${occ.size} occupations, ${titles.length - 1} alternate titles → ${out}`);
