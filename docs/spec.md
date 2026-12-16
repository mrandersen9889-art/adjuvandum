# Adjuvandum — Household Inventory & Preparedness App Spec

Nov 13, 2026 · @Jimbo

**Status: final design, November 16, 2026.** Every section is decided. The phased build plan for Claude Code is at the end of this document.

## Name and About (decided)

**The app is named Adjuvandum.** The name comes from the Latin verse of Psalm 69:2 (Vulgate numbering; Psalm 70:1 in Hebrew-based numbering): *Deus, in adiutorium meum intende; Domine, ad adiuvandum me festina* — "O God, come to my assistance; O Lord, make haste to help me." *Adjuvandum* means "to help" (literally, toward being helped). The verse is a well-known prayer in times of trouble, and it opens each hour of the Liturgy of the Hours.

**About screen.** Reached from Settings and from the app menu; also shown on first launch. It holds:

- The name, the verse in Latin and English, and a short account of its origin and why it was chosen.
- The app's purpose in a sentence or two (to be written with the user during the build).
- **Principles:** a separate heading defining the four principles that undergird the app: (1) Systems Thinking, (2) Robustness, (3) Antifragility, (4) Communitarianism through a Distributist and Catholic Social Teaching lens. Added November 17, 2026.
- Version number, build date, and a note that the app is fully offline and keeps all data on this device.
- Credits and licenses for bundled fonts and libraries.

The About screen also appears in emergency mode as a single plain-text line with the verse. The full wording of the origin and purpose is to be settled with the user in Claude Code.

## Purpose and scope

An offline desktop app that tracks household inventory and measures how long the household can sustain itself in a disruption. It is built by Claude Code as a full build, with the structure explained along the way.

- **Users:** one household, one Windows laptop for now; sync-ready for more devices later.
- **Hazards planned for:** weather disruptions, infrastructure and utility outages, job loss and economic panic, pandemic, domestic and geopolitical conflict.
- **Dual purpose:** reliable in a real emergency, and a way to exercise the household's readiness in ordinary times.

**The eight categories**

1. Food and Water
2. Medicine and Medical Supplies (includes Supplements)
3. Utilities (includes cooking fuel)
4. Knowledge Base and Tools (physical items only)
5. Weapons and Ammo
6. Communications
7. Baby and Child Supplies (infant formula and baby food live in Food and Water, tagged "infant")
8. General Household Items

