# Walk-through, 2026-12-08: a household from setup to the end of a winter storm

Asked by the author: "login to Adjuvandum and simply do everything that a user would do in Adjuvandum in a complex
way, from creating a profile to preparing, assessing, planning for a complex emergency scenario, and then going
through the emergency to its conclusion, and providing a report at the end for any failure points you had in using
the app and trying to fix them."

**How.** The release build was run on its own data folder (`%LOCALAPPDATA%\Adjuvandum-walkthrough`; the author's
household and the development data were never opened). Claude drove the real window through WebView2's debugging
port: clicking buttons by their words and filling fields by their labels, as a person would, and reading the
screen after each step.

**The household.** The Millers of Des Moines (ZIP 50309): Jacob (38) and Kaia (36), heads of household; Felix (10,
peanut allergy); Clara (3); and Ruth (75, needs ongoing care, type 2 diabetes and high blood pressure, on metformin
twice a day and lisinopril each morning). Risk tolerance: Cautious.

**The path.** Setup (PIN, recovery key check, terms, ZIP) → Household (five profiles, risk tolerance) → Inventory
(locations; eight foods with USDA references; water and a filter; propane cylinders and tanks, kerosene; a camp
stove, an indoor propane heater and kerosene lanterns from the catalog; a CO detector; two prescriptions, a
children's medicine, a trauma kit) → Medicines (Ruth's doses) → Readiness, Lifelines, Stoves and fuel →
Hunker-Down Test (winter storm, 2 weeks) → Emergency Plans (a winter-storm plan with roles) → Relationships (a
neighbor and an out-of-town sister) → Declare emergency (winter storm) → reach the neighbor, eat supper from
stock, burn propane, give Ruth her doses → Recovery → End the emergency with an after-action review → Reports.

## Fixed (commits 9bde642 and the one after)

| # | What went wrong | Fix |
| --- | --- | --- |
| F13 | **Serious.** A weekly-use guess of 0.5 bottles of metformin became 0.5 *tablets* once 60 tablets a bottle was entered: 1,680 days of a twice-daily pill. The Health lifeline read "OK, 840 days"; Ruth had 60 and 30. | A dose schedule in Medicines sets the use rate everywhere (product page, lifelines, Hunker-Down Test); a guess is converted when the count inside changes. Now: 59 and 30 days, Health limited by lisinopril. |
| F17 | **Serious.** Hunker-Down Test: "Heat runs out on day 1: no heat source that works without the grid", beside 14 days of heating fuel in Readiness. It used an old formula (a heater's fuel an hour, typed by hand, in gallons only). | The Test counts heaters with the same fuel engine as Readiness and Stoves and fuel. |
| F25 | **Serious.** Declaring a winter storm kept the Tornado plan on Emergency home (tornado steps, "No roles set"). | The plan that answers the event is chosen whenever the event changes. |
| F26 | The banner over every screen said "No emergency declared" after declaring. | It rereads the state when an emergency is declared, ended or changes stage. |
| F15, F27 | Cautious (plan for the long length) still opened the Hunker-Down Test and the emergency on the likely 4 days. | Both start at the tolerance's length (2 weeks for Cautious). |
| F14 | The Hunker-Down Test said "most likely in Omaha first" for every household. | "a central United States order to start; move them to suit where you live". |
| F31 | Meals: canned chicken (label serving "2 oz") never reached the plate; the page threw an error (ounces offered twice). | Each unit is offered once. |
| F1 | After setup, choosing a screen in the sidebar left About in front. | Any screen choice leaves the welcome About. |
| F7 | "Not counted until their profiles are finished: Clara Miller" did not say what was missing. | "Clara Miller (needs activity level)"; reports read "Finish Kaia's profile (needs height, weight)". |
| F8 | Filter capacity "-0 gal · -0 days". | No number anywhere shows as -0. |
| F28 | Children "stay with Jacob Miller: oldest adult", though Ruth is older. | "oldest adult able to give care". |
| (12-07) | A propane heater kept as an Inventory product never counted in Readiness (the author's report). | Fixed earlier today (755a4d9) and confirmed here: heating fuel 13 to 14 days. |

## Still open, for the author

**Fuel (the author's point 1; a proposal is at the end of docs/review-2026-12.md):**
- F4: the heater's own form shows the fuel-table picker with "A heater or a light that burns it? Add it in Inventory › Stoves and fuel"; two "Fuel" lists on one form, and Power source also offers "Fuel".
- F5: the catalog's indoor propane heater arrives with Burns fuel unticked, no fuel type and no output; "Fuel burned per hour" is never worked out on the form.
- F6: the catalog's propane camp stove opens marked "Fuel", not "A stove".
- F9: a kerosene lantern with its fuel type and hours a day is "not measured… enter its Btu an hour or its fuel an hour": the person is asked for a burn rate.
- F10: kerosene used only by a lantern says "Add a stove that burns kerosene below, with the fuel one meal takes".
- F16: the Hunker-Down Test has its own "fuel-heater hours a day" beside the hours entered on the heater.
- F18: the Test counts generator fuel only from Fuel products whose unit is "gal", ignoring Fuel in each container.
- F33: eating a cooked meal takes the food from stock but no fuel.
- F34: the propane cylinder's longevity note talks about gasoline going stale.

**Medicines:**
- F11: a prescription entered in Inventory never asks its strength or tablets per bottle (the name says 500 mg); Medicines can't count days until the person finds Edit details.
- F12: Edit details asks "How many in each bottle" and "Units per package" (the same thing); prescriber, pharmacy, Rx number and refills are asked on the product and again in Medicines.

**Plans and people:**
- F22: no starter plan for the top scenario (winter storm) or a long power outage; "Add a plan" starts blank.
- F23: plan duties have no "cares for someone who needs care" or "keeps the heat and fuel".
- F29: the household is never asked who the children's parents are, so everyone falls to the oldest able adult.
- F30 (question): a winter storm starts in the aftermath phase, so on day 1 the plan shows "Afterward" and folds the "When it hits" steps (heat one room, drip faucets) behind a button. Folding was the author's decision of 2026-11-20; slow-onset events might want both open.
- F3: roles suggested for a 75-year-old who needs care include Runner and helper and Water steward.
- F24: two scales for the same question: "Would they show up?" (Yes / Likely / Unsure / No) and "Who is available" (Likely / Maybe / Unlikely).
- F35, F38: skills typed on a profile count for nothing until a level is set elsewhere, and Canning, Sewing and Woodworking are "not in the library yet".

**Smaller:**
- F2: on an empty Household screen, risk tolerance comes before "Add a household member".
- F32: in Meals, "How much" is one person's plate; easy to read as the family pot.
- F36: the Reports blurb says "Thirteen one-page reports"; there are over fifty.
- F37: After the emergency counts medicine used in bottles, so 2 tablets show as 0.0.
- F39: every report's full detail opens with the same Household strengths block, even Medicines and medical safety.
- F19: the solar figures are Omaha's (NREL), used for every household.

## What worked well

Setup, the recovery key check, and the terms read clearly. USDA food search is instant and offline. The peanut
allergy was flagged the moment peanut butter went on a plate with Felix. The fuel math, once it has a burner's
figures, is right and shows its working. The Hunker-Down Test's SWOT named the real weaknesses (no radio; a
single pathway for heat). Declaring, reaching a neighbor, logging meals and doses, recovery, and the review all
worked; the review's "What changes" became one-click goals in the After the emergency report.
