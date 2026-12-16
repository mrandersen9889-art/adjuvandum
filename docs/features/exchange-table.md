# Feature: The Exchange Table (household-to-household exchange window)

**Belongs to:** Phase 9, Community layer (see "Community layer (decided)" in `docs/spec.md`).
**Depends on:**
- Phase 1: inventory and typed links.
- Phase 3: compassion budget and reminders.
- Phase 5: Human Capital and Relationships.
- Phase 6: Test Run engine, used for impact previews.

**Visual reference:** `docs/features/exchange-table-reference.png` is a screenshot of a strategy game's diplomacy screen. Use it for **layout only**. Copy no artwork, portraits, fonts, wording or branding from it. Every visual must be original and use Adjuvandum's own theme.

---

## 1. Purpose

The Exchange Table is where two paired households prepare, discuss and record an exchange of goods, skills, services, loans and standing agreements. It works like sitting down at a table together. Each side discloses what it is willing to discuss, places offers on the table, adjusts them, and both agree. The agreed exchange then updates inventory, reminders and the shared aid ledger automatically.

The table is neighborly, not commercial. It shows **no prices, values, scores or running balances**. This follows the decided aid-ledger rule: a shared log with no balances.

## 2. Rules carried over from the existing spec (do not change)

1. **Paired households only.** A household can open a table only with a household it has paired with in person (six-word fingerprint, QR code, or matching six-digit number). Every message is signed and checked, and an unverified or altered exchange is rejected.
2. **Nothing is disclosed by default.** The other household sees only what this household has put on its **Offer List** or **Needs List** for them, plus the coverage and have/need levels already allowed by its sharing settings.
3. **Inventory is never sent wholesale.** The full inventory appears only on the owner's own screen. A specific item, with a quantity, is sent only when the household deliberately places it on the Offer List or the table for this exchange. Storage locations are never sent.
4. **Heads of household approve.** Only a head of household can propose, accept or complete an exchange, matching the compassion-budget approval rule. The table is hidden in kids' mode.
5. **Compassion budget protections.**
   - The table warns when a gift or exchange would push a category below its 3-month floor.
   - It also warns when it would dip into the 10% reserve.
   - Allowances are recalculated from live days-left, as already decided.
   - A warning does not block the exchange; it asks for a recorded reason, the same way snoozes are handled.
6. **Ways to connect:**
   - **Live**, over local Wi-Fi or Bluetooth when both households are present, each on its own device.
   - **One device**, when both households sit at one computer (see section 5).
   - **Asynchronously**, by an encrypted file or QR code, when apart.
   
   Wi-Fi and Bluetooth run only while a table is open.
7. **Shared data expiry.** Disclosed lists go stale after 30 days and are removed after 90 unless refreshed. Completed exchanges remain in both households' ledgers.

## 3. Screen layout

The screen has five regions, adapted from the reference screenshot.

```
+------------------+-------------------------------+------------------+
| THEY HAVE        |   OTHER HOUSEHOLD CARD        | YOU HAVE         |
| (what they chose |   emblem / name / verified    | (your inventory, |
|  to disclose)    |   last exchange / their needs |  local only)     |
|  > Goods         |                               |  > Goods         |
|  > Skills        |                               |  > Skills        |
|  > Services      |                               |  > Services      |
|  > Loans         |                               |  > Loans         |
|  > Agreements    |                               |  > Agreements    |
|  > Information   |                               |  > Information   |
+------------------+-------------------------------+------------------+
| THEY OFFER       |   CONVERSATION / ACTIONS      | YOU OFFER        |
| (on the table)   |   status line + choices       | (on the table)   |
| [Clear table]    |   impact preview              | [Clear table]    |
+------------------+-------------------------------+------------------+
```

### 3.1 Left upper panel: "They have"

