# Instructions for Claude Code

You are building **Adjuvandum**, the household inventory and disaster-preparedness app described in `docs/spec.md`. The name and its origin (Psalm 69:2) appear on the About screen; see "Name and About" in the spec. Use "Adjuvandum" as the product name, window title and installer name.

## Ground rules

- **The spec is the source of truth.** Every section marked "(decided)" is settled. Ask the user before changing any of it.
- **Build one phase at a time**, following the "Build plan for Claude Code" table at the end of the spec. Finish each phase with working software, automated tests, and a git commit. Then stop, report what to test, and wait for the user before starting the next phase.
- **Fully offline.** No telemetry, analytics, update checks, CDN fonts or remote calls of any kind. Bundle every font, icon and library.
  - Exception 1 (author, 2026-11-30): Inventory › Radio's **Download radio data for this address** button fetches public NOAA, FCC (AM and FM stations, added 2026-12-01 with the author's broadcast radio plan) and OurAirports files, only when the household presses it, and keeps only what is near home. Its **Save radio files to a stick** button (author, 2026-12-04) fetches the same files for a household without internet; **Load radio files from a stick** reaches nothing.
  - Exception 2 (author, 2026-12-02, Phase 10): Settings › Newer public data's **Check for newer data** button reads USDA's download page and fetches the newest Foundation Foods file, only when pressed. If the layout changed, the old data stays.
  - Not an exception, recorded so it stays narrow (author, 2026-12-04): About's **Buy me a coffee** link hands one fixed address (www.buymeacoffee.com/peterlongo) to the web browser when pressed; the app itself fetches nothing.
  - Nothing else may reach the internet, and nothing happens in the background.
- **Energy first.** Avoid polling and busy loops, and keep the app near zero CPU when idle. Wi-Fi and Bluetooth exchange run only while an exchange is open.
- **Security.** The database is encrypted with SQLCipher and unlocked with a PIN, with a printed recovery key. Never write household data unencrypted to disk, except for exports the user explicitly asks for.
- **Safety gates are never weakened:**
  - Look-alike warnings on plants and fungi.
  - The mushroom identification checklist before a find can be logged.
  - The rule against foraging carrot-family plants.
  - "Photos are never proof of identity."
  - Child-safety links for weapons and chemicals.
- **Accessibility from the start.** Every screen must support full keyboard use, Windows Narrator labels, the text-size slider and high-contrast mode.
- **Reduced rations are decided:** 2/3 of each person's daily energy need; water is never rationed (spec, Readiness).

## Recommended stack

The stack is listed in the spec. You may substitute an equivalent, but explain why first:

- Tauri 2 with a Rust backend.
- Svelte and TypeScript front end.
- SQLite with SQLCipher.
- uPlot for charts.
- Bundled fonts: Big Shoulders Stencil for headings and Atkinson Hyperlegible for body text.

## Seed data

Starting catalogs live in `data/seed/`, as CSV or XLSX files, one tab per category. Import them in Phase 1. After import, run a link check: every typed link must resolve in both directions, or be reported.

## Working style

- Explain the structure as you go. The user wants to understand how the app is put together.
- Keep commits small and messages plain.
- **Ordinis:** read `docs/ORDINIS-NOTE.md` (awareness only: avoid closing doors for the companion app Doce Me; build nothing for it until a change request asks).
