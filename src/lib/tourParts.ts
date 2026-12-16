/**
 * The parts of the screen a tour stop opened (author, 2026-12-07: the Tutorial "more guided ... as a
 * whole and its various parts"; the answer: point at each part in turn with its explanation, asking
 * nothing). A part is a section of src/lib/sectionNotes.ts whose heading is on the screen now; the
 * tour scrolls to it and outlines it (class tour-spot, in app.css), one at a time.
 */
import { SECTION_NOTES, type SectionNote, type StopId } from './sectionNotes';

const norm = (t: string) => t.replace(/\s+/g, ' ').trim().toLowerCase();

/** The element that holds a section titled `title`, in the main area: its section, fold-up or card. */
export function locate(title: string, root: ParentNode = document): HTMLElement | null {
  const main = root.querySelector('main') ?? root;
  const want = norm(title);
  const heads = [...main.querySelectorAll<HTMLElement>('h2, h3, h4, summary, legend')].filter((h) => !h.closest('.tour'));
  const h = heads.find((x) => norm(x.textContent ?? '') === want) ?? heads.find((x) => norm(x.textContent ?? '').startsWith(want));
  if (!h) return null;
  return (h.closest('section, details, fieldset, .card') as HTMLElement | null) ?? h;
}

/** The stop's parts that are on the screen now, in the order the notes list them. */
export function partsOnScreen(stop: string, root: ParentNode = document): SectionNote[] {
  return (SECTION_NOTES[stop as StopId] ?? []).filter((n) => locate(n.title, root) != null);
}

let spot: HTMLElement | null = null;

/** Outline one part and bring it into view; null clears the outline. */
export function pointAt(title: string | null): void {
  spot?.classList.remove('tour-spot');
  spot?.style.removeProperty('scroll-margin-top');
  spot = title ? locate(title) : null;
  if (!spot) return;
  spot.classList.add('tour-spot');
  // The tour bar stays at the top while it points (author, 2026-12-07: it "slightly overlaps the
  // highlighted sub-section"): stop the part just below the bar, once the bar has its new text.
  const el = spot;
  const go = () => {
    if (spot !== el) return;
    const bar = document.querySelector<HTMLElement>('.tour.pointing');
    el.style.scrollMarginTop = `${(bar?.offsetHeight ?? 0) + 16}px`;
    const smooth = !matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    el.scrollIntoView?.({ block: 'start', behavior: smooth ? 'smooth' : 'auto' });
  };
  if (typeof requestAnimationFrame === 'function') requestAnimationFrame(go);
  else go();
}