This is a tree of what the other household has disclosed, grouped into the six tradeable kinds in section 4.
- Each entry shows its name, an amount band or quantity (if they shared one), and a short note.
- Their **Needs List** appears as a separate branch, "They need", with each need marked by a ▲ icon.
- Anything marked stale (older than 30 days) shows a "STALE" tag and the date it was shared.

### 3.2 Right upper panel: "You have"

This is the household's own inventory, grouped the same way and filtered to items marked tradeable.
- Each line shows quantity, days of coverage, and an icon-and-word status cue (●&nbsp;OK, ▲&nbsp;LOW, ■&nbsp;OUT).
- Items that may not be offered appear greyed out with a lock icon and the reason (see section 6).
- Items under a reserve floor appear in amber with "RESERVE".

### 3.3 Center upper: household card

Where the reference shows a leader's portrait, show the other household's own card:
- **Emblem:** a photo or initials emblem the household chose. There are no game-style portraits.
- **Name and identity:** the household name, its six-word fingerprint, and a **VERIFIED** badge if paired.
- **Relationship:** relationship type, linked to their Human Capital and Relationships record, and the date of the last exchange.
- **Availability:** their availability for the scenario currently selected, if any.
- **Mood indicator:** in place of the reference's mood, show a neutral status: "Draft", "Proposed by you", "Proposed by them", "Countered", "Agreed", "Completed".

### 3.4 Bottom left and right: "They offer" and "You offer"

These are the items on the table.
- Each line shows its kind, the item, its quantity or terms, and any return date (for loans) or term (for agreements).
- **Moving items on and off the table:** double-click, or press Enter, moves an item from an upper panel onto the table. Delete or Backspace removes it.
- **Clear table:** each side has its own button, which empties that side only.
- **Requests:** a household may place the other household's disclosed items in "They offer" as a request. These lines show "REQUESTED" until the other side confirms them.

### 3.5 Bottom center: conversation and actions

- **Status line:** a single sentence, such as "Proposal sent. Waiting for the Smiths." or "They changed the water quantity from 10 to 6 gallons."
- **Action list** (keyboard-selectable):
  - "Propose this exchange"
  - "Ask what they need for this"
  - "Make it a gift"
  - "Counter"
  - "Accept"
  - "Decline"
  - "Save as draft"
  - "Leave the table"
- **Impact preview:** before you propose or accept, the table runs the Phase 6 engine for the household's top-ranked scenario and shows the before and after. For example: "Water coverage: 21 → 18 days. Still above goal." Use the same three-part status cues.

### 3.6 Theme

- Dark tactical theme with amber accent, stencil-style panel headers and the body font, as in the "User interface and aesthetics" section.
- Panel frames may echo the reference's framed-panel look, but must be drawn as original plain borders and fills.
- Red is used only for blocked items and warnings.
- Lively motion is allowed in everyday mode, for example items sliding onto the table. Motion stops under Windows reduce-motion or battery saver, and in emergency mode.

## 4. Tradeable kinds (replacing the reference's game categories)

| Kind | Examples | Records created when completed |
| --- | --- | --- |
| Goods | Water, canned food, fuel, seeds, firewood, batteries | Inventory decreases for the giver and a new or updated item for the receiver (with expiry carried over); ledger entry |
| Skills (teaching) | "Teach canning", "Teach chainsaw maintenance" | Teaching session reminder for both; on completion, a practice-log entry and possible skill-level change |
| Services (labor) | "Help repair roof", "Two days of garden work" | Scheduled task and reminder for both; ledger entry on completion |
| Loans | Generator, tiller, pressure canner, ladder | Item marked "On loan to …" with a return date; return reminder for both; ledger entry when returned |
| Agreements | "Check on each other during any outage over 24 hours", "Share well water in a boil order" | A standing agreement with a term (for example 12 months) and renewal reminder; shown in both households' Human Capital records and used by Test Run as an extra pathway |
| Information | Contact details, a meeting point, a radio channel, a reference guide | Record copied to the receiver's Relationships or Reference Library; stays subject to sharing rules |

