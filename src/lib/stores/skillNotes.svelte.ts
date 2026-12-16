// Each skill's one line, first step and where to read (data/reference/skill-notes.json, author
// 2026-12-01), loaded once from the skills library and shared by every screen that names a skill.
import { api, type SkillEntry } from '../api';

export const skillNotes = $state<{ byName: Record<string, SkillEntry> }>({ byName: {} });
let asked = false;

export function loadSkillNotes(): void {
  if (asked) return;
  asked = true;
  api
    .skillLibrary()
    .then((l) => {
      const m: Record<string, SkillEntry> = {};
      for (const e of l.entries) m[e.name.toLowerCase()] = e;
      skillNotes.byName = m;
    })
    .catch(() => {
      asked = false;
    });
}

export function noteFor(name: string): SkillEntry | null {
  return skillNotes.byName[name.trim().toLowerCase()] ?? null;
}
