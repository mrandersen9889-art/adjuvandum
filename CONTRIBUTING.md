# Contributing to Adjuvandum

Thank you for helping. There are two ways in.

## 1. Add-on packs (no programming)

Data that households add in the app: for now, rows for the stove and fuel table. See [docs/add-ons.md](docs/add-ons.md)
for the format and the rules, and share a pack in Discussions (**Add-on packs**) or with the "Add-on pack" issue form.
Every figure needs a named source; a blank is better than a guess.

## 2. Code

Changes to how the app works, under the GNU General Public License, version 3 or later (see `LICENSE`).

- Read `docs/spec.md` (the design) and `docs/architecture.md` (how it is put together) first. Sections marked
  "(decided)" are settled; open an issue before changing one.
- The app stays fully offline: no telemetry, update checks or remote calls beyond the few buttons listed in the Terms
  of Use. The household's data stays encrypted.
- Safety gates are never weakened: look-alike warnings, the mushroom identification checklist, the carrot-family
  foraging rule, "Photos are never proof of identity", and child-safety links.
- Every screen works by keyboard, with Windows Narrator, the text-size slider and high contrast.
- Run `npm test`, `npm run test:rust` and `npm run check` before sending a pull request. Keep commits small and plain.

There is no plug-in system for code, on purpose: offline use and encryption can't be promised for code nobody checked.