A one-sided exchange, with items on only one side, is a **gift**. Gifts count against the compassion budget and appear in its full record.

## 5. Preparing before the meeting

The user wants to prepare what to share in advance of a meeting.

- **Prepare mode:** open a table with a paired household while apart. Stage the Offer List, the Needs List and a draft "You offer" side. Add private notes visible only to your household, for example "Willing to go up to 10 gallons if they can help with the roof."
- **Pre-share (optional):** send the household's Offer List and Needs List ahead of time by file or QR code, so the other household can prepare too.
- **Meeting mode:** at the meeting, open the saved draft. Either connect live, with each household on its own device and the table synced, or use **one device** with both households present: both sign in, and each side's "You have" panel is hidden while the other household is acting.
- **Saving and resuming:** a draft can be saved at any point and resumed later. Every change is kept in the exchange's history: who changed what, and when.

## 6. Items that are locked or flagged

These rules protect the household and keep exchanges within the law.

| Item | Rule |
| --- | --- |
| Prescription medicines | **Locked.** Prescription drugs may not be given to another person. Show: "Prescription items cannot be exchanged." |
| Firearms and ammunition (Category 5) | **Off by default.** Turning them on requires a head-of-household setting and shows a notice that transfer laws vary by state and must be checked. No automation of transfers. |
| Foraged wild mushrooms and wild plants | **Locked** unless the item record shows the identification checklist complete. Even then, show the look-alike warning on both sides. Carrot-family plants are always locked. |
| Over-the-counter medicine, herbal remedies | Allowed. Show expiry date, cautions and "Avoid for" text from the catalog on both sides. |
| Food | Allowed. Show expiry or best-by date and storage needs. Home-canned goods show the canning date and method. |
| Child-safety-linked items (chemicals, fuels) | Allowed; the receiving household sees the safety note. |

## 7. Completing an exchange

1. Both heads of household choose **Accept**.
   - **Live:** both screens show the same six-digit number to confirm.
   - **Asynchronous:** the accepting household signs, and the proposer confirms on import.
2. The agreed exchange is **frozen** as a signed record, holding both sides' lines, the date, and both household IDs.
3. Status becomes **Agreed**. Handover happens in person.
4. Each side marks **Handed over** for its lines. Partial handover is allowed and shown line by line.
5. When all lines are handed over, status becomes **Completed**. Then:
   - Inventory updates.
   - Loans, services, teaching and agreements create their reminders.
   - Both ledgers receive the entry: what, when, and for whom, with no balances.
   - The after-action review offers an optional short note.
6. **Cancelling** is allowed before Completed, with a reason. A cancelled record stays in history.

## 8. Emergency mode version

In emergency mode the table becomes a terminal-style text screen with the same five regions as stacked text blocks:
- They have.
- Household card (one line).
- You have.
- On the table.
- Actions (numbered).

There are no images or animation, and every action works from the keyboard. The impact preview is one line.

## 9. Data model additions

- **Exchange:** id; both household IDs; mode (prepare, live, one-device, async); status (draft, proposed, countered, agreed, completed, cancelled, declined); created and updated dates; private notes (per household, never sent); signature records; history log.
- **ExchangeLine:** id; exchange id; side (theirs, ours); kind (good, skill, service, loan, agreement, information); item or record link; quantity and unit; terms text; return date or term; requested flag; handed-over flag and date.
- **OfferList and NeedsList:** per household, per paired household. Entries hold kind, item link, amount band or quantity, note, and shared-on date. They follow the expiry rules.
- **Agreement:** a standing record linked to both households, with a term and renewal date. It is a pathway for Test Run.
- **Links:** every line links both ways to its inventory item, person, skill, reminder and ledger entry, using the existing typed links.

## 10. Accessibility

- Full keyboard use:
  - Tab or Shift+Tab moves between the six panels, and arrow keys move within a tree.
  - Enter places an item on the table, and Delete removes it.
  - Ctrl+Enter proposes.
