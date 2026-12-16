import fs from 'fs';
const [src, out] = process.argv.slice(2);
const lines = fs.readFileSync(src, 'utf8').trim().split('\n').map(l => l.split('\t'));
let bad = 0;
const body = lines.map(([z, m]) => { const v = parseFloat(m); if (!isFinite(v)) { bad++; return null; } return `${z}\t${Math.round(v * 3.28084)}`; }).filter(Boolean);
fs.writeFileSync(out, 'zip\tfeet\n' + body.join('\n') + '\n');
console.log('wrote', body.length, 'missing', bad);
