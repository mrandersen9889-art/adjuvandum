// npm run app: the app in development, on its OWN data folder (author, 2026-12-04: "keep future
// testing separate"). Testing uses %LOCALAPPDATA%\Adjuvandum-dev; the household's real records live
// in %LOCALAPPDATA%\Adjuvandum (the installed app) and are never opened by development.
// (npm run app:second / app:both add a second household in %LOCALAPPDATA%\Adjuvandum-second.)
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const base = process.env.LOCALAPPDATA ?? join(process.env.HOME ?? root, '.local', 'share');
const dir = process.env.ADJUVANDUM_DATA_DIR ?? join(base, 'Adjuvandum-dev');
mkdirSync(dir, { recursive: true });
console.log(`Development data: ${dir}`);

const child = spawn('npx', ['tauri', 'dev', ...process.argv.slice(2)], {
  cwd: root,
  stdio: 'inherit',
  shell: true,
  env: { ...process.env, ADJUVANDUM_DATA_DIR: dir },
});
child.on('exit', (code) => process.exit(code ?? 0));
