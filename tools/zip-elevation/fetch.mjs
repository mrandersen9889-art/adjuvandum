import fs from 'fs';
const [src, out] = process.argv.slice(2);
const rows = fs.readFileSync(src, 'utf8').trim().split('\n').slice(1).map(l => l.split('\t'));
const done = fs.existsSync(out) ? new Set(fs.readFileSync(out, 'utf8').trim().split('\n').map(l => l.split('\t')[0])) : new Set();
const todo = rows.filter(r => !done.has(r[0]));
console.log('todo', todo.length);
for (let i = 0; i < todo.length; i += 100) {
  const b = todo.slice(i, i + 100);
  const url = `https://api.opentopodata.org/v1/srtm90m,aster30m?locations=${b.map(r => r[1] + ',' + r[2]).join('|')}`;
  let j;
  for (let t = 0; t < 5; t++) { try { const r = await fetch(url); if (r.ok) { j = await r.json(); break; } console.log('status', r.status); } catch (e) { console.log(e.message); } await new Promise(s => setTimeout(s, 5000 * (t + 1))); }
  if (!j) { console.log('gave up at', i); process.exit(1); }
  fs.appendFileSync(out, b.map((r, k) => `${r[0]}\t${j.results[k].elevation}`).join('\n') + '\n');
  await new Promise(s => setTimeout(s, 1300));
}
console.log('done');
