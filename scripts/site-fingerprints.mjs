// npm run site:fingerprints: write the SHA-256 fingerprint of each published file into the download
// page (site/index.html, between the FINGERPRINTS marks), so anyone can check their copy is genuine.
// Run after `npm run installer:final` and `npm run pack:library`.
import { createHash } from 'node:crypto';
import { createReadStream, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const { packs } = JSON.parse(readFileSync(join(root, 'data', 'manuals', 'packs.json'), 'utf8'));
const files = [join(root, 'Installer-Final.exe'), ...packs.map((p) => join(root, 'dist-library', p.zip))];
const missing = files.filter((f) => !existsSync(f));
if (missing.length) {
  console.error(`Build these first (npm run installer:final, npm run pack:library):\n  ${missing.join('\n  ')}`);
  process.exit(1);
}
const hash = (f) =>
  new Promise((ok, no) => {
    const h = createHash('sha256');
    createReadStream(f).on('data', (d) => h.update(d)).on('end', () => ok(h.digest('hex').toUpperCase())).on('error', no);
  });
const rows = [];
for (const f of files) {
  const name = basename(f);
  rows.push(`${await hash(f)}  ${name}`);
  console.log(rows.at(-1));
}
const page = join(root, 'site', 'index.html');
const html = readFileSync(page, 'utf8');
const block = `<!-- FINGERPRINTS (written by npm run site:fingerprints) -->\n    <pre aria-label="SHA-256 fingerprints">${rows.join('\n')}</pre>\n    <!-- /FINGERPRINTS -->`;
const next = html.replace(/<!-- FINGERPRINTS[\s\S]*?<!-- \/FINGERPRINTS -->/, block);
if (next === html && !html.includes(rows[0])) throw new Error('The FINGERPRINTS marks are missing from site/index.html');
writeFileSync(page, next);
console.log('\nWritten into site/index.html.');
