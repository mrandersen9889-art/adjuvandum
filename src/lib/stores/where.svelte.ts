/**
 * "Where am I now" (batch W): one panel, opened from the sidebar on every
 * screen (Emergency mode too), from Emergency home and from Bug Out.
 */
export const whereAmI = $state({ open: false, changed: 0 });

export function openWhereAmI(): void {
  whereAmI.open = true;
}
