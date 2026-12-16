# Bug-out design (DRAFT, under review)

Status: BUILT in Phase 7 (2026-11-20). Summarized in `spec.md` (Emergency Plans, Built in Phase 7); details here.
Sources are numbered at the bottom. Lines marked **(user)** come from the user's own decisions;
lines marked **(draft)** are my proposals with no agency source yet.

## Principles

- **Bug-out is its own section** (user, 2026-11-20). It sits beside Emergency Plans; each
  evacuation plan links to it, and it links back. Where it lives in the menus is part of the
  end-of-build menus and process-mapping discussion.
- **Many kits, each well defined** (user). Each kit kind states a purpose, a travel mode and a
  length of time. Its contents follow from those, function by function: water, food, warmth and
  shelter, light, communications, first aid and medicine, hygiene and sanitation, documents and
  cash, tools, and morale. The app checks each kit by function, so a gap reads
  "Go-bag (Clara): no water treatment", not "missing item 14".
- **Kits are storage locations.** Stock moves into a kit with the existing Move, so counts stay
  honest, nothing is counted twice, and expiry warnings already cover kit contents.
- **Re-think every year** [1]: each kit gets a yearly review, and a review whenever a person's
  profile changes, such as a child growing.

## Kit kinds

| Kit | Purpose | Mode, length | Content follows from |
| --- | --- | --- | --- |
| Personal go-bag (one per person) | Keep one person going while leaving on foot or by public transit [2] | Carried; 3 to 7 days, set per household (user; Ready.gov says "several days" [1]). The kit check shows coverage at 3 days and at 7 days | All functions, sized for one person; weight within that person's carry limit |
| Household evacuation kit | Supplies for traveling longer distances by car [2] | Vehicle; set in days | Bulk water and food, bedding, cooking, tools |
| Vehicle kit (one per vehicle) | Survive being stranded in the car [3] | Stays in the car | Ready.gov car list [3] + basic kit [1] |
| Work or get-home kit | Shelter at work 24 hours, then walk home [1] | Kept at work; 1 day | Food, water, medicine, walking shoes [1] |
| Infant and child kit | What small children need that adults' bags don't hold [1] | With a parent's bag | Formula, bottles, diapers, wipes, rash cream; books, games, puzzles [1]; comfort and sensory items (draft) |
| Medical kit | Continuity of medicine and first aid [1] | Carried by a named adult | First aid kit; prescriptions; OTC pain, anti-diarrhea, antacid, laxative; glasses and lens solution [1] |
| Documents and cash pouch | Prove identity and ownership, pay when systems are up [1] | Carried by a named adult | IDs, insurance, bank records in a waterproof container; cash [1] |
| Hygiene and sanitation kit | Prevent illness away from home [1] | Shared | Moist towelettes, garbage bags, plastic ties; soap, sanitizer, wipes; feminine and personal hygiene items [1] |
| Shelter-in-place kit | Seal a room when told not to leave [1] | Stays home | Plastic sheeting, scissors, duct tape, dust masks [1] |
| Pet kit (if any; kept as a feature for households with pets, user) | Food and water for pets; most public shelters take only service animals [2] | With the household kit | Pet food, extra water [1] |
| Start-over kit | Rebuild after losing the home | Vehicle or cache | See the essentials list below |

## Carrying

- **Carry limit per person:** a percent of body weight from the profile, adjustable per person (user).
  - Children: 15% of body weight (AAP [4]).
  - Adults: no source read yet (FM 21-18 could not be fetched). Default 15% until a source is found
    (user). Each person can raise their own; the user is content at 30% for himself (about 50 lb at 170 lb).
- **Who carries whose bag:** each person's bag can be assigned to another carrier (user). The bag's
  weight then counts against the carrier's limit, and the evacuation run flags an overloaded carrier.
  - Example: Felix's bag is carried by a parent because Felix won't wear a pack.
  - A note field records why, such as sensory reasons.
  - Clara carries her own bag once the yearly review moves it to her.
- **Other ways to move gear (draft):** a wagon, stroller, cart or bicycle can be added, each with its
  own load limit.

