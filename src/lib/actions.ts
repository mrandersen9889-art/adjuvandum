/** Small DOM helpers ("actions") that components attach with `use:`. */

/** Move keyboard focus to this element as soon as it appears. */
export function autofocus(node: HTMLElement): void {
  queueMicrotask(() => node.focus());
}

/** Normalize a typed recovery-key group the same way the backend does. */
export function normalizeGroup(s: string): string {
  return s
    .replace(/[\s-]/g, '')
    .toUpperCase()
    .replace(/0/g, 'O')
    .replace(/1/g, 'I')
    .replace(/8/g, 'B');
}
