# Seed catalogs

The two curated catalog workbooks live here:

- `supplies.xlsx`: **Curated Catalog: Supplies** (Categories 1–3 and 5–9, plus 2b Herbal Remedies).
- `knowledge_base.xlsx`: **Curated Catalog: Knowledge Base and Tools** (Category 4: one tab per trade, plus the Herbal Apothecary).

To refresh them, open each Sheet, download it as an .xlsx file, and save it here under the same name. The next build picks up the change, and the app re-imports the catalog the next time it is unlocked. The "Dropdown options" tab that the Sheets app adds is skipped.

Each tab has one header row. The columns are:

- Category, Subcategory and Item.
- Tags (or Trade tags), Power type and Maslow tier.
- What, How used, Skill, Inputs consumed, Maintenance, Survival role, Thriving role and Hazards addressed.
- Substitutes and Works with: phrases separated by semicolons. A phrase that names exactly one catalog item becomes a typed link; others are kept as text. Run `npm run seed:report` to regenerate `docs/seed-link-report.md`.
- Five 1–5 ratings: shelf life, service life, repairability, independence and low upkeep.
- Source and Active (Yes/No).

The Herbal Remedies tab adds evidence, cautions, look-alike, foraging and fungi columns. These are kept with each entry exactly as written.