## Evacuation Test Run

- **What it counts:** only what's in the kits, and the vehicle if one is available. With more than one vehicle, the
  run uses the one with the best fuel economy by default (user); the household can choose another. The vehicle's fuel
  sets its range. Ready.gov: keep a half tank at all times and fill up if evacuation looks likely [2].
- **Destinations and routes:** several destinations in different directions, such as a relative, a
  friend or a motel [2]. They're picked from Relationships, with travel time at 2.4 mph walking and
  30 mph driving (already decided).
- **What it reports:**
  - days sustained
  - the first failure, with best, likely and worst cases
  - overloaded carriers
  - what to add or move between bags
  - the evacuation steps [2]: leave a note, secure the home, check neighbors who may need a ride,
    follow official routes

## "Start over" essentials (draft list, by function)

1. **Documents and cash:** as in the documents pouch [1]; also deeds, birth and baptismal
   certificates, medical records (draft).
2. **Water:** containers, a filter, a means to boil [1]; FM 21-76 water procurement [5].
3. **Fire and warmth:** matches in a waterproof container [1], a ferro rod (draft), a sleeping bag or
   warm blanket per person [1], a full change of clothes and sturdy shoes [1].
4. **Shelter:** a tarp or plastic sheeting, cordage, duct tape [1]; FM 21-76 shelters [5].
5. **Food production:** seed (open-pollinated, draft), fishing and snare kit [5], a manual can opener
   [1], a mess kit [1].
6. **Tools:** wrench or pliers [1], a fixed-blade knife, an axe or saw, a shovel, a multitool (draft).
   Every go-bag also carries basic portable tools (user): a multitool or folding knife, a small
   folding saw, cordage, duct tape (draft list).
7. **Light and communications:**
   - a flashlight, extra batteries, a whistle [1]
   - a hand-crank or battery radio with NOAA alerts [1]
   - a phone with charger and backup battery [1]
   - local maps [1]
   - paper and pencil [1]
8. **Defense:** firearms and ammunition, with the child-safety links kept (user). Lawful transport
   is the household's responsibility; the app records only what is packed and where.
9. **Knowledge:** the laptop with this app, plus a charger and power bank (user); the printed binder
   and quick cards; Beard and FM 21-76 [5] (draft picks from the Library).
10. **Medicine and first aid:** as in the medical kit [1].
11. **Hygiene and sanitation:** as in the hygiene kit [1] (user asked about hygiene).
12. **Faith and morale:** a rosary, a breviary for the Divine Office, books and games for children
    [1] (draft).

## Sources

1. Ready.gov, "Build A Kit," https://www.ready.gov/kit, updated 2026-07-01, read 2026-11-20.
2. Ready.gov, "Evacuation," https://www.ready.gov/evacuating-yourself-and-your-family, updated
   2026-03-20, read 2026-11-20.
3. Ready.gov, "Car Safety," https://www.ready.gov/car, updated 2026-03-12, read 2026-11-20.
4. American Academy of Pediatrics, "School Backpack Safety," HealthyChildren.org,
   https://www.healthychildren.org/English/safety-prevention/at-play/Pages/Backpack-Safety.aspx,
   read 2026-11-20: "Backpacks shouldn't weigh more than 15% of your child's body weight."
5. FM 21-76, *Survival* (1992), in the app's Library.

## Round 3 decisions (user, 2026-11-20)

- **Bag weight:** weigh the packed bag on a scale (one number per bag, rechecked at the yearly review);
  item weights are optional and, where entered, let the app say what to move or take out.
- **Evacuation (bug out) lengths: 1, 3, 7 and 30 days**, "from inconveniencing to life altering". The
  first scenario with four lengths; the Test Run length picker grows a fourth choice for it. 30 days
  tests the start-over kit.
