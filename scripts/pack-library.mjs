// Build the six Library downloads (2026-12-03): one zip per pack in data/manuals/packs.json,
// each with "READ ME FIRST.txt" (data/manuals/read-me-first.txt) beside the books.
//
//   npm run pack:library            -> dist-library/Adjuvandum-Library-<n>-<name>.zip
//
// Books are stored, not compressed (PDFs barely shrink, and stored zips open fastest).
// Each zip must stay under 2 GiB, the most one GitHub release file may hold.
// Uses Windows' own tar.exe (bsdtar), which writes zip files.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const manuals = join(root, 'data', 'manuals');
const out = join(root, 'dist-library');
const manifest = JSON.parse(readFileSync(join(manuals, 'manifest.json'), 'utf8'));
const { packs } = JSON.parse(readFileSync(join(manuals, 'packs.json'), 'utf8'));
const LIMIT = 2 ** 31;

const packOf = (topic) => packs.find((p) => p.shelves.some((s) => topic === s || topic.startsWith(`${s} › `)));

const files = new Map(packs.map((p) => [p.number, []]));
const missing = [];
for (const g of manifest.guides) {
  if (!g.file) continue;
  const p = packOf(g.topic ?? '');
  if (!p) throw new Error(`No pack for ${g.title} (${g.topic})`);
  if (!existsSync(join(manuals, g.file))) missing.push(g.file);
  else files.get(p.number).push(g.file);
}
if (missing.length) {
  console.error(`Missing ${missing.length} books (run npm run fetch:manuals first):\n  ${missing.join('\n  ')}`);
  process.exit(1);
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const readme = join(out, 'READ ME FIRST.txt');
// Windows line endings, so Notepad on any version shows the steps properly.
writeFileSync(readme, readFileSync(join(manuals, 'read-me-first.txt'), 'utf8').replace(/\r?\n/g, '\r\n'));

const tar = process.platform === 'win32' ? 'C:\\Windows\\System32\\tar.exe' : 'bsdtar';
for (const p of packs) {
  const list = files.get(p.number);
  const bytes = list.reduce((n, f) => n + statSync(join(manuals, f)).size, 0);
  if (bytes >= LIMIT) throw new Error(`${p.zip} would be ${bytes} bytes, over the 2 GiB limit`);
  const zip = join(out, p.zip);
  execFileSync(tar, ['--format', 'zip', '--options', 'zip:compression=store', '-cf', zip, '-C', out, 'READ ME FIRST.txt', '-C', manuals, ...list], {
    stdio: 'inherit',
  });
  console.log(`${p.zip}: ${list.length} books, ${(statSync(zip).size / 1e9).toFixed(2)} GB`);
}
rmSync(readme);
console.log(`Done: ${out}`);
