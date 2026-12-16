// Test mode (Phase 9, intake C10): a second household on the same computer, so
// pairing and the courier stick can be tried by one person.
//
//   npm run app:both      opens the first household, waits until it is ready,
//                         then opens the second (the easy way)
//   npm run app           the first household only
//   npm run app:second    the second household only (the first must already be open)
//
// The second window keeps its own data, PIN and keys in %LOCALAPPDATA%\Adjuvandum-second.
// Both windows draw their screens from the development server that `npm run app`
// starts, so the second can only open while the first is running.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const exe = join(root, 'src-tauri', 'target', 'debug', process.platform === 'win32' ? 'adjuvandum.exe' : 'adjuvandum');
const DEV = 'http://localhost:1420/';

async function devServerUp() {
  try {
    const r = await fetch(DEV, { signal: AbortSignal.timeout(1500) });
    return r.ok;
  } catch {
    return false;
  }
}

export async function openSecond() {
  const base = process.env.LOCALAPPDATA ?? join(process.env.HOME ?? root, '.local', 'share');
  const dir = join(base, 'Adjuvandum-second');
  mkdirSync(dir, { recursive: true });
  console.log(`Second household: data in ${dir}`);
  return spawn(exe, [], { env: { ...process.env, ADJUVANDUM_DATA_DIR: dir }, stdio: 'inherit' });
}

const both = process.argv.includes('--both');
if (both) {
  // The first household, exactly as `npm run app`.
  const first = spawn(process.platform === 'win32' ? 'npm.cmd' : 'npm', ['run', 'app'], { cwd: root, stdio: 'inherit', shell: process.platform === 'win32' });
  first.on('exit', (code) => process.exit(code ?? 0));
  console.log('Opening the first household; the second opens once it is ready…');
  // Ready = the development server answers and the app has been built and started.
  const start = Date.now();
  for (;;) {
    await new Promise((r) => setTimeout(r, 2000));
    if ((await devServerUp()) && existsSync(exe) && (await running())) break;
    if (Date.now() - start > 15 * 60 * 1000) {
      console.error('The first household did not finish starting. Open the second later with: npm run app:second');
      break;
    }
  }
  await new Promise((r) => setTimeout(r, 3000));
  await openSecond();
} else {
  if (!existsSync(exe)) {
    console.error('Start the first household first: run `npm run app` (or `npm run app:both` for both at once).');
    process.exit(1);
  }
  if (!(await devServerUp())) {
    console.error('The first household is not open. Run `npm run app`, wait for its window, then run this again.');
    console.error('Or use `npm run app:both` to open both at once.');
    process.exit(1);
  }
  const child = await openSecond();
  child.on('exit', (code) => process.exit(code ?? 0));
}

/** Is a copy of the app already running (the first household's window)? */
async function running() {
  if (process.platform !== 'win32') return true;
  return new Promise((resolve) => {
    const t = spawn('tasklist', ['/FI', 'IMAGENAME eq adjuvandum.exe', '/NH'], { stdio: ['ignore', 'pipe', 'ignore'] });
    let out = '';
    t.stdout.on('data', (d) => (out += d));
    t.on('exit', () => resolve(/adjuvandum\.exe/i.test(out)));
    t.on('error', () => resolve(true));
  });
}