- Every panel, line and action has a Windows Narrator label. Status changes are announced.
- Text-size slider and high-contrast mode apply. The layout reflows to a stacked single column at large text sizes.

## 11. Done when

- [ ] Two paired test households complete a live exchange over local Wi-Fi, and another by file. Both ledgers show matching entries, with no balances anywhere.
- [ ] An unpaired household cannot open a table, and an altered exchange file is rejected.
- [ ] Nothing beyond the Offer List, Needs List and permitted coverage levels ever appears in an export (verified by inspecting the exchange file).
- [ ] Giving below the 3-month floor shows a warning and records the reason.
- [ ] The impact preview's before-and-after figures match a Test Run done by hand.
- [ ] Prescription items and carrot-family plants cannot be placed on the table. Firearms stay hidden until the setting is enabled.
- [ ] A loan creates return reminders on both sides. An agreement appears as a Test Run pathway.
- [ ] One-device meeting mode hides each side's "You have" panel during the other side's turn.
- [ ] The whole flow works by keyboard alone and is read correctly by Narrator. The emergency-mode version works.

---

## 12. Decisions (2026-11-29): these override the sections above where they differ

1. **What is shared by default** (§2.2): the basics come pre-ticked and every box stays the household's to change
   (decided 2026-11-25); Prepare a visit starts all ticked.
2. **Answering** (§3.5, §7): items are answered one by one while talking (yes, no, talk it over). The whole table
   is then proposed, countered and accepted at **Seal and part**, where both screens show the same six-digit number.
   One head at the table may accept prepared items; a **big item** waits for the other head: anything not on the
   prepared list, and any loan longer than 30 days.
3. **Inventory** (§7): each line leaves stock when it is marked **Handed over**, line by line.
4. **The receiver** (§4 Goods): marking a line Arrived offers "Add to our inventory?", filled in with the name,
   category, amount and expiry; the location is chosen at home (locations never cross).
5. **Own devices only** (§2.6, §5): there is **no one-device mode**. Each household brings its own computer.
6. **Live only** (§2.6, §5): the Table is not carried by file or QR code, and there is no pre-sharing while apart.
   The courier stick and QR codes keep the snapshot swap of news under "Other ways".
7. **No Agreements kind** (§4, §9): five kinds remain: Goods, Skills (teaching), Services (labor), Loans, Information.
   Test Run is unchanged.
8. **Impact preview** (§3.5): the scenario last run in Test Run, otherwise the most likely one.
9. **No "tradeable" flag** (§3.2): everything is shown; what §6 forbids is greyed with a lock and the reason.
10. **No emblem** (§3.3): the card shows the household's name, VERIFIED, relationship, last exchange and status.
11. **Names:** the window is **The Table**; buttons **Prepare for a visit** and **Go to the Table**; leaving is
    **Seal and part** when something is on the table, otherwise **Leave without sealing**.
12. **Done when** (§11), revised:
    - Two paired test households complete two live exchanges over local Wi-Fi (one with a loan, one a gift).
      Both ledgers show matching entries, with no balances anywhere.
    - An unpaired household cannot open a table, and an altered message on the live link is rejected and the
      Table says so.
    - A test captures every sealed message that crosses the Table and finds nothing beyond what was shared or
      placed on the table.
    - Giving below the 3-month floor shows a warning and records the reason.
    - The impact preview's before-and-after figures match a Test Run done by hand.
    - Prescription items and carrot-family plants cannot be placed on the table. Firearms stay hidden until the
      setting is enabled.
    - A loan creates return reminders on both sides.
    - The whole flow works by keyboard alone and is read correctly by Narrator. The emergency-mode version works.

## 13. Built (2026-11-29)

Where each "Done when" check (as revised in §12) is proved:

