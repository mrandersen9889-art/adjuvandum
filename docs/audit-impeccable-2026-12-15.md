# Impeccable audit of every screen, 2026-12-15 (part 2 of the full audit)

Report only: nothing was changed. The author's rules win over the tool's taste: the two fonts (Big Shoulders Stencil
for headings, Atkinson Hyperlegible for body text), high contrast, Narrator, the text-size slider, and 12-year-old
simple.

**How it was checked.**
- The source was scanned: 148 Svelte files and theme.css. Every theme color pair was checked for contrast.
- The release build was driven over WebView2's debugging port, on the walk-through household (the Millers, in
  `%LOCALAPPDATA%\Adjuvandum-walkthrough`). The author's household was never opened.
- All 31 menu screens were opened with every fold open. On each one, Impeccable's detector ran, plus checks for
  unnamed controls, heading order, small targets, small text, fonts and sideways overflow.
- Text size was checked at 200%, and the window at its smallest width (720 px).
- The release build dates from 11:35 today, so it is slightly older than commit e27ac12. None of e27ac12's changes
  are visual.

## Audit Health Score

| # | Dimension | Score | Key finding |
|---|-----------|-------|-------------|
| 1 | Accessibility | 3 | About 41 text boxes miss the theme: small system font, outside the text-size slider |
| 2 | Performance | 3 | One 1.5 MB script; fine for an offline desktop app |
| 3 | Theming | 3 | Tokens are solid; a few hard-coded colors are deliberate (alert red, neon yellow) |
| 4 | Responsive | 2 | Wide tables push whole screens sideways at large text or a narrow window |
| 5 | Implementation integrity | 3 | A coherent, app-specific system; printouts use other fonts |
| **Total** | | **14/20** | **Good** |

## Implementation integrity verdict

**Pass.** It is one deliberate system:
- One token file drives 4 palettes (dark, light, and high contrast for each), plus Windows contrast themes.
- The two bundled fonts are used everywhere on screen. Every live screen used only Atkinson and Big Shoulders,
  except where the text boxes below fall back to Arial.
- All sizes are in rem, so the text-size slider scales the screens.
- Motion is switched off in Emergency mode and under Windows "reduce motion" or battery saver.

The detector found 1 problem in the source: Arial in the printed plan. Most of its live findings were about line
length and layout style. They are listed below where they matter to a reader.

## Executive summary

- Score: **14/20 (Good)**.
- Issues: P0 0, P1 1, P2 5, P3 3.
- Top issues:
  1. About 41 text boxes miss the theme's styling (P1).
  2. Wide tables make whole screens scroll sideways (P2).
  3. Chart and Social Map labels are too small, and the slider does not reach them (P2).
  4. Long lines of text on the reading-heavy screens (P2).
  5. Printouts use Arial and Georgia, not the two fonts (P2).
- Next step: fixing the P1 takes one line of CSS. The rest are small, separate passes.

## Findings by severity

**[P1] About 41 text boxes miss the theme's styling.**
- **Location:** src/lib/styles/theme.css:210. The rule names `input[type='text']`, but an `<input>` with no `type`
  does not match it.
- **Where the author sees it:** Risk › Next step (one per risk), Village and Barter › Household name and Recovery
  key, and Fuel & Heating › Name, as on its label.
- **Same problem in:** Community (9 boxes), TableWindow (8), VillageRequests (4), RadioPage (4), StovesPage (3),
  MealsPage (3), WaterPage (2), JustReceived (2), CommunityStart (2), Calculator, LotFields, ExchangeRecords, and
  one `type="tel"` box.
- **Impact:** the box shows the browser's default look: a grey inset border, 21 px tall, Arial at about 13 px. That
  breaks the two-fonts rule. The text does not grow with the text-size slider. In both themes it looks like a
  different app.
- **Standard:** WCAG 1.4.4 (Resize text) for the text in the box; the author's rules (fonts, text size).
- **Fix:** add `input:not([type])` and `input[type='tel']` to the rule at theme.css:210. One line, no markup
  changes.
- **Command:** /impeccable polish

**[P2] Wide tables make whole screens scroll sideways.**
- **Location:** `table.data` everywhere. No table has its own scroll box.
- **At 200% text:** Dashboard, Household, Readiness, Hunker-Down Test, Emergency Plans, Goals, and Kits scroll
  sideways. The Calculator keypad does too.
- **At the smallest window (720 px), even at 100% text:** Dashboard, Readiness, Hunker-Down Test, and Emergency Plans
  scroll sideways. The menu keeps its 240 px.
- **Impact:** a household member who needs large text has to scroll sideways to read whole screens, not just one
  table.
- **Standard:** WCAG 1.4.10 (Reflow). Data tables are exempt, but the rest of the screen is not.
- **Fix:** put each table in a scroll box (`overflow-x: auto`). Let the calculator keys wrap. At large text, the menu
  could fold to icons.
- **Command:** /impeccable adapt

**[P2] Chart and Social Map labels are too small, and the slider does not reach them.**
- **Location:** TrendChart.svelte:82 (10 px). The charts on Network and Reports show 10 px figures. SocialMap.svelte
  uses map units, plus 12 px at line 726.
