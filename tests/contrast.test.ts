/**
 * Color contrast for all four palettes, computed from theme.css with the
 * WCAG formula. Text needs 4.5:1 (7:1 in high contrast); control borders need 3:1.
 */
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const css = readFileSync(join(__dirname, '../src/lib/styles/theme.css'), 'utf8').replace(/\r\n/g, '\n');

function block(selector: string): Record<string, string> {
  const i = css.indexOf(selector);
  const body = css.slice(css.indexOf('{', i) + 1, css.indexOf('}', i));
  return Object.fromEntries([...body.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-f]{6})/gi)].map((m) => [m[1], m[2]]));
}

const palettes: Record<string, Record<string, string>> = {
  dark: block(":root,\nhtml[data-theme='dark']"),
  light: block("html[data-theme='light'] {"),
  'dark high contrast': { ...block(":root,\nhtml[data-theme='dark']"), ...block("html[data-theme='dark'][data-contrast='high']") },
  'light high contrast': { ...block("html[data-theme='light'] {"), ...block("html[data-theme='light'][data-contrast='high']") },
};

function lum(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function ratio(a: string, b: string): number {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

describe('color contrast (WCAG)', () => {
  for (const [name, p] of Object.entries(palettes)) {
    it(`${name} palette`, () => {
      const textMin = name.includes('high') ? 7 : 4.5;
      const problems: string[] = [];
      const need = (fg: string, bg: string, min: number) => {
        const r = ratio(p[fg], p[bg]);
        if (r < min) problems.push(`${fg} on ${bg}: ${r.toFixed(2)} < ${min}`);
      };
      for (const bg of ['bg', 'surface', 'surface-2']) {
        need('text', bg, textMin);
        need('text-muted', bg, 4.5);
        need('accent', bg, 4.5);
        need('danger', bg, 4.5);
        need('ok', bg, 4.5);
        need('focus', bg, 3);
      }
      need('on-accent', 'accent', 4.5);
      need('on-accent', 'accent-strong', 4.5);
      for (const bg of ['bg', 'surface']) need('border', bg, 3);
      expect(problems).toEqual([]);
    });
  }
});