| Check | Proof |
| --- | --- |
| Two live exchanges over Wi-Fi (a loan, a gift); both ledgers match; no balances | `nearby::tests::two_live_exchanges_a_loan_and_a_gift_leave_matching_ledgers` (two households over the local network) |
| An unpaired household cannot open a table | `table_tests::only_a_paired_household_can_open_a_table`; `tests/community.test.ts` (Go to the Table) |
| An altered message is refused and the Table says so | `nearby::tests::an_altered_message_at_the_table_is_refused_and_shown`; `table_tests::an_altered_message_is_refused`; `tests/table.test.ts` |
| Every sealed message carries nothing beyond what was shared or placed | the two-exchanges test opens every message that crossed and looks for locations, inventory ids, on-hand counts and the private reason |
| Giving below the 3-month floor warns and records the reason | `table_tests::giving_below_the_floor_warns_and_the_reason_is_recorded`; `tests/table.test.ts` |
| The impact preview matches a Test Run done by hand | `table_tests::the_impact_preview_matches_a_test_run_done_by_hand` |
| Prescription items and carrot-family plants cannot be placed; firearms hidden until enabled | `table_tests::prescriptions_and_carrot_family_plants_never_go_on_the_table`, `firearms_stay_hidden_until_the_heads_turn_them_on` |
| A loan reminds both sides | the two-exchanges test (attention on both computers, ten days on) |
| Keyboard alone, Narrator labels, emergency version | `tests/table.test.ts` (arrows, Enter, Delete, Ctrl+Enter, number keys; axe checks; the text screen) |

Not built here (and why):
- **Bluetooth:** waits for the second laptop; the Table uses the same connection code, so it slots in underneath.
- **Several households at one table (seats):** step 5 of the build order, after Bluetooth.
- **Kids' mode** does not exist yet (Phase 10); the Table will be hidden there when it does.
- **A practice-log entry on a lesson:** the record does not know which person learned; the lesson goes into both
  ledgers as "Practiced together", and either household can log the practice from the person's page.
- **Information lines** are kept with the exchange record; they are not copied into Relationships, because a
  person's details are kept only with their consent (spec, Human Capital and Relationships).

## 14. Seal and part in one step (decided 2026-11-30)

After the first two-laptop hand-test (stock did not drop until each line was marked handed over on
Records › Exchanges), the author decided, replacing §12 item 3:

1. **Seal and part hands over today's lines at once.** A confirmation window first shows the terms:
   *Handed over today* (with how our stock changes, "3 → 2 on hand") and *Owed later* (work and lessons,
   goods with a later date, loans coming back). A good with no later date is today's; a loan is handed
   over today and comes back later; work and lessons are always later. (`exchange::seal_plan`, `seal`.)
2. **Received goods go into the inventory at "Just received (to put away)"**, one place made the first
   time. Inventory › Just received (its own view, with a banner) asks for each one's name, category,
   amount, dates and the place it is kept, then finishes the quick save and moves it there
   (`exchange::received`, `put_away`). The "!" window reminds until nothing waits.
3. **Loans** leave on-hand stock at sealing and show as on loan until marked returned (unchanged).
4. **Records › Exchanges** is the receipt, with *Still owed* at the top: only what is left, marked
   *Done* or *Handed over* when it happens.

Proof: `table_tests::seal_and_part_hands_over_today_and_received_goods_wait_to_be_put_away`;
`tests/table.test.ts` (the seal window, Records, Inventory › Just received).
5. **Mistakes can be fixed** (same day): before accepting, each household can *Change* (same line id,
   answers and any proposal start over) or *Take back* its own lines; "Clear table" became *Take back
   everything we offer* / *Take back all our requests*. After accepting and until anything is handed over,
   either household can *Reopen to change something* (`Msg::Reopen`): the agreement and its saved record
   are withdrawn on both computers (`exchange::withdraw`), and the next agreement has its own number.
   Proof: `table_tests::an_agreed_table_reopens_to_change_a_line_until_something_is_handed_over`.