- **Grab list in tiers by time to leave.** The source found so far gives two tiers, not times:
  - *Essentials, the 5 P's:* Pills (prescriptions and copies), Papers (ID, Social Security card, proof
    of residence, insurance, birth and marriage certificates, investments, wills, deeds, tax papers),
    Pets, Pictures (irreplaceable photos), Personal computers [6].
  - *Secondary:* flashlight and batteries, radio, first aid kit, eyeglasses, water, non-perishable food,
    infant and elder hygiene items, hand sanitizer, medical equipment, a change of clothes, sleeping
    bags, a backup of computer files, pet food and records [6].
  - The same five P's are reported as FEMA guidance by the press [7], but no FEMA or Ready.gov page
    listing them was found. Minute labels (5 / 15 / 60) have no agency source yet: open question.
- **Vehicles:** mpg and tank size per vehicle. Range = mpg x fuel on hand (the tank, default half full
  per Ready.gov [2], plus gas cans in inventory). The best-mpg vehicle is the evacuation default.
- **Two phases** (as for every sudden event): *When it hits* = the grab list and leaving the house;
  *Afterward* = the road and the destination, counted in the Test Run's days.

Added sources:

6. Highlands Fire Department, "What Should I Take With Me??" (evacuation kit handout; PDF created
   2011), https://highlandsfire.specialdistrict.org/files/75e0b405e/What-Should-I-Take-With-Me.pdf,
   read 2026-11-20.
7. CBS News San Francisco, "Remember The Five 'Ps' Of Wildfire Evacuations",
   https://www.cbsnews.com/sanfrancisco/news/remember-the-five-ps-of-wildfire-evacuations (secondary;
   attributes the list to FEMA).

## Round 4 decisions (user, 2026-11-20)

- **Carry capacity comes first** in the Bug-out section: each household member and each cooperating
  relation, with body weight, age and ability, and the household's total safe carry weight.
  - **Ability, four levels** (household judgments, not agency figures): Can't carry (0%), Light (half
    the default, 7.5%), Normal (15%, AAP for children [4]; adults until sourced), Strong (30%, the
    user's own figure). Any person can be given an exact percent instead.
  - **Cooperating relations** (contacts who consent) give their carry limit in pounds; their weight and
    age are not recorded.
  - Bags can be assigned to another carrier (round 2); the carrier's load includes them.
- **Inventory is tied to bug-out.** Any item can be marked for bug-out in one of two ways:
  - *Packed in a kit:* a quantity moves into the kit (a storage location) with the existing Move.
  - *Grab when leaving:* the item stays where it is and goes on the grab list.
  Everything marked appears in the Bug-out section as a list **to organize**: tier (Grab first: the 5
  P's [6]; Then: secondary items [6]; If time allows), who grabs or carries it, and the household's
  own time targets (checked against drill times).
- **Weight on every item**, shown in US units and metric (oz, lb; g, kg); liquids by volume (cups,
  quarts, gallons; mL, L). Stored metric, shown US first (standing user rule). Liquids are converted to
  weight in the background: water by default (1 kg a liter, 8.34 lb a gallon), a small sourced table
  for common liquids (fuels, oils, milk, juice, syrup), and a per-item override. A weighed bag always
  wins over the calculated sum.
- **Later (user):** a hierarchy of *Household -> Cooperations -> Community*. Cooperation between
  households is the middle layer; to be discussed with the spec's Community layer.

## Part B polish (user hand-test, built 2026-11-21)

- Test Run is now the **Hunker-Down Test**; the evacuation test is its own **Bug-Out Test** screen under Assessment.
- Documents and cash keep a clear by-hand prompt on Kits and Bug out, with the last check date; due twice a year, also on both clock-change reviews.
- Vehicles can be added from Kits or Inventory › Locations (the same record). Only gas cans kept with the vehicle (in it, a kit inside it, or a vehicle kit kept nowhere else) count; others show "could add X miles".
- Start over: Food production counts only seed, fishing and trapping gear.
- **Towns in reach** (user: the farthest sizable town in 8 directions, each clickable for coordinates and a Library book): Census 2024 Gazetteer and population estimates, offline; road miles = straight miles × 1.25 (Ballou et al. 2002, U.S. 1.20 to 1.25, the higher used). "Sizable" = 10,000 people (my choice), falling back to 2,500 (Census urban threshold).
