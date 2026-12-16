# Adjuvandum

*Deus, in adiutorium meum intende; Domine, ad adiuvandum me festina.* (Psalm 69:2)

An offline Windows desktop app for one household: supplies, skills and knowledge, how many days the household can
hold out, drills, an Emergency mode, and sharing help with trusted households without the internet.

## System requirements

Windows 10 or 11, 64-bit; any 64-bit processor from about 2015 on; 4 GB of memory (8 GB recommended); about
1 GB of disk, or 8 GB with the Library's books; a 1280 × 720 screen. The only supporting software is Microsoft
Edge WebView2, which the installer carries (no internet needed). The app works on one core at a time and uses
under 1% of the processor at rest; on a budget laptop with a quarter of the test laptop's power, its heaviest
steps take 2 to 4 times as long. Measurements and details: [docs/system-requirements.md](docs/system-requirements.md).

## Where things are

| Path | What it is |
| --- | --- |
| `docs/spec.md` | The design: the source of truth. |
| `docs/architecture.md` | How the app is put together. |
| `docs/features/exchange-table.md` | The Table: households trading face to face, with no internet. |
| `CLAUDE.md` | Standing instructions for Claude Code. |
| `src/` | The screens (Svelte and TypeScript). |
| `src-tauri/` | The backend (Rust), the encrypted database and its migrations. |
| `data/` | Seed catalogs, reference data, manuals and photos (manuals and photos are downloaded, not committed). |
| `scripts/`, `tools/` | Downloaders and one-time converters. |
| `docs/add-ons.md` | Add-on packs: the format, the rules, and how to share one. |
| `tests/` | Front-end tests (`npm test`); the Rust tests run with `npm run test:rust`. |

## Commands

| Command | What it does |
| --- | --- |
| `npm run app` | Run the app for development, on its own data folder (`%LOCALAPPDATA%\Adjuvandum-dev`), never the real household's. |
| `npm run app:both` | Run two households on this computer, to test meeting and sharing. |
| `npm run fetch:manuals` | Download the Library's manuals into `data/manuals`. |
| `npm run installer:final` | Build `Installer-Final.exe` (the app, its photos and WebView2; the Library travels as the six downloads). |
| `npm run installer:beta` | Build `Installer-beta.exe`, a test copy for a second computer. |
| `npm run pack:library` | Build the six Library downloads into `dist-library/`. |
| `npm test`, `npm run test:rust`, `npm run check` | Tests and type checks. |

The herbal, wild-plant and mushroom material is for learning and record-keeping, not medical advice or a substitute
for a qualified person's identification. The app's safety rules are part of the design and are never removed.

## Add-ons and contributing

Adjuvandum grows in two ways: **add-on packs**, files of data a household adds in the app (the first kind adds rows
to the stove and fuel table), and **contributions to the code** through this project. Packs are data only, checked
by the app and kept in the household's encrypted data; there is no plug-in system for code, so that offline use and
encryption stay promises. How to make and share a pack: [docs/add-ons.md](docs/add-ons.md). How to contribute:
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

Copyright 2026 Brother Peter Longo, T.O.P. Adjuvandum is free software under the GNU General Public License, version 3 or (at your option) any later version (GPL-3.0-or-later); see `LICENSE`. Changed versions that are shared must stay under the same license, with their source, and keep this credit. Bundled fonts, libraries, data and books keep their own licenses, listed on the About screen under Credits and licenses.
