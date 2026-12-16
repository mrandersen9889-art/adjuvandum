/**
 * Phase 0 "done when": the app runs fully offline.
 *
 * Three layers keep it that way, and each is checked here:
 *  1. The window's Content Security Policy only allows the app's own files and
 *     its private channel to the Rust backend; any web request is blocked.
 *  2. No networking, updater or telemetry packages are installed.
 *  3. The interface's code never makes a network call.
 */
import { describe, it, expect } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = join(__dirname, '..');
const read = (p: string) => readFileSync(join(root, p), 'utf8');

function files(dir: string, exts: string[]): string[] {
  return readdirSync(join(root, dir)).flatMap((name) => {
    const rel = join(dir, name);
    if (statSync(join(root, rel)).isDirectory()) return files(rel, exts);
    return exts.some((e) => name.endsWith(e)) ? [rel] : [];
  });
}

describe('fully offline', () => {
  it('the security policy allows no remote sources', () => {
    const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
    const csp: string = conf.app.security.csp;
    const remote = (csp.match(/https?:\/\/[^\s;]+/g) ?? []).filter((u) => u !== 'http://ipc.localhost');
    expect(remote).toEqual([]);
    expect(csp).toMatch(/default-src 'self'/);
    expect(csp).toMatch(/connect-src ipc: http:\/\/ipc\.localhost(;|$)/);
  });

  it('no networking, updater or telemetry packages are installed', () => {
    const banned = /updater|plugin-http|plugin-upload|plugin-websocket|reqwest|sentry|analytics|telemetry|posthog/i;
    const pkg = JSON.parse(read('package.json'));
    const npmDeps = Object.keys({ ...pkg.dependencies, ...pkg.devDependencies });
    expect(npmDeps.filter((d) => banned.test(d))).toEqual([]);
    const cargoDeps = read('src-tauri/Cargo.toml')
      .split(/\r?\n/)
      .filter((l) => /^[a-z0-9_-]+\s*=/.test(l))
      .map((l) => l.split('=')[0].trim());
    expect(cargoDeps.filter((d) => banned.test(d))).toEqual([]);
  });

  it('the interface code makes no network calls and loads no remote fonts', () => {
    const offenders = files('src', ['.ts', '.svelte', '.css', '.html']).filter((f) =>
      /\bfetch\(|XMLHttpRequest|WebSocket|EventSource|sendBeacon|https?:\/\/(?!www\.w3\.org)/.test(read(f)),
    );
    expect(offenders).toEqual([]);
    expect(read('index.html')).not.toMatch(/https?:\/\//);
  });

  // Phase 9 adds the Open dialog: the household picks a card, package or courier stick on its own drives. Still nothing on any network.
  // The Table adds its own window, which may close itself (Seal and part). Still nothing on any network.
  it('only the Save and Open dialogs, and closing a window, are permitted beyond the app itself', () => {
    const cap = JSON.parse(read('src-tauri/capabilities/default.json'));
    expect(cap.permissions).toEqual(['core:default', 'core:window:allow-close', 'dialog:allow-save', 'dialog:allow-open']);
    // Audit A1 (2026-12-11): the second window, aside, the same app page; nothing on any network.
    expect(cap.windows).toEqual(['main', 'table', 'aside']);
  });
});