- **Impact:** on the Social Map at its first view, the names are about 5 px tall and run into each other ("Kaia
  MilleJacob Miller"). The text-size slider does not change any of these labels.
- **Fix:**
  - Set label sizes in rem, or scale them with the slider.
  - On the Social Map, show names at a readable size and hide those that collide until zoomed in. Pointing at a
    person already shows their details.
- **Command:** /impeccable typeset

**[P2] Long lines of text on the reading-heavy screens.**
- **Location:** paragraphs inside `main` have no width limit, so a line runs to about 120 characters at 1200 px.
- **Most hits:** About (52), Tutorial (36), Fuel & Heating (15), Medicines (12), Hunker-Down Test (10).
- **Impact:** long lines are harder to follow, which works against 12-year-old simple, most of all in the Tutorial.
- **Fix:** add `max-width: 70ch` to running text (p and li) in cards. Tables and forms keep the full width.
- **Command:** /impeccable typeset

**[P2] Printouts do not use the two fonts.**
- **Location:**
  - Plans.svelte:286: the printed emergency plan uses Arial.
  - TestRun.svelte:275: the Hunker-Down printout uses Georgia.
  - Community.svelte:154: the household card uses the generic sans-serif.
- **Impact:** paper copies look like another app. These are the copies a household keeps in the binder.
- **Fix:** name Atkinson Hyperlegible (it is bundled) in these print styles, with Arial as the fallback.
- **Command:** /impeccable typeset

**[P2] Very long screens.**
- **Words per screen, all folds open:**
  - Skills: 8,814 words and 318 controls.
  - Tutorial: 7,409 words.
  - About: 6,184 words.
  - Fuel & Heating: 3,862 words.
  - Emergency Plans: 3,013 words and 174 controls.
  - Household: 2,979 words and 221 controls.
- **Impact:** these are a lot to take in, judged against 12-year-old simple. Folds help. A finding for the author to
  weigh, not a defect.
- **Command:** /impeccable distill (Skills and Household first)

**[P3] Link-style buttons are 22 px tall.**
- **Location:** the yellow links ("Relationships", "Tasks", "Kits ›", "Inventory ›").
- **Impact:** they are 2 px short of the 24 px minimum. Inline links are exempt, so this is polish only.
- **Command:** /impeccable polish

**[P3] Menu icons stay 16 px at large text.**
- **Location:** MenuIcon.svelte, which takes a fixed `size`. The menu words double at 200%, but the icons do not.
- **Command:** /impeccable polish

**[P3] One color pair is under 4.5:1.**
- **Pair:** the dark theme's danger red on the grey estimate box, at 3.84:1.
- **Impact:** only if a red warning ever sits inside an estimate box. Every other text pair in all 4 palettes passes
  AA.
- **Command:** /impeccable colorize

## Patterns

- One theme rule missed one HTML form, and about 41 text boxes followed. A fix in one place covers them all.
- Sizes set in px, or in SVG map units, are the only places the text-size slider does not reach: charts, the Social
  Map, and menu icons.
- No table has its own scroll box, so one wide table makes the whole screen scroll.

## What is working well

- **Names:** 0 unnamed controls across 31 screens. Every box has a visible label; no box relies on its example
  text alone.
- **Headings:** one heading 1 per screen, and no skipped heading levels.
- **Clickable elements:** no clickable divs. Every accessibility check that was switched off in the code has a
  stated reason.
- **Windows:** the custom windows (Before you begin, Where am I now, Take/Add) move focus in, keep Tab inside, close
  on Escape, and return focus.
- **Contrast:** the theme meets AA in both palettes. The high-contrast palettes are pure black and white. Ten-plus
  components have their own rules for Windows contrast themes.
- **Motion:** motion follows Windows "reduce motion" and battery saver, and is off in Emergency mode.
- **Fonts:** both fonts are bundled, and there are no remote calls.

## Recommended actions

1. **[P1] /impeccable polish:** style the untyped text boxes (theme.css:210).
2. **[P2] /impeccable adapt:** give tables their own scroll box; let the calculator keys wrap; fold the menu at
   large text.
3. **[P2] /impeccable typeset:** readable chart and Social Map labels that follow the slider; a 70ch line limit;
   Atkinson in the printouts.
4. **[P2] /impeccable distill:** Skills and Household first, only if the author agrees.
5. **[P3] /impeccable polish:** the final pass (22 px links, menu icons, the danger-on-estimate pair).

## Fixed (2026-12-15, author approved actions 1-3)

- P1: untyped and `tel` text boxes follow the theme. Checked live: 0 unstyled boxes on 28 screens at 200% text.
- P2 tables: long words wrap in cells; the widest tables scroll in their own box; the calculator keys shrink; the menu
  keeps at most 30% of the window. Checked live: no screen scrolls sideways at 200% text, nor at 720 px at 100%.
- P2 labels: chart labels and Social Map names follow the text-size slider (names were 5 px, now 14-17 px). The
  Social Map hides names that would collide until zoomed in; ring and zone names hide when they do not fit their
  band; the legend grows whole.
- P2 line length: paragraphs in screens stop at 70 characters.
- P2 printouts: the plan, Hunker-Down printout, household card and reports name Atkinson Hyperlegible, loaded before
  printing.
- 720 px and 200% text together (author approved): fields, grids and boxes shrink to the window; padding shrinks in a
  narrow window; every remaining wide table scrolls in its own box. Checked live: no screen scrolls sideways.
- Action 4, folds only (author: fold now; if more is needed, a consolidation list, each cut item merged into a fitting
  kept item, approved first). A section can start folded and stays open once opened. Household: each person starts
  folded to the name and summary line (2,979 words to 877 on opening). Skills: each skill folds to one line of who
  holds it at what level (one needing a level starts open); the Skills and hobbies library starts folded (8,814
  words to 205). Emergency mode still shows everything.
- Action 5, P3 polish: link buttons 24 px; menu icons grow with the text (18 to 36 px at 200%); red text on the grey
  estimate box uses a lighter red in the dark theme (4.9:1).
- Beta rebuilt. The author checks one printout font (Emergency Plans, Print, Microsoft Print to PDF).
