// Build Installer-beta.exe (test copies) or, with --final, Installer-Final.exe (the release the
// author hands to friends by stick and Bluetooth; name decided 2026-12-04): the app, the photo
// library and Donations Welcome.html (beta: author, 2026-11-25). The manuals (about 6 GB) are left out because an NSIS installer
// cannot hold more than 2 GB; they are copied over on a stick (docs/installer-beta.md).
//
//   npm run installer:beta    ->   Installer-beta.exe in the project folder
//   npm run installer:final   ->   Installer-Final.exe in the project folder
//   npm run installer:pl      ->   Installer-Final-PLEdition.exe: the author's laptops only, never published;
//                                  asks, then erases every household first (src-tauri/windows/hooks-pl.nsh)
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
// SQLCipher's bundled OpenSSL is configured with Perl, and only a full Perl will do
// (Git for Windows' Perl lacks modules it needs): use Strawberry Perl when it is installed.
const env = { ...process.env };
const strawberry = 'C:/Strawberry/perl/bin/perl.exe';
if (!env.OPENSSL_SRC_PERL && existsSync(strawberry)) env.OPENSSL_SRC_PERL = strawberry;
const pl = process.argv.includes('--pl');
const conf = pl ? 'src-tauri/tauri.pl.conf.json' : 'src-tauri/tauri.beta.conf.json';
const r = spawnSync('npx', ['tauri', 'build', '--config', conf], { cwd: root, stdio: 'inherit', shell: true, env });
if (r.status !== 0) process.exit(r.status ?? 1);
const dir = join(root, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
const exe = readdirSync(dir)
  .filter((f) => f.toLowerCase().endsWith('.exe'))
  .map((f) => join(dir, f))
  .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
if (!exe) {
  console.error(`No installer found in ${dir}`);
  process.exit(1);
}
const name = pl ? 'Installer-Final-PLEdition.exe' : process.argv.includes('--final') ? 'Installer-Final.exe' : 'Installer-beta.exe';
const out = join(root, name);
copyFileSync(exe, out);
console.log(`\n${name} is ready: ${out} (${(statSync(out).size / 1e6).toFixed(0)} MB)`);
