# Add-ons for Adjuvandum

Adjuvandum grows in two ways (author, 2026-12-07):

1. **Add-on packs**: files of data that a household adds in the app. Anyone can make one; no programming and no new
   version of the app is needed. A pack is data only, never a program: the app checks it, shows what it holds, and
   keeps it inside the household's encrypted data, where it goes with their backups.
2. **Contributions to the code**: changes to how the app works, made through this GitHub project under the GNU General
   Public License, version 3 or later. They reach households in a new version of the app.

There is no plug-in system for code, on purpose. Adjuvandum is fully offline and keeps every household's records
encrypted; a code add-on could break both without anyone noticing. Data can be checked; code cannot be, not well enough.

## Kinds of pack

| Kind | What it adds | Where it shows |
| --- | --- | --- |
| `stove-rows` | Rows for the stove and fuel table | Inventory › Fuel & Heating, and the stove and fuel choice on Create new entry |

This is the first kind. Others (guides, catalog rows, skills, regional plant lists) can come later, each with its
own checks; propose one in an issue ("Add-on pack idea").

## Adding a pack (households)

Inventory › Fuel & Heating › **Add-on packs** › *Add a pack from a file…*. Choose the `.json` file. The app shows the
pack's name, version, author, its rows, and its SHA-256 number, or every problem that keeps it out. If the pack's maker
published a SHA-256 number, check that the two match. Adding a pack with the same id again replaces the older version.
Removing a pack takes its rows out of the table; the app says first which of your stoves use one of them.

The app checks a pack's form, not the truth of its figures. Read who made it and where its figures come from.

## Making a stove-rows pack

Start from [`docs/add-ons/example-stove-pack.json`](add-ons/example-stove-pack.json) (one row, figures that the
built-in table already quotes). A pack is one JSON file, UTF-8, at most 1 MB and 500 rows:

```json
{
  "adjuvandum_pack": 1,
  "kind": "stove-rows",
  "id": "my-pack",
  "name": "What households will see",
  "version": "1.0",
  "author": "Your name or group",
  "about": "One or two sentences: what it adds, and why.",
  "sources": { "key": { "title": "…", "publisher": "…", "url": "…", "read": "YYYY-MM-DD" } },
  "rows": [ { "id": "row-id", "group": "standard", "name": "…", "fuel_type": "Propane", "stoves": "…",
              "unit_family": "weight", "indoor": { "text": "…", "source": "key" } } ]
}
```

### The rules the app checks

- **Every figure has a named source.** Each statement is `{ "text": "…", "source": "key" }`, and `key` is listed under
  `sources` with its title, publisher and the date you read it. Every listed source is used. Never write a figure
  from memory.
- **Every row says what its source says about indoor use** (`indoor`). Carbon monoxide kills; add `hazards` too.
- **Ids** (`id` of the pack, of each row, and source keys): 1 to 60 small letters, digits, `-` or `_`. In the app a
  row becomes `pack-id/row-id`, so a pack can never replace a built-in row or another pack's.
- **`group`**: `standard`, `lesser` (lesser-known) or `homestead` (survivalist and homestead fuels).
- **`fuel_type`**: one the product form offers: Gasoline, Diesel, Propane, Kerosene, Butane, Isobutane blend, White
  gas, Charcoal, Alcohol, Solid fuel tablets, Wood, Wood pellets, Corn, Coal, Biodiesel, Heating oil, Vegetable oil,
  Biogas, Other; or `null` for a stove that burns nothing (a solar cooker). A new fuel type is a change to the code:
  open an issue.
- **`unit_family`**: `weight` or `volume` when it burns fuel; left out when it doesn't.

### Optional fields

All are statements with a source, as above:

| Field | What it holds |
| --- | --- |
| `energy` (list) | Energy in the fuel |
| `heat` (list) | Energy as a number, for the app's arithmetic: `{ "btu": 131675, "per": "gal", "text": "131,675 Btu a gallon", "source": "key" }`, `per` is `lb` or `gal`, and the source is one an `energy` statement names. With it the app turns a heater's Btu an hour into fuel an hour and a container's size into hours. |
| `efficiency` (list) | Share of the fuel's heat that reaches the pot |
| `burner` | Burner output |
| `fill` | Burn time on one fill: adds `"amount"`, `"unit"`, `"minutes"` (the app estimates fuel per meal from it) |
| `boil` (list) | Boil time and fuel per liter, in words |
| `per_liter` | Fuel to boil one liter: adds `"amount"` and `"unit"` (the app estimates fuel per meal from it) |
| `bulk` | Bulk and ash |
| `cold` | Cold weather and altitude |
| `storage` | Storage life of the fuel |
| `hazards` (list) | Hazards |

Units: weight `g`, `oz`, `lb`, `kg`; volume `ml`, `fl oz`, `L`, `gal`. A blank is better than a guess: leave out what
no source gives.

### Sharing a pack

Post it in the project's Discussions under **Add-on packs**, or attach it to an issue made with the "Add-on pack" form,
with its SHA-256 number (Windows: `certutil -hashfile my-pack.json SHA256`). A pack that many households find
sound may be folded into the built-in table in a later version, with credit.
