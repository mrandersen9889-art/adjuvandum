/**
 * Fold-up sections (author, 2026-11-22 batch H(b); built 2026-12-03).
 *
 * Every screen's sections are its cards: a `<section class="card">` whose heading is a direct
 * `<h2>`. Rather than change thirty screens, the shell finds those sections on whatever
 * screen is showing, gives each a Fold/Open button, and lists them in the "On this screen"
 * bar. New sections are picked up as they appear, so the bar cannot fall out of date.
 *
 * Sections start open, except one marked data-start-folded (a household member's card, a skill;
 * author, 2026-12-15: fold long screens). Which ones the household folded or opened is remembered per screen, in the
 * window's local storage like the display preferences: it is not household data.
 * In Emergency mode nothing is folded (theme.css shows every section and hides the buttons).
 */

const KEY = 'adjuvandum.folds';

type Folds = Record<string, string[]>;

function readFolds(): Folds {
  try {
    const raw = localStorage.getItem(KEY);
    const v = raw ? JSON.parse(raw) : {};
    return v && typeof v === 'object' ? (v as Folds) : {};
  } catch {
    return {};
  }
}

function writeFolds(f: Folds): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(f));
  } catch {
    /* storage unavailable: folds just won't be remembered */
  }
}

/** A section's name for remembering: its heading, with counts left out so "Goals (3)" stays the same section. */
export function sectionKey(title: string): string {
  return title.replace(/\d+/g, '#').replace(/\s+/g, ' ').trim();
}

/** Folded by the household's own choice if it made one (an opened section is kept as "+name"), else as the section starts. */
export function isFolded(screen: string, title: string, startFolded = false): boolean {
  const list = readFolds()[screen] ?? [];
  const key = sectionKey(title);
  if (list.includes(key)) return true;
  if (list.includes(`+${key}`)) return false;
  return startFolded;
}

export function rememberFold(screen: string, title: string, folded: boolean): void {
  const f = readFolds();
  const key = sectionKey(title);
  const list = (f[screen] ?? []).filter((k) => k !== key && k !== `+${key}`);
  list.push(folded ? key : `+${key}`);
  if (list.length) f[screen] = list;
  else delete f[screen];
  writeFolds(f);
}

export interface FoundSection {
  id: string;
  title: string;
  el: HTMLElement;
  heading: HTMLElement;
  /** What stays showing when folded: the h2 itself, or the header row it sits in. */
  head: HTMLElement;
}

function slug(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 40) || 'section';
}

/**
 * The top-level sections inside `root`: cards whose h2 is a direct child, or the first thing
 * in a header row that is (a person's name with their summary line, 2026-12-03); not nested
 * in another card.
 */
export function findSections(root: ParentNode): FoundSection[] {
  const out: FoundSection[] = [];
  const used = new Set<string>();
  for (const el of Array.from(root.querySelectorAll<HTMLElement>('section.card'))) {
    if (el.parentElement?.closest('section.card')) continue;
    const heading = el.querySelector<HTMLElement>(':scope > h2') ?? el.querySelector<HTMLElement>(':scope > div > h2:first-child');
    if (!heading) continue;
    const head = heading.parentElement === el ? heading : heading.parentElement!;
    const title = (heading.textContent ?? '').replace(/\s+/g, ' ').trim();
    if (!title) continue;
    if (!heading.id) {
      let id = `sec-${slug(title)}`;
      for (let n = 2; used.has(id) || (document.getElementById(id) && document.getElementById(id) !== heading); n++) id = `sec-${slug(title)}-${n}`;
      heading.id = id;
    }
    used.add(heading.id);
    out.push({ id: heading.id, title, el, heading, head });
  }
  return out;
}

const buttonOf = (s: FoundSection) => s.el.querySelector<HTMLButtonElement>(':scope > .fold-btn, :scope > .fold-head > .fold-btn');

/** Fold or open one section, and keep its button's words and state in step. */
export function setFolded(s: FoundSection, folded: boolean): void {
  s.el.classList.toggle('folded', folded);
  const btn = buttonOf(s);
  if (btn) {
    // Only what changed: the shell watches the screen for new content, and writing the
    // same words again would wake it for nothing.
    const word = folded ? 'Open' : 'Fold';
    if (btn.textContent !== word) btn.textContent = word;
    btn.setAttribute('aria-expanded', String(!folded));
    btn.setAttribute('aria-label', `${word} ${s.title}`);
  }
}

/**
 * Give each section its Fold/Open button (once) and the fold the household left it in.
 * `ontoggle` hears every press, so the caller can remember it.
 */
export function prepareSections(screen: string, list: FoundSection[], ontoggle: (s: FoundSection, folded: boolean) => void): void {
  for (const s of list) {
    let btn = buttonOf(s);
    if (!btn) {
      btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'fold-btn';
      // Beside the h2, or at the end of its header row (which keeps its own buttons in line).
      if (s.head === s.heading) s.heading.after(btn);
      else s.head.append(btn);
      s.head.classList.add('fold-head');
      s.el.classList.add('has-fold');
      setFolded(s, isFolded(screen, s.title, s.el.hasAttribute('data-start-folded')));
    } else {
      setFolded(s, s.el.classList.contains('folded'));
    }
    btn.onclick = () => {
      const folded = !s.el.classList.contains('folded');
      setFolded(s, folded);
      ontoggle(s, folded);
    };
  }
}