**Added:** Category 9, Morale and Enrichment (non-survival books, board games, instruments, art supplies, children's schooling materials).

Each category has its own subcategories and its own fields. The in-app reference library (first aid, family plan, shutoffs) is a separate section, not part of Category 4.

## Platform and architecture

A conventional desktop window built with Tauri (Rust core, web-style interface), storing everything in one local SQLite database.

| Decision | Choice |
| --- | --- |
| Primary device | Windows laptop; macOS and Linux possible from the same code |
| App type | Native desktop app (Tauri), fully offline |
| Database | SQLite, single file |
| Build tool | Claude Code on Windows; it installs the Rust toolchain |
| Energy priority | Maximum battery life |
| Emergency mode | One-tap, terminal-style view inside the same window: checklists, contacts, plan |
| Usability | Usable by anyone in the household with no setup or training |

**Energy rules**

- Dark theme by default; no animations.
- No background processes, no polling, no timers while idle.
- Reminders are computed only when the app opens (see Readiness scoring and the open-time digest).

**Exports**

- CSV: UTF-8, ISO dates (2026-11-13), plain numbers. One format opens in Excel, Apple Numbers and Python (pandas) with no per-platform versions.
- PDF for printable reports.

## Security and backups

The whole database is encrypted, unlocked by a PIN of at least 8 digits, with a printed recovery key as the only fallback.

- **Encryption:** entire database (SQLCipher), including firearms records and storage locations.
- **PIN:** 8+ digits, run through a slow key-derivation function so a stolen file resists guessing.
- **Recovery key:** generated and printed during first-time setup; kept in a safe place. Lose both PIN and key and the data, backups included, cannot be recovered.
- **Session-close backup:** on exit, an encrypted copy of the database goes to a backup folder; the last several copies are kept.
- **CSV and PDF:** created only on request, because they are readable outside the app.

## Data model foundations

Five structural decisions are fixed now because they are expensive to change later.

1. **Product (catalog entry) vs. lot.** A product is what something is: brand, product name, size, category, nutrition or specs. A lot is one purchase of it: quantity, location, date acquired, expiration, cost. First-in, first-out rotation and thousands of records depend on this split.
2. **Category templates are data, not code.** Each category and subcategory defines its own fields, so a new subcategory (for example ".410 slugs") needs no programming.
3. **Locations form a tree.** Home › Basement › Shelf B › Bin 3; Vehicle › Trunk kit.
4. **Sync-ready records.** Every row has a unique ID, a last-modified time and a change history; deletions are marked, not erased. This is the groundwork for later Wi-Fi or Bluetooth sync between devices and platforms.
5. **Every stock reduction records a reason:** used, donated, spoiled or expired. This feeds waste and usage-rate reports and the compassion budget.

**Fields every product carries:** name, brand (optional), size, category and subcategory, unit, condition, notes, minimum on hand (reorder point), optional photo.

**Fields every lot carries:** quantity, location, date acquired, expiration with date type (best-by or use-by), cost (optional).

## Entry workflow features

Entry starts from a "Create New Entry" button (no barcode scanning). These features apply to all categories; the full step-by-step flow is open topic 2.

- **Catalog recall:** typing a brand surfaces its past products and sizes; picking one fills every field, all still editable.
- **Quantity at entry:** buy 12 of the same product, enter it once with quantity 12.
- **Split at entry:** divide that quantity across locations in the same step (8 to Pantry, 4 to Basement Shelf B).
- **Shopping-trip mode:** enter store, date and receipt total once, add the purchase as a list, and the app flags any mismatch with the receipt before saving. Feeds optional cost tracking.
- **Reference food link (Food and Water only):** an optional step linking a product to a USDA reference food; the catalog remembers it, so it is chosen once per product.

**Create New Entry process (decided)**

1. Search first: typing a brand or product shows live autofill suggestions, your own past products first, then the curated catalog, with "New product" at the bottom.
2. Match found: all fields prefill and stay editable. New product: pick category and subcategory, then the category template's fields.
3. Quantity and lot details: expiration, date type, cost.
4. Split across locations.
5. Save. Catalog matches save directly with undo; new products show a review screen first.

**Quick save:** name, category, quantity, and location are enough to save. The entry is flagged incomplete, shows as unscored where data is missing, and appears in the open-time digest until finished.

**Sizes:** the data model is product, then size variant, then lot. Choosing a known product in a new size copies its details, asks for the new size, keeps per-serving nutrition, and recalculates per-container values. The new size is saved as a variant so it autofills next time.

**Editing a matched entry:** when a prefilled field is changed, the app asks whether to update the catalog for future entries or apply the change to this entry only.

**Stock reductions and alerts (decided)**

- Every reduction records a quantity and a reason (used, donated, spoiled, expired) and draws from the oldest lot first, with override. Donations feed the compassion budget.
- Two alert sources, stock changes and calendar checks (expirations, maintenance, drills), feed one set of alert rules and the open-time digest, ranked by urgency.
- Three alert tiers: critical (stays until resolved), warning, info.
- In Emergency mode, thresholds tighten: warnings can escalate to critical.

**Task Building (decided)**

A task is a reusable template that documents the resources an activity draws down, like a recipe or bill of materials. Running a task posts all its outflows at once: consumables are reduced from stock, and durable items log their use (hours or uses) toward wear and maintenance. Task types to define: meals and recipes, maintenance, projects, drills and routines. Test Run can use task templates to project consumption over a scenario.

- Task types: meals and recipes, maintenance, projects, drills and routines.
- Planned vs. actual: running a task prefills planned amounts; you correct them to actual use, and the variance refines the template over time.
- Recurring tasks: tasks can repeat on a schedule (for example, monthly generator test) and post their outflows when checked off.

## Household profiles

Each household member has a profile that sets their daily calorie, macro and micronutrient needs; the household total drives readiness scoring.

**Design principle:** the household profile sits above every category and informs all of them. As each category is defined, it adds whatever profile inputs it needs to score and plan for each person.

| Field | Purpose |
| --- | --- |
| Name | Identification |
| Birth date | Age is recalculated automatically; children's needs update as they grow |
| Sex | Required by every standard formula |
| Height | Calorie formula input |
| Weight | Calorie formula and protein target; the app prompts for updates on a schedule |
| Activity level | Inactive, low active, active, very active (2023 DRI categories) |
| Body-fat % (optional) | Kept for the record; not used in the energy formula |
| Blood Type | For emergency use |
| Pregnant or nursing | Raises calorie and some nutrient needs. Recorded as a due date and pre-pregnancy weight, or as breastfeeding (exclusive or partial) since the baby's birth date, so the figures update on their own as weeks pass |
| Allergies and diet restrictions | Excludes foods that the person cannot eat from their share of the score. Entered as tags |
| Medical History | Understand any possible pre-existing conditions to prepare for. Entered as tags |
| Hobbies | Interests, entered as tags; mapped through the skills library to capacities |
| Skills | The person's skills at four levels (Novice, Practiced, Proficient, Can teach): the same list as the Skills screen, editable from either |
| Head of household | Heads of household approve gifts from surplus (Compassion budget) |
| Needs ongoing care | Infirm, disabled or recovering; for plans and Test Run |
| Relationships | One relationship to each other member |

**Relationships, tags and the skills library (decided November 18, 2026)**

- **Relationships:** each pair of household members has one relationship, entered from either person; the app writes the reverse, worded by the other person's sex. Roles: Husband, Wife, Father, Mother, Son, Daughter (Spouse, Parent, Child when sex is not set), Grandparent, Grandchild, Sibling, Sibling-in-law, Other relative, and Household member (renter, boarder, caregiver, prolonged visitor, other), whose reverse is Host. An adopted child is recorded as Son or Daughter with an "adopted" note. Example: Jacob is Husband to Kaia and Father to Felix and Clara. Relationships with outside contacts (Phase 5) follow the same pattern with their own roles, such as Friend, Professional associate and Neighbor.
- **Family and those who live with us (decided 2026-11-19):** family proper is the household's ties of blood and marriage, adopted children included. Renters, boarders, caregivers and visitors who live with us are not family: their tier is Parish, town and civic, because they belong to the Church or the town. While they live under our roof they count in the household's food, water and Test Run. A stay log records when each person came to live with us and when they left; on leaving, family move to Extended family and others to Parish, town and civic, with their stays kept. Tiers, closest first: Family (the household), Extended family, Close friends, Friends, Neighbors, Parish, town and civic.
- **Tags:** allergies, diet restrictions, medical history and hobbies are tags, typed with commas. Tags already used are suggested first, then a starting list (allergies begin with the 9 major food allergens named by the FDA); a new tag that looks like an existing one asks which was meant, so duplicates don't split reports. Each field carries the note: "Use tags as needed, and choose an existing tag when one fits."
- **Skills and hobbies library** (`data/reference/skills.json`, draft until reviewed): skills and hobbies in families that follow the Knowledge Base trade tabs and more. Each entry names its ways of thinking (Howard Gardner's eight intelligences, used as a lens for strengths, not a test), the capacities it converts into in hard times, what it serves, and a Maslow tier. New skills and hobbies can always be added. Reports show who brings each capacity and which capacities nobody covers.

**Formulas (decided; revised November 17, 2026)**

- Everyone, from birth on: the Estimated Energy Requirement (EER) equations of the National Academies' *Dietary Reference Intakes for Energy* (2023; doi 10.17226/26818), Tables 5-15 to 5-19. One measured source covers infants, children, adults, pregnancy and breastfeeding. This replaces Mifflin-St Jeor × activity factor for adults (user decision).
- Activity level uses the report's four categories: Inactive, Low active, Active, Very active (they replace sedentary, light, active, heavy labor). Under age 3 no activity level is used.
- Pregnancy: the non-pregnant equation in the 1st trimester; from the 2nd trimester, the pregnancy equation (gestation week from the due date) plus energy deposition by pre-pregnancy BMI (+300 underweight, +200 normal, +150 overweight, −50 obese).
- Breastfeeding: exclusive, 0–6 months postpartum: +540 for milk production, −140 for energy mobilization; 7–12 months: +380.
- Each figure shows its likely range (± one standard error of the predicted value, Table 5-8), because the report stresses that individual needs vary; weight is then tracked over time to adjust.
- Protein from body weight; carbs and fat as percentage ranges by age (DRI macronutrient report, 2002/2005, which the 2023 energy report did not change).
- Micronutrient needs from a built-in table of recommended daily amounts by age and sex: the Dietary Reference Intakes RDA and AI values (the joint U.S.-Canadian standard, as published in Health Canada's DRI tables, including the 2011 calcium and vitamin D and the 2019 sodium and potassium updates), kept in `data/reference/dri-rda-ai.tsv` with its source. Pregnancy and breastfeeding use their own rows. Footnotes that change a need (folic acid before pregnancy, B12 over 50, iron and zinc for vegetarians, vitamin C for smokers) show beside the figure.
- **Units (decided):** the household enters and sees U.S. customary units (feet and inches, pounds, gallons, °F); the app converts to metric for the formulas. Vitamin labels in IU convert to the table's units (vitamin D 1 mcg = 40 IU; vitamin A 1 IU retinol = 0.3 mcg; vitamin E 1 mg = 1.49 IU natural or 2.22 IU synthetic), and sodium converts to salt (× 2.53).

"Body type" was replaced by activity level, because no validated calorie formula uses body type. Body-fat % remains an optional record but no longer enters the calculation.

## Category 1: Food and Water

Food and Water is fully defined: product fields, a three-part nutrition section, water and filter fields, and a built-in USDA reference table to fill gaps.

**Subcategories:** canned, dry goods, ready-to-eat meals, beverages, baby food and formula (tagged "infant"), water, filters.

**Food product fields**

- Servings per container
- Storage type: shelf-stable, refrigerated or frozen
- Water to prepare (amount per serving); needs heat (yes/no, linked to cooking fuel in Utilities)
- Allergen and diet flags; suitable for kids
- Date type: best-by or use-by, with a grace period per subcategory

**Nutrition section (per serving), in three parts**

| Part | Nutrients |
| --- | --- |
| Calories | Calories |
| Macros | Total fat (saturated, trans, monounsaturated, polyunsaturated with omega-3 \[ALA, EPA, DHA\] and omega-6 \[linoleic acid\]), cholesterol (mg), carbs (fiber, total sugars and added sugars shown within carbs), protein |
| Micros: Electrolytes | Sodium, potassium, chloride, magnesium, calcium, phosphorus |
| Micros: Immune | Vitamin A, vitamin C, vitamin E, zinc, selenium |
| Micros: B vitamins | B1 thiamin, B2 riboflavin, B3 niacin, B5 pantothenic acid, B6, B7 biotin, B9 folate (natural folate and folic acid stored separately), B12, and choline |
| Micros: Other | Iron, vitamin D, vitamin K, copper, manganese, iodine, molybdenum, chromium, fluoride |

The Micros part covers every vitamin and mineral with a DRI (30, revised 2026-11-17 from 17 after a cross-check against the DRI table and USDA). It starts collapsed and fills itself from the reference food; open it only to enter label values.

**Food entry follows the Nutrition Facts label (decided 2026-11-17):** servings per container, serving size, calories, fats, cholesterol, sodium, carbohydrate, fiber, sugars, protein, vitamin D, calcium, iron, potassium, in that order, laid out one line per nutrient. Those label lines are not repeated in the Micros part.

**Water fields:** gallons, container type, treated or untreated, date last refilled. **Filter fields:** rated gallons, gallons used so far.

**USDA reference data**

- Source: USDA FoodData Central Foundation Foods and SR Legacy, public domain (CC0), downloaded as CSV at build time and bundled; no internet needed afterward. [source](https://fdc.nal.usda.gov/download-datasets)
- Label values always override reference values; the reference fills only blanks.
- Biotin, iodine, molybdenum and fluoride are measured for few foods (1-7%), so they will often show "unknown." Chromium, chloride and added sugars are not in either USDA set: label values only.
- Newer Foundation foods report fiber under USDA nutrient 2033 instead of 1079; the converter takes either.

**Folate handling**

- Needs are measured in dietary folate equivalents (DFE), the standard unit.
- Each food and the overall score show the share from natural folate.
- Fortified grains are flagged as folic acid sources; the app warns as household folic acid nears the adult upper limit of 1,000 mcg per day. [source](https://ods.od.nih.gov/factsheets/Folate-HealthProfessional/)

## Category 2: Medicine and Medical Supplies

Medicine is defined: every entry carries a purpose and an expiration, prescriptions track refills, and herbs count as a separate natural-remedies resource.

**Subcategories:** prescription medications, over-the-counter medications, supplements, herbs and teas (all teas live here, not in Food), first aid and trauma, medical equipment (includes PPE and medical kits), dental, vision.

**Profile inputs this category adds (per person)**

- Regular medications: name, dose, frequency (drives days of supply per person and medication)
- Drug allergies (separate from food allergies)
- Medical devices used (inhaler, glasses or contacts, hearing aids, CPAP)
- Weight (already in profile) drives the children's dose chart from the label
- Medical History determines which supplies each person needs

**Fields for every product**

- Purpose (for example, ibuprofen: pain reliever / fever reducer). Over-the-counter: filled from a built-in table of common active ingredients. Prescriptions: entered by you.
- Active ingredient and strength (matches drug allergies; treats store and name brands as the same medicine)
- Form: tablet, liquid, cream, injection
- Units per package, asked once as "How many in each bottle" (on entry and on the product's planning card; author approved 2026-12-08, walk-through F12)
- Dosing from the label, adult and child
- Storage: room temperature or refrigerated (refrigerated items depend on power, linked to Utilities)
- Expiration on every lot, use-by by default

**By subcategory**

- Prescriptions: person and last fill date on the product; prescriber, pharmacy, prescription number and refills left asked once, on the Medicines screen (author approved 2026-12-08, walk-through F12). Strength and the count in each bottle are asked when a medicine is entered (F11).
- Supplements: nutrients per serving; count toward the Micros headline
- Herbs and teas: purpose and an evidence-strength tag from NIH herb reference pages; interaction warnings against household medications. Counted as a separate natural-remedies figure, never as a substitute for a specific prescription.
- Medical devices: power draw (watts), hours used per day, battery type (linked to Utilities)

**Kits:** a kit is a storage location (for example, Vehicle › Trunk kit › First aid). A commercial kit entered once by brand and product becomes a template; adding it again fills its contents and quantities. Each kit has a "should contain" checklist that flags missing or expiring items.

## Category 3: Utilities

Every Utilities item records a capacity or a rate of use, so the app can turn it into days and compare energy available against energy needed.

**Subcategories:** power, fuel, heating and cooling, lighting, cooking, sanitation.

| Subcategory | Key data |
| --- | --- |
| Power | Battery capacity (watt-hours), generator output and fuel burned per hour, solar panel watts |
| Fuel | Amount, fuel type, shelf life, date stabilizer added |
| Firewood | Species, moisture (dry, semi-dry, damp), amount (cord, face cord, rick) |
| Lighting | Brightness, hours per battery set or candle |
| Cooking | Fuel type, hours per canister, meals per canister |
| Heating and cooling | Watts or BTU per hour, fuel burned, rated safe for indoor use; includes thermal storage (sand plus heating element) |
| Sanitation | Uses per unit, scaled to household size |

**Firewood defaults:** a built-in table of heat value by common species fills in automatically and can be edited. Moisture lowers usable heat; damp wood is flagged for creosote risk.

**Profile inputs this category adds:** cold and heat sensitivity per person (sets minimum safe temperature and heating fuel need); powered medical devices come from Medicine.

**Safety link:** any fuel-burning heating, cooking or lighting item requires a tracked CO detector with a test reminder.

**Water containers** live in Food and Water. Filled containers add to stored water; empty ones add only to capacity (shown as "40 of 200 gal filled"), never to availability.

**Essential load:** you list what runs in an outage (fridge, CPAP, phone charging) with wattage and hours per day; batteries, generator fuel and solar are measured against it.

## Category 4: Knowledge Base and Tools

Tools are organized around trades, on the model of a medieval village guild network, and each tool is tagged with every trade it serves.

**Subcategories:** books and manuals, hand tools, power tools (battery type linked to Utilities), repair supplies, gardening and food production (seeds with viability by year, canning equipment).

**Trade tags:** carpentry, plumbing, electrical, metalworking, blacksmithing, masonry, leatherworking and shoemaking, textiles (spinning, weaving, sewing), pottery, barrel-making, milling and baking, brewing, candle and soap making, farming and animal care, butchery. The list is editable.

**Profile link:** each tool can name the skill it requires; the household Skills row shows who can use it.

**Trade coverage report:** for each trade, how complete the toolset is and how many household members are skilled (for example, "Blacksmithing: tools 60% complete, no one skilled").

## Category 5: Security, Weapons and Ammo

This category covers every kind of security item, from firearms to door locks, and every weapon records how it is secured because children live in the home.

**Subcategories:** firearms, ammunition, archery, knives and edged tools, non-lethal defense (pepper spray, batons), home security (locks, door and window reinforcement, cameras, alarms, motion lights, safes), protective gear (body armor, helmets, eye and ear protection).

**Firearm fields:** type, make and model, caliber, action, serial number, condition, storage location, how secured (safe, lockbox, trigger lock, cable lock), last cleaned or maintained.

**Ammo fields:** caliber or gauge, load type (FMJ, hollow point, birdshot, buckshot, slug), bullet weight, round count. Matched to firearms by caliber (for example, "9mm: 1,200 rounds across 2 pistols"); flags ammo with no matching firearm and firearms with no ammo.

**Home security fields:** coverage area, power source and battery type (linked to Utilities), last tested.

**Profile inputs:** who is trained or certified for each weapon type, through the Skills row.

**Child safety:** any weapon recorded as unsecured is flagged on the open-time digest; a recurring reminder checks that storage is still locked.

## Category 6: Communications

Communications tracks every device for sending and receiving information, plus each person's radio licenses; the communications plan itself lives in the reference library, linked from here.

**Subcategories:** two-way radios (FRS/GMRS, ham, CB), receivers (NOAA weather radio, shortwave, AM/FM), satellite communicators, phones and chargers, signaling (whistles, mirrors, flares), printed contact lists and maps.

**Fields:** type, frequency band and channels, typical range, license required, power source and battery type (linked to Utilities), hours per charge.

**Profile inputs:** radio licenses per person (GMRS, ham call sign) with expiration dates and renewal reminders; counted toward skills and certifications goals.

## Category 7: Baby and Child Supplies

Child supplies are scored from each child's profile: usage defaults by age, and a size forecast warns before stock is outgrown. Formula and baby food stay in Food and Water.

**Subcategories:** diapers and wipes, clothing and outerwear, shoes, feeding gear (bottles, nipples, sippy cups), sleep and travel gear (crib, car seat, carrier), hygiene and skin care, comfort items.

**Fields:** size, age or weight range, season (clothing), daily usage rate (consumables). Car seats also record the expiration date printed on their label.

**Profile-driven features**

- Daily usage of consumables defaults by each child's age and can be adjusted (for example, "Diapers: 18 days").
- Size forecast for diapers, clothing and shoes projects when each child moves up a size and warns against stockpiling sizes they will outgrow (for example, "40 size-3 diapers will likely be outgrown in 5 weeks").

## Category 8: General Household Items

General household items are scored by each person's usage, and clothing records fiber content because fabric determines durability and warmth. The household has no pets.

**Subcategories:** cleaning and disinfection, paper goods, personal hygiene, laundry, kitchen consumables, adult clothing and footwear, bedding and sleeping bags.

**Fields:** size (clothing), usage per person per day or week, shelf life; clothing adds fiber content and warm-when-wet; sleeping bags add temperature rating.

**Profile inputs:** each person's hygiene and paper-goods usage (for example, "Toilet paper: 34 days"), adult clothing and shoe sizes; cold-sensitive members checked against sleeping-bag ratings.

**Cross-category links**

- Plain unscented bleach adds to water purification capacity in Food and Water and carries a shelf-life date.
- Seasonal clothing and bedding count toward the warmth side of the Utilities heating plan.

## Category 9: Morale and Enrichment

Enrichment is scored by coverage, not days: each person should have activities suited to their age and interests, favoring items that need no power and that teach strategy, creativity and resource management.

**Subcategories**

- Books: fiction, nonfiction, philosophy and faith, children's
- Games: predominantly offline and power-free; tagged by genre, favoring strategy, creativity, resource management and nation-building
- Sports and physical education: team sports and solo activities, with their equipment
- Music: instruments, spare strings, reeds and parts
- Arts and crafts supplies
- Education: curricula, workbooks and school supplies by grade
- Journals and writing materials

**Fields:** age suitability, number of players, power needed, consumable or durable, genre tags, Maslow tier, skill taught.

**Education tracks**

- STEM: science, technology, engineering and mathematics by grade band.
- Classical liberal arts: the trivium (grammar, logic, rhetoric) and quadrivium (arithmetic, geometry, music, astronomy), with ancient and medieval philosophy.
- Each child's curriculum is tracked by grade; the app flags when the next grade's materials will be needed. Adults can follow either track too.

**Profile inputs:** interests (from Skills and Hobbies), each child's grade and reading level.

**Coverage scoring examples:** "Each person has at least 5 activities suited to their age and interests"; "8 group activities need no power"; "Second-grade math curriculum on hand."

## Goals (decided)

- **Stock targets by duration:** the household picks a time span; the app computes each item's target from household profiles (calories and macros, water, medications, diapers by size forecast). Targets recalculate when profiles change.
- **Milestone ladder:** 72 hours, 2 weeks, 3 months, 1 year, 5 years. Each rung is a readiness badge and a reporting checkpoint. The 5-year rung counts three things together, because few stores last that long: long-life stores (sealed grains, beans and freeze-dried food rated 20-30 years; tools, seeds and fuel by service life), rotation (shorter-life items count only if the rotation plan replaces them before expiry), and production capacity (garden and seed-saving yields, preserved harvests, water sources, foraging and livestock). The report shows the 5-year buffer as stored plus produced, and flags any category where expiry dates fall inside the horizon without a replacement plan.
- **Skill levels per person:** Novice, Practiced, Proficient, Can teach; linked to Knowledge Base trades, profile skills and Maslow tiers. "Can teach" feeds the future community layer.
- **Check-ins (decided 2026-11-19):** one rhythm for every goal, every two weeks or monthly (a household setting, every two weeks by default), counted from each goal's start date. A due check-in shows on the goal and in the opening digest until the household marks it checked in. Goals made from Test Run actions are due in 90 days and follow the same rhythm.
- **Pacing:** every goal has a target date and a monthly budget; the app spreads costs across months and warns when a goal falls behind.

* **Tier order:** lower Maslow tiers are funded and listed first, but higher-tier goals are never locked.
* **Certifications tracked with expiration reminders:** first aid, CPR and Stop the Bleed; ham and GMRS licenses; firearm safety, hunter education and concealed carry; trade and other certificates (food handler, wilderness first responder, chainsaw safety and similar).
* **Children's learning goals** (STEM, Classical Liberal Arts, Sports and PE, trades) use the same four skill levels; age-appropriate skills unlock as children grow, linked to Category 9 curriculum tracking.

## Reference library (decided)

- **Contents:** catalogs plus how-to guides per item (use, maintenance, repair, herb preparations); public-domain manuals imported at build time (U.S. Army field manuals, FEMA and Red Cross guides, extension bulletins); the household's own documents (PDFs, owner's manuals, family recipes, notes); printable one-page quick cards.
- **Finding things:** local full-text search plus cross-links; every catalog item links to its guides and every guide back to the items it needs.
- **Grid-down access:** a printed binder kept current (the app prompts a reprint when key entries change), the low-power Emergency terminal mode, and quick cards for binders and go-bags.

* **Guides:** short step-by-step summaries written from cited sources, each naming its source, with the full public-domain manual stored alongside.
* **Teaching:** each skill links to its guides, a hands-on practice checklist, and a sign-off by a household member at "Can teach" level; sign-offs move people up the four skill levels in Goals.
* **Size limit:** about 2 GB on the laptop, covering manuals, the photo library and household documents; nothing runs in the background.

**Linking inside the app (decided):** everything is one connected web of records: catalog items, stocked products, herbs and fungi, guides, manuals, quick cards, photos, skills, goals, tasks, people, locations and emergency plans. Each has a permanent ID, and links are typed:

| Link type | Example |
| --- | --- |
| Needs / used by | Salve-making guide needs beeswax, carrier oil, calendula; beeswax shows "used by" that guide |
| Substitute for | Plantain is a substitute for calendula on a minor scrape |
| Works with | Psyllium works with water |
| Look-alike of | Wild carrot is a look-alike of poison hemlock (shown side by side with photos) |
| Teaches / taught by | Infused-oil guide teaches the "Herbal preparation" skill; a person at "Can teach" signs it off |
| Source | Every rating and guide links to the source it came from |
| Stored at | Each product lot links to its storage location |
| Part of | Items link to kits, Task Building recipes and emergency plans |

- Every link works both ways automatically (backlinks), so no page is a dead end.
- Text columns that name other items today (Substitutes, Works with, Look-alike warning) become clickable links when the catalogs are imported; any name that does not match a record is flagged for review rather than silently dropped.
- Each page has a "Related" panel, a back button and a breadcrumb trail; search results open straight to the linked page.
- A link check runs after every import or edit and lists broken or missing links.
- Offline and grid-down: links work with no network; in the printed binder they become page references ("see p. 142"); in Emergency terminal mode they become numbered choices.

## Reminder cadence (decided)

- **Rotation:** one category per week on a 9-week cycle; that week's opening digest highlights it for a review of about 15 minutes.
- **Seasonal reviews, on top of the rotation:** fall heating and winter prep (firewood dryness, fuel, generator test, cold-weather gear by size); spring water and garden (water rotation, seed inventory, foraging calendar, storm and tornado kit); daylight-saving changes (smoke and CO detector, flashlight and radio batteries); each birthday (recalculate calories, clothing and shoe sizes, children's skill unlocks).
- **Delivery:** everything waits in the opening digest; the app never runs in the background.

* **Catch-up after time away:** critical items first (expired medicine, empty water), then one combined "while you were away" list; missed rotation weeks roll forward.
* **Digest size:** top 7 items (critical, then warnings, then this week's category); the rest is one tap away on a "more" page.
* **Ownership:** reminders are household-wide; everyone sees the same list.
* **Snooze:** up to 2 weeks with a short reason; critical items cannot be snoozed past 3 days. Snoozed items stay visible in reports so the readiness score stays honest.

## Compassion budget (decided)

- **Amount:** a dedicated giving reserve plus any surplus above the protected floor, shown by category.
- **Prudence floor:** giving never takes the household below a 3-month supply in any category.
- **Records:** full record of items, dates and recipients, kept inside the encrypted database and never shared with other households unless the household chooses to.
- **Kinds of giving:** near-expiry goods suggested first-in first-out, goods from surplus, skills and time (linked to "Can teach" skills), and money.

* **Reserve size:** 10% on top of stock targets for food, water, hygiene and basic medicine; it raises shopping targets accordingly.
* **In a real emergency:** the givable amount is recalculated from live days left (Test Run projection of how long the emergency may last); the dedicated reserve stays available.
* **Approval:** heads of household approve gifts from surplus; anyone can log near-expiry giving.

## Reports (decided)

Twelve reports, each one page by default, viewable on screen and exported to PDF or CSV (UTF-8, ISO dates) only on request.

| Group | Report | Shows |
| --- | --- | --- |
| Readiness | Readiness dashboard | Maslow tiers, milestone badges, days of coverage (normal and reduced rations), weak and strong points |
| Readiness | Test Run and Emergency | How long every system lasts, weak points, givable amount, what to fix first |
| Readiness | Nutrition | Headline A (calories, macros), Headline B (micros), fat quality, shelf-stable vs. power-dependent days |
| Readiness | Expiry and rotation | What expires in 30, 90 and 365 days; eat or give first; waste log |
| Planning | Shopping list | Sorted by Maslow tier and goal pace; shopping-trip mode |
| Planning | Goals and budget | Progress per goal, monthly spend vs. plan, ahead or behind |
| Planning | Skills and certifications | Per-person levels, practice sign-offs, expiring certificates |
| Planning | Compassion budget | Givable now, reserve status, giving history |
| Household | Inventory by location | What is where; audits and evacuation grab lists |
| Household | Longevity and maintenance | Longevity scores, upcoming maintenance, weakest items to upgrade |
| Household | Medicines and medical safety | Each person's medicines and supplements, the dosing schedule, children's doses from published tables, allergies and herb interaction warnings |
| Household | Emergency plans and drills | Meeting places, contacts, communications plan, drill log |

- **Trends:** a small summary snapshot is saved each month; reports show a trend line and "since last month" changes.
- **Little noise:** every report opens with exceptions only (what needs action); full detail is one tap or one extra page away.
- **Binder:** Readiness dashboard, Inventory by location, Medicines and medical safety, and Emergency plans join the grid-down binder reprint prompt.

## Systems-thinking review (decided)

The design already matches many of Meadows' ideas (Thinking in Systems): inventory is a stock with tracked inflows and outflows; stock targets create a balancing loop, like a thermostat, where the gap between target and actual drives the shopping list; the milestone ladder and giving reserve are buffers; Test Run looks for the most limiting factor; targets are absolute (computed from profiles), which guards against drift to low performance. The weaker spots are flows and rates, delays, renewable vs. non-renewable stocks, learning loops, things that matter but cannot be counted, the household's outside boundary, and relationships. Proposed additions:

| Area | Systems idea | Adopted change |
| --- | --- | --- |
| Inventory tracking | Stocks change only through flows; watch flows, not just levels | Track burn rate (actual use per week) beside the profile estimate; show net flow (in minus out) per category; days of coverage = stock divided by real burn rate |
| Inventory tracking | Look at behavior over time before acting | Stock-over-time chart per category from the monthly snapshots, so patterns (steady, sliding, boom-and-bust) are visible |
| Process mapping | Delays (noticing, deciding, delivering) cause overshoot and oscillation | Lead time per item and goal (store trip, shipping, seed-to-harvest, months to learn a skill); reorder point = burn rate x lead time + safety stock; purchases spread evenly to avoid buy-big-then-neglect cycles |
| Process mapping | Renewable stocks constrained by non-renewable ones | Tag each resource renewable (garden, seed saving, well, woodlot, skills) or non-renewable (fuel, ammunition, most medicine); show what each renewable depends on (garden needs seed, tools, water, fuel) |
| Process mapping | Reinforcing loops drive growth or collapse | Show virtuous loops (seeds saved, bigger garden, more seeds; people taught, more teachers) and vicious ones (spoilage, waste, tighter budget); flag a vicious loop when waste rises two months running |
| Emergency preparedness | The most limiting input sets the outcome, and fixing it reveals the next limit | Test Run lists limits in order: "water runs out on day 19; after fixing it, heat is next on day 31" |
| Emergency preparedness | Resilience comes from redundancy, diversity and independent pathways | A Pathways view per need (water, heat, light, food, medicine, communication): every independent way it is met (stored, produced, skill, community, grid), with a resilience score that drops when a need hangs on a single pathway or on the grid |
| Emergency preparedness | Balancing loops must be strong enough and kept even when rarely used | In Emergency mode, daily use is compared with plan and rations adjust automatically; drills are kept on schedule even when nothing seems wrong |
| Emergency preparedness | Models are always wrong; show assumptions | Test Run shows a range (best, likely, worst) and lists its assumptions (household size, weather, outage length) so they can be edited. (decided 2026-11-19) The cases are fixed combinations, not choices: best = a frugal household in mild conditions; likely = a frugal household in harsh conditions; worst = heavy use in harsh conditions. Every figure has a sourced default the household can change (testrun/assumptions.rs), with numbered sources listed at the bottom of each run and briefing. |
| Learning | Self-organization: systems that learn are most resilient | After-action review after every drill, Test Run and real event (what happened, why, what changes); accepted lessons update targets, plans and guides |
| Goals | Seeking the wrong goal confuses effort with result | Reports measure results (days covered, pathways, skills able to teach), never effort (items bought, money spent); a household purpose statement sits at the top of the dashboard |
| Goals | Drift to low performance and rule beating | Any lowered target or repeated snooze is recorded and shown in reports; standards rise with the household's best performance, never fall with its worst |
| Goals | Success to the successful | No single category may take more than a set share of the monthly budget until lower Maslow tiers meet their milestone |
| Boundaries | Boundaries are man-made; the hardest problems sit at the edges | An outside-dependencies map: grid power, pharmacy, groceries, fuel delivery, internet, employer, neighbors; each with a risk level and a backup |
| Relationships | Expand the boundary of caring; information should be shared | A relationships module (extended family, neighbors, church, mutual-aid contacts): their skills, needs, contact plan and what has been exchanged; this becomes the bridge to the community layer |
| What matters | Pay attention to what is important, not just what can be counted | Short monthly check-ins on morale, health, relationships and faith or meaning, kept as notes beside the numbers |
| Leverage | The strongest levers are information, rules, goals and mindset, not just quantities | The dashboard highlights high-leverage actions first (a missing skill or pathway) ahead of low-leverage ones (buy 10 more cans) |

**Built-in trap alerts (systems archetypes):** drift to low performance (targets lowered), addiction or shifting the burden (always buying and never building skills or production; stored vs. produced ratio), success to the successful (one category hogging budget), rule beating (snoozing to keep scores green), seeking the wrong goal (spending rising while days covered stay flat), escalation and tragedy of the commons (reserved for the community layer: arms-race stockpiling and overuse of shared resources).

**Adopted (November 16, 2026).** Every change in the table above is now part of the build. New data the app keeps: burn rate and lead time per item, a reorder point, a renewable or non-renewable tag, pathways per need, outside dependencies with backups, a relationships module, after-action reviews, and monthly check-ins. Test Run and the dashboard group needs by FEMA's seven Community Lifelines (Safety and Security; Food, Water, Shelter; Health and Medical; Energy; Communications; Transportation; Hazardous Materials), so the household's pathways line up with how emergency managers judge a community.

## Principles review: robustness, antifragility and communitarianism (decided)

Adopted November 17, 2026. Four principles undergird Adjuvandum: (1) systems thinking (section above), (2) robustness, (3) antifragility, and (4) communitarianism through a distributist and Catholic social teaching lens. Each is defined on the About screen under "Principles." The changes below are part of the build.

**Resources, not only money.** Money is one expression of energy and resources, and it may stop working in a long emergency. Wherever this spec speaks of budgets, shares or investment, it means every resource the household spends: money, time and labor, attention and learning, materials, land and space, fuel and energy, and the goodwill of relationships. Reports and the barbell view show each resource separately, and still work when money is set aside entirely.

**Robustness: withstand shocks without breaking**

| Idea | Adopted change |
| --- | --- |
| Two is one, one is none | Products carry a **critical** flag and a **redundancy target** (default N+1 for critical items). Readiness flags a critical item held with no spare. |
| No single point of failure in storage | Critical stock should sit in at least two separate locations of the location tree. The app warns when one fire, flood or theft at one location would take all of it. |
| Margin of safety | Safety stock is an explicit, editable field per item, shown beside the reorder point, not hidden in the formula. |
| Simple, repairable, low-dependency | The catalog ratings (Repairability, Independence, Low upkeep) weigh more heavily in long Test Run scenarios and in upgrade suggestions. |

**Antifragility: grow stronger from stress**

| Idea | Adopted change |
| --- | --- |
| Small, regular stressors | Practice stressors (lights-off weekend, eat-from-storage week, no-car day, water-only-from-storage day) are scheduled beside drills. Each ends with an after-action review. |
| Every shock yields an upgrade | A **stress event** record (real outage, shortage, illness, drill, practice stressor) links to the changes it caused. A report shows "what we learned and changed" over time. |
| Optionality | Products carry a **uses** count (versatility). For the same cost in any resource, multi-use items rank higher. |
| Barbell across all resources | Goals, projects, garden beds and learning plans are tagged **staple** (proven, low-risk) or **experiment** (small, bounded, affordable to lose). The barbell view shows the split for each resource: most money, labor, land, materials and learning time goes to proven staples, and a small, capped share goes to experiments. The middle (moderate risk spread everywhere) is avoided. Example with money set aside: most garden beds grow proven crops, one bed trials something new. |
| Via negativa | Removing a dependency from the outside-dependencies map counts as progress, just like adding stock. |
| Skin in the game | Plans, skills and stores are tested by the household itself in drills and practice stressors, not assumed from purchases. |

**Communitarianism: neither isolated nor absorbed**

Grounded in Catholic social teaching (the dignity of the person, the family as the first society, the common good, subsidiarity, solidarity, the universal destination of goods with private property) and distributism (Chesterton, Belloc: wide ownership of productive property by families). Informed by MacIntyre, Etzioni, Sandel and Berry.

| Idea | Adopted change |
| --- | --- |
| Circles of obligation (subsidiarity) | A **circles** tree: household, extended family, neighbors, parish, town and civic. Each contact and each shared need sits in a circle. Test Run tries to meet a need at the closest capable circle first, and only then reaches outward. |
| Stewardship, not just ownership | Products and lots carry a **held for** value: household, giving reserve, or lendable. Lendable tools and skills appear to the community layer as "can lend," never as "owned by the group." |
| Productive property (distributism) | The renewable tag and the stored-vs-produced ratio favor the household owning the means of its own sustenance: garden, tools, workshop, skills. |
| Reciprocity as gift | The aid ledger records gifts and help received as gratitude and mutual awareness, never as a debt balance. |
| Guard against both errors | Two new trap alerts. **Individualism:** stock rising while giving reserve, teaching and relationships stay flat. **Collectivism:** the household leaning on the community for a need it could meet itself. |

**Phase 1 data:** critical flag, redundancy target, explicit safety stock, uses count, held for, the circles tree, stress-event records, the staple/experiment tag, and a location-dispersal check. All have defaults; none add to Quick save.

## Scenario library for Test Run (decided)

Each Test Run is grounded in a real scenario drawn from FEMA, Ready.gov, CISA, CDC/HHS, BLS and CFPB guidance, plus the 2019 Nebraska flooding record. The household cannot edit the scenario's effects, only its **duration**. Every scenario offers three agency-informed lengths (short, likely, long); "likely" is the default. Where no agency figure exists, the duration is marked as an estimate.

**How a run works.** The app switches off the systems the scenario removes (grid power, municipal water, stores, income, communications, outdoor air or garden food), then steps through the chosen duration day by day. Each day it draws down stocks at household rates, runs the cascades below, and logs the first item, skill or system to fail. The report lists failures in the order they happen ("what is tried first"), names the limiting factor, and links each failure to its substitutes, remedies and Reference Library entries. Runs are saved as snapshots, so later runs show whether the buffer grew.

**Universal baselines used by every run.**

- Water: one gallon per person per day for drinking and sanitation (Ready.gov). Hot weather and hard work can double drinking needs (CERT manual).
- Self-reliance: plan to rely on your own resources for the first three days or longer, before outside help arrives (CERT manual).
- Cold chain: a closed refrigerator holds about 4 hours; a full freezer about 48 hours, a half-full one about 24 (FoodSafety.gov / Ready.gov).
- FEMA treats any outage of 72 hours or more as long-term (Power Outage Incident Annex).

**Cascade rules.** Loss of power can trigger loss of water pressure, communications, fuel pumps, ATMs and card payments, and store closures. Loss of water triggers sanitation strain. Loss of income triggers a draw on the cash stock and pauses the compassion surplus (the 10% reserve stays). Each inventory item's "Needs" links (power, water, fuel, refrigeration) decide whether it still works during the run.

| Scenario | Durations: short / likely / long | Tried first, then later | Key agency facts | Sources |
| --- | --- | --- | --- | --- |
| Tornado | 3 days / 1 week / 4 weeks (home damaged) | First: safe room, first aid, lighting, radio. Then: power loss, cold chain, shelter repair, documents. | Most tornadoes last under 10 minutes, but high winds cut power. Plan to use supplies for at least 3 days. | Ready.gov; FEMA alert guide |
| Winter storm or blizzard | 2 days / 4 days / 2 weeks (ice-storm outage) | First: heat, carbon monoxide safety, power, frozen pipes. Then: food, medications, vehicle travel. | Storms last hours to several days and can knock out heat, power and communications. Risks: hypothermia, frostbite, CO poisoning, heart attacks, car crashes. Run generators at least 20 ft from windows. | Ready.gov; FEMA |
| Extended power outage | 1 day / 3 days / 2 weeks | First: refrigerator at hour 4, medical devices, lighting, phone charging, cash. Then: freezer at hour 24–48, water if pumps fail. | Outages can last days or weeks and disrupt water, communications, transport, stores, gas stations, ATMs and banks. | Ready.gov; FoodSafety.gov; EIA |
| Catastrophic grid-down or cyberattack | 2 weeks / 2 months / 6 months | First: everything in the outage row, plus municipal water and fuel. Then: food stores, cash, medical resupply, food production. | Defined as beyond modern experience, likely with little or no warning, possibly cyber-physical, lasting weeks to months. It cascades into water, communications, transport, healthcare and finance. | CISA / NIAC catastrophic outage study; FEMA Power Outage Incident Annex |
| Flood and water-system loss | 3 days (boil order) / 2 weeks / 3 months | First: safe drinking water, sanitation, evacuation kit, documents. Then: well testing, mold, displacement costs. | In the 2019 Nebraska flooding, six public water systems went offline, private wells were treated as possibly contaminated (boil or bleach), and flooding lasted months. | Nebraska DEE / Lincoln health dept.; NWS |
| Extreme heat | 3 days / 1 week / 3 weeks | First: cooling, drinking water (doubled), power for AC. Then: food spoilage, outdoor work limits, vulnerable members. | Heat waves are 90°F or above for 2–3+ days; heat is the deadliest weather hazard. Fans are not enough at high heat. | Ready.gov |
| Hazardous materials release | 3 hours (sealed room) / 1 day / 3 days (evacuated) | First: clean air (tape, plastic, HVAC off), radio. Then: go-bag if told to evacuate. | Seal an interior room with tape and plastic. Officials rarely advise a sealed room for more than 2–3 hours, because outside air slowly seeps in. | Ready.gov |
| Nuclear or radiological event | 24 hours / 3 days / 2 weeks | First: best shelter spot, stored water, radio. Then: garden food is off-limits, decontamination. | Get inside, stay inside, stay tuned; stay sheltered at least 24 hours unless told otherwise. Do not eat food that was outside and uncovered. | Ready.gov; FEMA alert guide |
| Pandemic | 8 weeks / 3 months / 18 months | First: medicines, hygiene supplies, childcare during school closures, income. Then: supply gaps from absenteeism. | A community outbreak lasts about 6–8 weeks; multiple waves of 2–3 months are likely; the whole event can run more than a year. School closures run up to 4 weeks (moderate) or 12 weeks (severe). | CDC / HHS pandemic planning |
| Job loss | 12 weeks / 26 weeks / 1 year | First: cash flow, fixed bills, insurance. Then: pantry draw-down (stores become the buffer), compassion surplus paused. | Median unemployment is about 12 weeks; the mean is about 23–26 weeks; about 27% are out of work 27 weeks or more. Agencies advise savings of 3–6 months of expenses. | BLS; CFPB |
| Economic panic or supply shock (runs on fuel, goods or banks) | 1 week / 3 months / 1 year (likely and long are estimates) | First: fuel, cash, whatever goods are being hoarded, price spikes. Then: rotation stalls, substitutes needed, more requests on the compassion surplus. | Colonial Pipeline, 2021: a 5–6 day shutdown. More than 1,000 stations ran dry, mostly from panic buying rather than a real shortage, and supply took several more days to recover. Lesson for the run: the panic empties shelves before the event does. | AP; NPR (May 2021) |
| Civil unrest, curfew or emergency powers (martial-law type) | 3 days / 10 days / 1 month (long is an estimate) | First: home before curfew, shopping and fuel by daylight only, communications, stores closed early or boarded. Then: medication refills, work and school travel. | Omaha, 2020: a 72-hour, 8 p.m.–6 a.m. curfew with the National Guard; lifted, then reinstated for a weekend; the state of emergency stayed in force another week; about 10 days of protests in all. Martial law has no definition in federal law, and the Insurrection Act does not impose it: troops assist civil authorities rather than replace them. | Nebraska Public Media; KMTV; The Reader; Brennan Center |

**Emergency-powers ladder.** The civil-unrest scenario comes in four variants, mildest to most severe, each chosen like a separate scenario:

1. Local state of emergency: curfew and a ban on gatherings (Omaha 2020).
2. National Guard under the governor, assisting police.
3. Federal troops under the Insurrection Act, assisting civil authorities.
4. Martial law: the military takes the place of civil government. This is rare in U.S. history (Hawaii after Pearl Harbor is the main modern case).

Each higher rung tightens the run: shorter shopping windows, checkpoints and travel limits, fewer open stores, and possible limits on communications. Duration stays the only setting the household changes.

**Omaha weighting.** The scenario picker lists the most likely local hazards first: winter storm, tornado, power outage, flood, extreme heat, then the rest. The household can reorder this list.

## Test Run SWOT (decided)

Every Test Run ends with a SWOT of the household for that scenario at the chosen duration. This becomes Report 13 and appears in both the visual view and the written briefing (PDF).

| Box | Filled automatically from |
| --- | --- |
| Strengths | Stocks and pathways that outlast the scenario; skills held at teach level; lifelines that stay green. |
| Weaknesses | Failures in the order they happened, with the day each one hit; needs that hang on a single pathway or on the grid. |
| Opportunities | People in Human Capital and Relationships who are likely available in this scenario and can close a gap; substitutes on hand; renewable production (garden, seed, well, woodlot). |
| Threats | The scenario's cascades, outside dependencies at risk (grid, pharmacy, fuel, employer), and scenario-specific pressures such as panic buying or curfew hours. |

**Actions.** Below the SWOT, the app suggests 3–5 actions ranked by leverage (fix a weakness, or lean on a strength or a person). The household approves which ones become goals or reminders; nothing is added on its own. The SWOT is saved with the run's snapshot and feeds the after-action review.

## Human Capital and Relationships (decided)

A dedicated space for the people who make the household resilient, and who might help at home in a time of trouble. It replaces the simpler relationships module from the systems-thinking review and is the bridge to the community layer.

**Who it covers.**

- Our own household: each member's skills, certifications and level (the same four skill levels), and what they can teach.
- Family and friends, near or far.
- Neighbors and church: people within walking distance, and the parish or congregation.
- Trades and professionals: electrician, mechanic, plumber, nurse, doctor, vet, farmer, ham radio operator and similar.

**Each person record holds:** relationship; skills (linked to the skills catalog, with level); tools and resources they have (truck, generator, well, chainsaw, radio); distance and travel time on foot and by car; how to reach them offline (address, radio channel, meeting point); what they may need from us; and a log of help given and received. All of it links both ways, so a skill shows who has it and a need shows who could meet it.

**Availability by scenario.** Each person carries a likely-available rating for each scenario (for example, a nurse on hospital duty in a pandemic, a Guard member deployed during unrest, someone across town unreachable after curfew). Test Run only counts on a person who is likely free and reachable in that scenario, which keeps the SWOT's Opportunities honest.

**Privacy.** Records about other people stay in the encrypted local database. Keep only what they have chosen to share. **Consent** (decided 2026-11-19) means they agree that the household may keep their contact details, skills and tools, likely availability in an emergency, and the help given each way, in the locked app, only for helping one another, and that nothing is shared outside the household without asking them first. The date they agreed is recorded; until then, keep no more than their name and how to reach them. Nothing about them leaves the device unless the community layer's sharing rules allow it and they agree.

## Community layer (decided)

Lets trusted households share selected information and help one another, entirely offline.

**Household ID.** Each installation creates a household ID with its own secret key. The ID has a name the household chooses (for example, "Smith – Elm St.") and a six-word fingerprint that people can read aloud. The key never leaves the device.

**Pairing (trust setup).** Two households pair once, in person. The default needs no camera: each reads its six-word fingerprint aloud and the other types it in. Where a webcam is available, scanning a QR code does the same job faster. When pairing over Bluetooth or local Wi-Fi, both screens show the same six-digit number and both people confirm it matches. After pairing, every exchange is checked against that pairing, so a fake or altered file is rejected.

**Ways to exchange.** All four are supported, and all are encrypted and signed:

- Encrypted file on a USB stick or SD card (works with the grid down).
- QR codes for small items: a household card, a single offer or need.
- Local Wi-Fi sync on a home or neighborhood network, with no internet.
- Bluetooth, device to device.

Wi-Fi and Bluetooth are off by default and run only while an exchange is open, which saves power and limits exposure.

**What is shared.** Nothing, until the heads of household turn on a category (skills, offers, needs, coverage, contacts) for a specific paired household. Inventory goes out at two levels only: days of coverage per FEMA lifeline (for example, water 21 days, heat 9 days), and category-level lists of what the household has extra and what it lacks. Exact items, quantities and storage locations are never shared.

**Expiry (assumed).** Shared information turns "stale" after 30 days and is removed after 90, unless a new exchange refreshes it. A household can revoke another at any time.

**Aid ledger (assumed).** A shared log of help given and received between households (what, when, for whom). Both sides see each entry. There are no running balances, so it stays neighborly rather than transactional.

**Structure (assumed).** All households are equal peers; there is no central coordinator and no single point of failure. Each household builds its own Community SWOT from what is shared with it.

**Community SWOT (assumed).** Combines the household with every household sharing with it, for the scenario being tested. It shows shared strengths, gaps no one covers, and who can fill whose gap. It also uses each person's availability for that scenario.

## User interface and aesthetics (decided)

| Area | Decision | Build notes |
| --- | --- | --- |
| Look and feel | Dark tactical | Dark slate background with amber accent. A light variant of the same theme exists for daytime use. Red is reserved for dangers and alerts. |
| Light or dark | Follow Windows | Emergency mode always switches to dark. PDFs, the binder and quick cards always print on light paper to save ink. |
| Fonts | Condensed stencil-style headings; plain sans-serif body | Both fonts bundled in the app so it works offline. The same fonts are used in PDF reports and the binder. |
| Navigation | Left sidebar plus Ctrl+K search | Sections: Dashboard, Inventory, Skills, Goals, Library, Relationships, Test Run, Reports, Settings. Every linked record opens from search or a link. |
| Density | Balanced | About 8 key columns per list; the full record opens in a side panel with its links. A column chooser is available. |
| Status cues | Color plus icon plus word | For example ▲ LOW in amber, ■ OUT in red, ● OK in green. Readable in grayscale print and for color-blind users. |
| Home screen | Readiness at a glance | Household purpose statement at the top, then days covered for each of FEMA's seven lifelines, then this week's top 7 actions and alerts, high-leverage first. |
| Test Run view | Both, switchable | Visual view (day-by-day timeline above a grid of the seven lifelines turning amber then red; click a failure to see fixes) plus a written briefing tab that exports to PDF. |
| Kids' view | Simple kids' mode | Opened from a family profile: larger tiles, pictures, their own skills and chores; no budget or settings. |
| Motion and sound | Lively in everyday mode; minimal in emergency mode | Animated charts, transitions and action sounds day to day. Emergency mode drops to simple fades and a single chime for critical items only. Animation also turns off when Windows "reduce motion" or battery saver is on. |
| Accessibility | All four | Text size slider (to about 200%), full keyboard use, high-contrast mode, and labels for Windows Narrator. |

## Emergency Plans

Emergency Plans is a top-level section, one tap from Emergency mode, with one plan per event type linked to its Test Run scenario.

1. **Plans by event:** tornado (shelter spot in the home), fire (exit routes, outside meeting spot), evacuation (meeting point outside the neighborhood, out-of-region destination, routes), shelter-in-place (sealing rooms, rationing).
2. **Roles per person**, drawn from profiles: who gets the children, go-bags, medicine, documents.
3. **Communications plan:** radio channels, check-in times, out-of-town contact, calling order.
4. **Child logistics:** school and daycare pickup arrangements and authorized pickup.
5. **Utility shutoffs:** location and required tool, linked to inventory.
6. **Printable one-page plan** for the fridge.

**Drill log:** date practiced, time taken, what went wrong; a reminder flags overdue drills. Running a scenario's Test Run walks through its plan as well as its supplies.

**Built in Phase 7 (decided 2026-11-20)**

- **Starting plans** (tornado, home fire, evacuation, shelter in place) take their steps from Ready.gov pages, cited at the bottom of the screen. Each plan is editable and is linked to the Test Run scenarios it answers. Drills repeat every 182 days by default, following Ready.gov's "practice your home fire escape plan twice each year".
- **Emergency mode is a mode of the whole app; declaring an emergency is an event (user decision 2026-11-20: "we should be able to do what is needed to respond to circumstances even in an emergency").** Ctrl+E switches the mode on and off from anywhere. While it is on, every screen stays reachable from the sidebar, an emergency banner sits over each screen, and the app is dark with no motion. Emergency home (the terminal view) is the starting screen; its Respond list leads to the screens most needed (Inventory, Household, Relationships, Giving, Library, Tasks, Emergency Plans, Test Run). Declaring an emergency on Emergency home does four things: it starts the day count, starts the ration check, raises stock and drill warnings to critical, and opens a stress event. Ending the emergency asks for the after-action review. While an emergency is in progress, the app opens in Emergency mode.
- **Two phases for sudden events (user decision):** a tornado lasts minutes, but its Test Run lengths count the aftermath. Each plan has "When it hits" steps (the event itself) and "Afterward" steps (the aftermath), both from Ready.gov. In the scenario library, tornado, flood, hazmat and nuclear say what the moment it hits looks like; tornado and flood lengths are labeled as the aftermath. In Emergency mode a sudden event opens with its "When it hits" steps. "It has passed" starts the aftermath, the day count and the ration check. Slow-building events start in the aftermath.
- **Rations (user decision):** the app compares the food logged as used with the plan, and suggests reduced rations (2/3 of energy need) when food would run out before the event is expected to end. The household confirms with one key; the app never cuts rations by itself. Water is never rationed.
- **Event times (user decision):** anything that happens at a moment shows its date and time as YYYY-MM-DD, HH:MM:SS: stock received, task runs, drills, finds, help, gifts, reviews and Test Runs. Calendar dates (expiry, birthdays, due dates) stay date-only. A backdated entry shows its date alone, since its real time is unknown.
- **Later (user decisions):**
  - A central Activity log screen, built on the change history, comes at the end with the menus and navigation discussion.
- **Bug-out (built in Phase 7; design in `docs/bugout-design.md`, user decisions 2026-11-20):**
  - **Kits** (planning, under Inventory) start with carry capacity: body weight times ability (Can't carry, Light 7.5%, Normal 15%, Strong 30%, or an exact percent), or a consenting relation's stated limit. A kit is packed from a checklist and saved once, freshest stock first, and is checked against its purpose. The start-over essentials and the vehicles (mpg, tank, half full by default) are here too.
  - **Bug out** (action, in the lower-left corner) holds the grab list in tiers: Grab first (the 5 P's), Then, and If time allows, each with who grabs it and the household's own time targets. The Evacuation test runs at 1, 3, 7 and 30 days, on foot or by vehicle; only the kits go. Go declares an Evacuation (bug out) in Emergency mode, which opens on the grab list and the evacuation plan.
  - **Every gift needs a head of household's approval** ("without approval it is theft").

## Readiness scoring

Days of supply = available ÷ household daily need, computed per nutrient; each headline is set by whichever nutrient runs out first, and that nutrient is named as the shortfall.

```latex
\text{Days}_n = \frac{\sum (\text{servings on hand} \times \text{amount of } n \text{ per serving})}{\sum_{\text{members}} \text{daily need for } n}
```

| Headline | Set by | Notes |
| --- | --- | --- |
| A: Calories and Macros | Calories, protein, total fat, carbs, fiber | Shown with the fat quality panel |
| B: Micros | All tracked micronutrients | Shows the share of food with no data for the limiting nutrient |

**Each headline is shown two ways**

- Shelf-stable days vs. days if power holds (refrigerated and frozen food counts only in the second).
- Days at normal intake vs. days at reduced rations. **Reduced rations (decided 2026-11-17): 2/3 of each household member's daily energy need**, from their profile (NASEM 2023). The household eats 2/3 as much food, so days of food at reduced rations = days at normal intake × 1.5, except where cooking fuel runs out first: a smaller meal is assumed to take no less fuel (author, 2026-12-04, "no less"), so the days that cooking fuel lasts stay the same. The other nutrients scale down with the food, and the Micros headline shows the reduced figure too. Water is never rationed: the water figure stays at full need.

**Water:** stored water days (after subtracting water needed to prepare food) and purification capacity from filters, shown separately.

**Adjustments built into the score**

- Food needing heat counts only while cooking fuel in Utilities lasts.
- Best-by items stay counted through their grace period; use-by items drop at their date.
- Each member's allergies and restrictions exclude foods from their share.

**Limit warnings (no "days" figure):** sodium, trans fat, cholesterol, folic acid.

**Fat quality panel:** saturated fat as a share of calories; omega-6 to omega-3 ratio.

**Scenarios: Test Run and Emergency**

- A scenario (for example, "7-day winter power outage") sets duration and which devices run how many hours a day.
- **Test Run:** assesses every category together without changing inventory, then reports how long each system lasts, the weakest and strongest points, and how much can be given to others without falling short.
- **Emergency:** runs the same plan live on the terminal-style screen; logged use counts stock down in real time.

**Maslow tiers organize the dashboard and Test Run report**, read bottom-up. Tiers order and emphasize; higher tiers stay visible even when lower ones fall short.

| Tier | Covers |
| --- | --- |
| 1. Physiological | Food, water, warmth, sanitation, power |
| 2. Safety | Medicine, security, shelter repair, communications |
| 3. Belonging | Family contact, shared games, compassion and giving |
| 4. Esteem | Skills, certifications, trades, meaningful work |
| 5. Self-actualization | Learning, books, music, creative work |

## Longevity scoring

Every product is rated 1–5 on five dimensions, combined into one 0–100 score for ranking; defaults come from a built-in table by type or material and can be edited.

| Dimension | Example |
| --- | --- |
| Shelf life (unused, in storage) | Honey: indefinite; gasoline: months |
| Service life (in use) | Cast iron pan: decades; nonstick: a few years |
| Repairability | Hand saw: sharpen and reuse; sealed LED lantern: discard |
| Dependency (power, fuel, batteries, parts) | Hand-crank radio: none; cordless drill: battery |
| Maintenance burden | Wool blanket: low; generator: high |

Uses: rankings within each subcategory, upgrade suggestions for the weakest items, and heavier weighting of long-lived items in long Test Run scenarios. Clothing adds fiber content and warm-when-wet to its ratings.

## Reference catalog and data sources

The app ships with a seed catalog of generic items for every category, imported at build time into the offline database; each entry records its source, and authoritative datasets are kept distinct from curated lists.

| Area | Source | Type | License |
| --- | --- | --- | --- |
| Food nutrients | [USDA FoodData Central](https://fdc.nal.usda.gov/download-datasets) | Dataset (CSV) | Public domain (CC0) |
| Food storage times (pantry, fridge, freezer) | [USDA FSIS FoodKeeper](https://catalog.data.gov/dataset/fsis-foodkeeper-data) | Dataset (JSON, XLS) | Public domain (CC0) |
| Medicine purpose and drug class | [NLM RxClass](https://rxnav.nlm.nih.gov/RxClassAPIs.html) (FDA Established Pharmacologic Class) | API | Open (ODbL) |
| Herbs: uses, evidence, cautions | [NIH NCCIH Herbs at a Glance](https://www.nccih.nih.gov/health/herbsataglance) | Fact sheets | U.S. government |
| Baseline emergency kit items | [Ready.gov Build a Kit](https://www.ready.gov/kit) | Checklist | U.S. government |
| Tools by trade, security, communications, household, enrichment | Compiled from trade references and the checklists above | Curated list | Marked "curated" |

**Longevity defaults:** food shelf life comes from FoodKeeper; non-food ratings are reasoned estimates, marked "estimate" and editable.

**Refresh:** the import is a repeatable script, so Claude Code can re-run it to pull newer releases.

**Breadth:** the curated lists are built to be nearly exhaustive. Items that do not apply today stay in the catalog marked "not active" rather than being removed. Curated imports include tools by trade, security, communications, household goods, games by genre, sports and physical education equipment, and STEM and classical liberal arts curricula by grade.

**Curated catalogs (first edition, 1,013 items):** [Knowledge Base and Tools](https://claude.ai/artifact/PQnDM1jeVHDuDKFABzEyyb), 20 tabs and 682 items; [Supplies](https://claude.ai/artifact/UsPyyXKxG7Rrfh6y1iTJQv), categories 1-3 and 5-9, 331 items. Both use the same 23 columns and import at build time as the seed catalog.

**Herbal catalog (added):** Supplies tab "2b Herbal Remedies", 95 rows: 63 herbs and spices, 24 North American wild and yard plants, and 8 dangerous plants marked in red that never count toward readiness. Every row carries where it grows and when to harvest (Plains and Midwest) and a look-alike warning; the app shows the look-alike warning before any foraged plant can be logged. Plus Knowledge Base tab "Herbal Apothecary", 36 tools and supplies. Herbal rows add five columns: Part used, Forms, Evidence strength, Cautions and interactions, Avoid for. Evidence comes from NCCIH and Natural Medicines (via RxList), not recall. Herbs never count as substitutes for prescriptions; the app checks each herb's Cautions against household medications and allergies and warns before use. Saw palmetto and goldenseal are kept as reference only (Active = No) because evidence is poor.

**Two-tier herbal knowledge (decided):** Tier 1 = clinical evidence, shown as one Combined clinical rating built from Cochrane independent reviews, WHO monographs, EU well-established use, and U.S. sources (NIH, Natural Medicines), with Asian traditional systems (Chinese medicine, Kampo, Ayurveda) recorded alongside. Every claim names its source and country of origin; where sources disagree, both views show. Tier 2 = traditional and field use: EU herbal monographs (well-established and traditional use, with minimum ages), survival-medicine literature (Joe Alton MD first; more authors to add), and field preparation methods. The app shows Tier 2 in its own panel, never blended into the Tier 1 rating. Safety follows the stricter tier. Product-quality marks (USP Verified, third-party lab tested) are recorded per stocked product, not per herb. Herbs count toward readiness only as comfort and backup, never as covering a prescription need.

**Fungi (added):** 19 rows in the herbal tab: 6 medicinal (turkey tail, reishi, chaga, lion's mane, shiitake, usnea lichen), 7 edible (morel, chicken of the woods, oyster, giant puffball, hen of the woods, chanterelle, shaggy mane and inky caps) and 6 deadly, shaded red. Fungi rows add spore print, gills or pores, what it grows on, and season. Logging a foraged mushroom requires a completed identification checklist (spore print, base dug up to check for a cup, cross-section, habitat); the app never confirms a mushroom as safe.

**Photo library (decided, built at build time):** Claude Code downloads 3-4 photos per plant and fungus (whole plant, leaf or cap, flower, fruit or underside, harvested part) from the USDA PLANTS Database, Wikimedia Commons and iNaturalist, keeping only openly licensed images and storing each photo's license and photographer for on-screen credit. Look-alike pairs show side by side. Households can add their own dated, located photos. Compressed WebP, about 40-60 MB total, stored locally and fully offline. Photos support learning but are never treated as proof of identity.

## Dependencies and open topics

Categories 2 through 8 and seven design topics remain; decisions already made create these links to later work.

**Cross-category dependencies**

| From | To | Link |
| --- | --- | --- |
| Food and Water | Utilities | Food needing heat requires a cooking-fuel field (hours or uses) |
| Food and Water | Medicine | Supplements live in Medicine but count toward the nutrient score |
| Household profiles | Reminders | Scheduled weight updates; age recalculated from birth date |
| Stock-reduction reasons | Compassion budget | Donations recorded automatically |
| Product catalog | Create New Entry | Recall, quantity, split and reference-food steps |

**Open topics, in build order**

- [x] Fields for Categories 2–8 (next: Medicine and Medical Supplies)
- [x] Create New Entry: step-by-step process map
- [x] Goals: stock targets, skills and certifications
- [x] Reference library content
- [x] Rotating reminders by category and the open-time digest
- [x] Compassion budget and prosocial use of skills
- [x] Reports: full list, with noise kept down
- [x] Reduced-ration level for the second readiness figure (2/3 of daily energy need; see Readiness)

**Planned after the household design (both now done; see their sections)**

- **Community layer:** a community is a collection of households, each with its own identifying number, that can aggregate and share data to act as a larger household. Enables both a Household SWOT analysis and a Community SWOT analysis. Every record already carries a unique ID; it will also need a household ID and per-household sharing controls for what is shared.
- **Systems thinking:** the app's design will be organized around systems thinking; context document to come.

No open items remain. The reduced-ration level was decided on 2026-11-17: 2/3 of each person's daily energy need.

## Build plan for Claude Code

**How to hand off.** Export this document as Markdown into the project as `docs/spec.md`. Export the Supplies and Knowledge Base sheets, one CSV per tab, into `data/seed/`. Then ask Claude Code to read the spec and build one phase at a time. Each phase ends with working software, automated tests, and a commit. Do not start the next phase until the current one's "done when" checks pass.

**Recommended stack** (Claude Code may substitute equivalents, but should say why):

- Tauri 2 with a Rust backend; a Svelte and TypeScript front end for a small, fast, low-power interface.
- SQLite with SQLCipher encryption; PIN to unlock plus a printed recovery key.
- Bundled open-license fonts: a condensed stencil face for headings (for example Big Shoulders Stencil) and Atkinson Hyperlegible for body text, chosen for readability.
- A light charting library (for example uPlot); PDF output from the same report templates.
- Ed25519 signing and modern authenticated encryption for community exchange; a word list for six-word fingerprints.

| Phase | Builds | Done when |
| --- | --- | --- |
| 0. Foundation | Tauri shell; encrypted database; PIN and recovery key; dark tactical theme with light variant (follows Windows); left sidebar; Ctrl+K search; text-size slider, keyboard use, high contrast, Narrator labels; CSV export. | App runs fully offline; the database file is unreadable without the PIN; every screen works by keyboard alone; Narrator reads every control. |
| 1. Inventory core | The five data structures; typed two-way links (Needs / used by, Substitute for, Works with, Look-alike of, Teaches, Source, Stored at, Part of); Create New Entry and Quick save; stock reduction; household profile and formulas; fields for Categories 1–9; seed import from `data/seed/` with a link check; burn rate, lead time, reorder point, renewable tag. | All seed rows import with zero broken links; a link added on one record appears on the other; reorder points recalculate when burn rate changes. |
| 2. Readiness and goals | Days-of-supply formulas; readiness by FEMA lifeline; goals ladder (72 hours to 5 years); four skill levels and certifications; home dashboard (purpose statement, lifelines, top 7 actions ranked by leverage); color, icon and word status cues; pathways view; outside-dependencies map. | Dashboard numbers match hand calculations on a test household; a need on a single pathway is flagged. |
| 3. Rhythm | Weekly category rotation; seasonal triggers; digest on open; snooze with a reason (recorded); task building; compassion budget (3-month floor, 10% reserve, approval by heads of household). | A month of simulated dates produces the right reminders; a repeated snooze appears in reports. |
| 4. Knowledge | Reference Library with search and links; binder export and quick cards; photo library; two-tier herbal display with look-alike warnings; mushroom ID checklist required before logging a find; practice logs. | A herb page shows both evidence tiers and its links; a fungus find cannot be saved until the checklist is complete. |
| 5. People | Human Capital and Relationships: household members and outside contacts, skills, tools, distance, offline contact, availability by scenario, help log. | Searching a skill lists every person who has it; availability changes by scenario. |
| 6. Test Run | Scenario library (12 scenarios plus the four-rung unrest ladder); day-by-day engine with cascades; limits in order; best, likely and worst range with listed assumptions; timeline and lifeline grid plus written briefing; SWOT with suggested actions; after-action review; saved snapshots. | A test household's run reproduces hand-checked failure days; the SWOT and actions appear; approved actions become goals. |
| 7. Emergency mode | Terminal-style view; automatic ration adjustment; drill scheduler and log; dark only; minimal motion and a single chime for critical items. | Switches in one keystroke and back; runs for a full battery test noticeably longer than everyday mode. |
| 8. Reports | All 13 reports on screen, PDF and CSV; monthly snapshots; stock-over-time charts; exceptions first; four key reports in the binder; trap alerts; monthly check-ins. | Every report exports to all three formats; PDFs print correctly on light paper in grayscale. |
| 9. Community | Household ID and keys; pairing (spoken fingerprint, QR, matching six-digit number); exchange by file first, then QR, local Wi-Fi, and Bluetooth; per-household, per-category sharing; coverage and have/need levels only; expiry; aid ledger; Community SWOT. | Two test machines pair and exchange; a tampered file is rejected; item details and locations never appear in an export; shared data goes stale at 30 days and is removed at 90. |
| 10. Finish | Kids' mode; lively everyday motion and sound (off under Windows reduce-motion or battery saver); installer; backup and restore drill; energy audit of idle CPU use. | A full backup restores on a clean machine; the idle app uses close to no CPU. |

**Rules for Claude Code throughout.** Keep the app fully offline (no telemetry, no update checks). Never weaken the safety gates: look-alike warnings, the mushroom checklist, the rule against foraging carrot-family plants, and "photos are never proof of identity." Ask before changing any decided item in this spec.
