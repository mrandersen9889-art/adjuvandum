/**
 * Messages for screen readers. The app has one polite "live region"; whatever
 * is placed here, Narrator reads aloud without moving focus.
 */
export const live = $state({ message: '' });

export function announce(message: string): void {
  // Clear first so repeating the same message is still read.
  live.message = '';
  queueMicrotask(() => (live.message = message));
}
