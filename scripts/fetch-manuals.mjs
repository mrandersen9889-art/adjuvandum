// Download the public-domain manuals listed in data/manuals/manifest.json.
//
//   npm run fetch:manuals
//
// The first download of each file records its sha256 in manifest.lock.json;
// later runs refuse a file whose bytes changed, so a manual can't be swapped
// silently. Delete its line from the lock file to accept a new edition.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = join(import.meta.dirname, '..', 'data', 'manuals');
const manifest = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8'));
const lockPath = join(dir, 'manifest.lock.json');
const lock = existsSync(lockPath) ? JSON.parse(readFileSync(lockPath, 'utf8')) : {};

let failed = 0;
for (const m of manifest.guides) {
  const out = join(dir, m.file);
  const sha = (b) => createHash('sha256').update(b).digest('hex');
  if (existsSync(out) && lock[m.file] === sha(readFileSync(out))) {
    console.log(`ok       ${m.file}`);
    continue;
  }
  // A book whose site refuses scripts is downloaded by hand into data/source (local_source).
  if (m.local_source) {
    const from = join(dir, '..', '..', m.local_source);
    if (!existsSync(from)) {
      console.error(`WAITING  ${m.file}: download it by hand from ${m.source_url} and save it as ${m.local_source}`);
      failed++;
      continue;
    }
    const bytes = readFileSync(from);
    if (m.file.toLowerCase().endsWith('.pdf') && bytes.subarray(0, 5).toString() !== '%PDF-') {
      console.error(`FAILED   ${m.file}: ${m.local_source} is not a PDF`);
      failed++;
      continue;
    }
    const h = sha(bytes);
    if (lock[m.file] && lock[m.file] !== h) {
      console.error(`FAILED   ${m.file}: its contents changed since it was first recorded`);
      failed++;
      continue;
    }
    writeFileSync(out, bytes);
    lock[m.file] = h;
    console.log(`copied   ${m.file} from ${m.local_source}`);
    continue;
  }
  // Some hosts answer 202 or 429 while they warm up a file: wait and try again.
  let res;
  for (let attempt = 1; attempt <= 5; attempt++) {
    res = await fetch(m.source_url, { headers: { 'User-Agent': 'AdjuvandumBuildTool/0.1' } }).catch((e) => ({ ok: false, status: e.cause?.code ?? e.message }));
    if (res.ok && res.status !== 202) break;
    await new Promise((r) => setTimeout(r, 4000 * attempt));
  }
  if (!res.ok || res.status === 202) {
    console.error(`FAILED   ${m.file}: HTTP ${res.status}`);
    failed++;
    continue;
  }
  let bytes = Buffer.from(await res.arrayBuffer());
  // The app shows text as UTF-8: convert an older Latin-1 text once, on download.
  if (m.encoding === 'latin1') bytes = Buffer.from(bytes.toString('latin1'), 'utf8');
  // A web page kept as plain text (author, 2026-12-01: Quadragesimo Anno from vatican.va): the block that
  // holds the text, from its marker to the page's share and print buttons, tags out, paragraphs kept.
  if (m.html_text) {
    const text = pageText(bytes.toString('utf8'), m.html_text);
    if (!text) {
      console.error(`FAILED   ${m.file}: the text was not found in the page`);
      failed++;
      continue;
    }
    bytes = Buffer.from(`${m.title}\n${m.source_url}\n${m.license}\n\n${text}\n`, 'utf8');
  }
  // PDFs must really be PDFs; plain-text and web-page manuals (Project Gutenberg) must not be an error page.
  const isPdf = m.file.toLowerCase().endsWith('.pdf');
  const head = bytes.subarray(0, 200).toString().toLowerCase();
  if (isPdf ? bytes.subarray(0, 5).toString() !== '%PDF-' : !m.html_text && head.includes('<html') && m.file.endsWith('.txt')) {
    console.error(`FAILED   ${m.file}: not the expected file type`);
    failed++;
    continue;
  }
  const h = sha(bytes);
  if (lock[m.file] && lock[m.file] !== h) {
    console.error(`FAILED   ${m.file}: its contents changed since it was first recorded`);
    failed++;
    continue;
  }
  writeFileSync(out, bytes);
  lock[m.file] = h;
  console.log(`saved    ${m.file} (${(bytes.length / 1e6).toFixed(1)} MB)`);
}
writeFileSync(lockPath, JSON.stringify(lock, null, 2) + '\n');
process.exit(failed ? 1 : 0);

/** The text of a web page from a marker (a class name) to its share and print buttons, as plain text. */
function pageText(html, marker) {
  const at = html.indexOf(marker);
  if (at < 0) return null;
  let t = html.slice(html.indexOf('>', at) + 1);
  const stop = t.search(/<div class="(social-share|share|print|footer)/);
  if (stop > 0) t = t.slice(0, stop);
  const named = { amp: '&', quot: '"', apos: "'", lt: '<', gt: '>', nbsp: ' ', rsquo: '’', lsquo: '‘', rdquo: '”', ldquo: '“', mdash: '—', ndash: '–', hellip: '…', copy: '©' };
  t = t
    .replace(/<(script|style)[\s\S]*?<\/(script|style)>/gi, '')
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<\/(p|div|h\d|li|tr)>/gi, '\n\n')
    .replace(/<[^>]+>/g, '')
    .replace(/&(#x[0-9a-f]+|#[0-9]+|[a-z]+);/gi, (all, e) =>
      e[0] === '#' ? String.fromCodePoint(e[1].toLowerCase() === 'x' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10)) : named[e.toLowerCase()] ?? all,
    )
    .replace(/[ \t]+/g, ' ')
    .replace(/ *\n */g, '\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim();
  // The site's own footer (its copyright line, legal notes) is not part of the text: it is said in the header above.
  const foot = t.search(/\n(Copyright ©|Copyright &copy;)/);
  if (foot > 1000) t = t.slice(0, foot).trim();
  return t.length > 1000 ? t : null;
}
