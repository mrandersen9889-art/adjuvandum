/**
 * Why each fold-up section exists (author, 2026-12-05: "for each drop down item, some type of explainer
 * why that sub-section exists in the Tutorial"). Shown under each stop's lesson on the Tutorial page and
 * in the tour bar. tests/sectionNotes.test.ts reads every screen's source and fails when a section has
 * no explainer here, so a new section needs one.
 *
 * `title` is the section's heading as it shows. A heading that changes (a person's name, a lifeline)
 * is described in words and names the file it comes from in `of`.
 */
import type { LESSONS } from './tutorial';

export interface SectionNote {
  title: string;
  why: string;
  /** For a heading that changes: the file whose cards it describes. */
  of?: string;
  /**
   * For a section that is not always there (author, 2026-12-05): when it shows, finishing
   * "Shows only when ...". The Tutorial marks such sections, so their absence isn't a puzzle.
   */
  onlyWhen?: string;
}

export type StopId = keyof typeof LESSONS;

export const SECTION_NOTES: Partial<Record<StopId, SectionNote[]>> = {
  dashboard: [
    { title: 'Today, or While you were away', of: 'DigestCard.svelte', why: 'What is due now, gathered in one place so nothing has to be remembered: tasks, expiring stock, reviews. After a week away it becomes a catch-up of what was missed.' },
    { title: 'Household purpose', why: 'The household’s own reason for preparing, in its own words. Every plan and goal is measured against it, so it stays in view.' },
    { title: 'How long, and how many ways', why: 'The quickest honest answer to “how long could we hold out?”: each of the seven FEMA lifelines in days, beside how many separate ways its needs can be met (one way is a single point of failure). Each lifeline opens on Readiness.' },
    { title: 'How we are eating', onlyWhen: 'a meal was logged on Meals in the last 7 days.', why: 'Each person’s share of their daily calories, day over day for the week, with anyone under the decided 2/3 floor named. A slow slide below 2/3 is easy to miss one meal at a time (audit D3, 2026-12-14).' },
    { title: "This week's top actions", why: 'The few things that would raise readiness most, ranked, each opening the screen that does it. It turns the assessment into work.' },
    { title: 'Trap alerts', onlyWhen: 'the household’s records show one of the trap patterns.', why: 'Patterns in the household’s own records that tend to undo preparedness, each with its remedy, caught before they do harm.' },
    { title: 'Monthly check-in', why: 'What matters but can’t be counted (morale, health, how the household is getting on), kept beside the numbers once a month as a note or a rating.' },
  ],
  household: [
    { title: 'Undesignated roles', onlyWhen: 'a plan needs a duty nobody holds yet (the children, care, medicine, communications, go-bags, documents, shutoffs, or the heat and fuel).', why: 'Each duty a plan needs that nobody holds yet, with a drop-down to choose who might take it. Never forced: a duty can stay open until someone can do it well (author, 2026-12-10).' },
    { title: 'Each household member', of: 'Household.svelte', why: 'One card per person: the facts that set their calorie and nutrient needs, their allergies, role and skills. Every readiness figure is measured against these needs.' },
    { title: 'How we weigh risk', of: 'RiskWeigh.svelte', why: 'The first step of managing risk: how much the household will accept (cautious, middle or bold), and how each adult weighs it (ten lottery choices from Holt and Laury 2002), so differences are talked through before choosing (author, 2026-12-07).' },
    { title: 'In memory', onlyWhen: 'a household member is marked as having died.', why: 'Members who have died are kept here, out of the counts, so their last assignments and ties are not lost. The In Memory report shows them in full.' },
    { title: 'What a person left', onlyWhen: 'someone is marked as having left or died and has duties, kits or tasks to hand over.', of: 'TakeOver.svelte', why: 'When someone leaves or dies, their duties, kits and tasks must pass to someone. This lists each one so nothing is left without a keeper.' },
  ],
  medicines: [
    { title: 'Each person’s medicines', of: 'Medicines.svelte', why: 'Medicines are grouped by who takes them, with dose, times and days left, because a missed prescription is often the first thing to fail in an emergency.' },
  ],
  relationships: [
    { title: 'Find someone', why: 'Search across everyone the household knows by name, skill or tool, so the right person can be found quickly.' },
    { title: 'People outside the household', why: 'Family, friends, neighbors, parish and trades: the human capital beyond your walls, each with how to reach them without a phone.' },
    { title: 'Who is available', why: 'Who can actually help in each kind of event. Knowing someone is not the same as their being free and near when it matters.' },
    { title: 'A person’s card', of: 'ContactView.svelte', why: 'Everything about one person: what they can do, what they have, how to reach them offline, and the help given and received.' },
  ],
  community: [
    { title: 'Set up this household', onlyWhen: 'the household has not yet set up its name and keys for the Village.', why: 'The household’s name and keys for the Village. It is done once, before meeting anyone.' },
    { title: 'Our household', of: 'Community.svelte', why: 'How the household appears to others: its chosen name and what it shares. Items and where they are kept are never shared.' },
    { title: 'What would you like to do?', why: 'The four common reasons to open the Village, as buttons, so the screen starts with the task rather than the settings.' },
    { title: 'Go to the Table', why: 'The Table is where two households that have met in person trade and swap news over Wi-Fi or Bluetooth.' },
    { title: 'Meet a new household', why: 'Pairing happens once, face to face, by checking a six-digit number, so no stranger can pose as a friend later.' },
    { title: 'Swap news', why: 'Passing news from household to household without the internet, which keeps a neighborhood informed when phones are down.' },
    { title: 'Record help', why: 'Help given and received is written down so obligations are remembered fairly on both sides.' },
    { title: 'Community Sharing folder', why: 'The folder on this computer used for courier sticks and cards. Knowing where it is keeps sharing deliberate.' },
    { title: 'Who decides', why: 'Which heads of household may approve sharing and trades, so no one gives away what the household relies on.' },
    { title: 'Work and roles shared with the village', why: 'With employability on, each person’s careers, roles and what they can teach are shared with their name, so the village knows who can do what. Each person may stay out.' },
    { title: 'Household key', why: 'The household’s own key, which proves its messages are really from it. It is shown here so it can be checked and, if lost, replaced.' },
    { title: 'Pair with a household, in person', why: 'Step-by-step pairing for the first meeting, kept separate so it is done carefully and only in person.' },
    { title: 'Courier stick', why: 'News and requests can travel on a USB stick carried by hand, for when no wireless link is possible.' },
    { title: 'Aid ledger', why: 'What was lent and given between households, and what came back, so lending stays honest and things get returned.' },
    { title: 'Exchanges at the Table', why: 'A record of each trade at the Table, kept by both households with the same closing number, so either side can check it later.' },
    { title: 'A paired household', of: 'PeerCard.svelte', why: 'One card per household you have met: what you share with it, when you last met, and whether it is Village or Fellowship.' },
    { title: 'Post a need or an offer', why: 'Asking for help, or offering it, in a way that travels to paired households at the next meeting.' },
    { title: 'From other households', why: 'Needs and offers that came in from others, so the household can answer them.' },
    { title: 'Ours', why: 'The household’s own open requests, to follow up or close when met.' },
    { title: 'Prepare for a visit', why: 'Choosing what to bring and offer before going to meet another household, so the visit is used well.' },
  ],
  fellowship: [
    { title: 'No one in your fellowship yet', onlyWhen: 'no household has been invited into the Fellowship.', why: 'Shown until the first household is invited: the Fellowship starts from households already met in the Village.' },
    { title: 'Invite from the village', why: 'Raising a Village household to the Fellowship, the few households you would stand beside and plan with.' },
    { title: 'A paired household', of: 'PeerCard.svelte', why: 'Each Fellowship household, with what you share and when the tie was last checked.' },
  ],
  villageguide: [
    { title: 'The Village screen', why: 'A plain map of the Village screen, so its parts make sense before first use.' },
    { title: 'The two circles', why: 'Why there is a Village and a Fellowship: a wide circle of trust for trade and news, and a close one for planning together.' },
    { title: 'Meeting a household (once, in person)', why: 'Why pairing is done face to face, and how, because it is the foundation of every later exchange.' },
    { title: 'Before you go: prepare for a visit', why: 'What to decide before a visit, so nothing is shared or traded by accident.' },
    { title: 'Each time you meet: the Table', why: 'How a meeting at the Table runs, from arriving to sealing and parting.' },
    { title: 'Several households at one table', why: 'How a Fellowship table or a Village meeting works when more than two households sit together.' },
    { title: 'Requests', why: 'How needs and offers travel between households without the internet.' },
    { title: 'Keeping ties true', why: 'Ties fade unless checked; this explains the twice-yearly check and why it matters.' },
    { title: 'Other ways to meet and swap', why: 'Courier sticks and cards, for when a wireless link is not possible.' },
    { title: 'If the other household is not found', why: 'What to check when two computers cannot see each other, so a meeting is not lost to a setting.' },
    { title: 'Bluetooth between two laptops', why: 'Bluetooth needs the two laptops paired in Windows first; this gives the steps.' },
    { title: 'A lost or stolen computer', why: 'What to do so a lost computer cannot speak for the household: revoke its key and tell your Village.' },
  ],
  inventory: [
    { title: 'Nothing here yet', onlyWhen: 'nothing has been entered in Inventory yet.', why: 'Shown on a new household: where to start entering what you have.' },
    { title: 'Create new entry', why: 'One form for a product and its first lots, with the right fields for its category, so stock goes in correctly the first time.' },
    { title: 'Just received', onlyWhen: 'goods received at the Table are waiting to be put away.', why: 'Goods from the Table wait here to be checked and put away, so nothing received goes uncounted.' },
    { title: 'Longevity', why: 'A product’s score out of 100 on the Adjuvandum Longevity Standard (for a consumable, shelf life and dependency only), so lasting things can be told from fragile ones.' },
    { title: 'Where to buy it', onlyWhen: 'a saved product’s own page is open.', why: 'Where the product came from and costs, so it can be replaced without searching again.' },
    { title: 'Water', why: 'The household’s stored water and the days it lasts at a gallon a person a day, the most urgent need after shelter.' },
    { title: 'Where it is', why: 'Each group of water containers by place, with when to refresh it, so stored water stays safe to drink.' },
    { title: 'Add water', why: 'Adding water by container and place, so gallons are counted the same way everywhere in the app.' },
    { title: 'Sources', why: 'On Water: rain barrels, wells and streams, listed but never counted as stored.' },
    { title: '1. Food: build a plate from stock', why: 'Step 1 of 3. A meal made from stock, portion by portion, so rationing can be planned instead of guessed.' },
    { title: '2. Burner: cook it, if it is cooked', onlyWhen: 'a plate has at least one food on it.', why: 'Step 2 of 3, and only if the meal is cooked: granola or other dry or cold food needs no burner. Tick Cooked on a burner, then choose the stove from Fuel & Heating and the minutes on the flame: the app works out the fuel it takes and its heat, so the family sees what cooking costs. A second tick takes that fuel out of stock with the meal, as part of a container.' },
    { title: '3. The meal: what it gives, and who ate it', onlyWhen: 'a plate has at least one food on it.', why: 'Step 3 of 3. The plate’s nutrition, each person’s share of their day, and the energy used to cook it; logging the meal takes the food out of stock, so what is eaten and what remains always agree.' },
    { title: 'Saved meals', why: 'Meals the household makes often, kept to reuse, with how many plates the stock can still make.' },
    { title: 'The day', why: 'What each person ate on a day against their need and the decided 2/3 floor, so underfeeding is seen early. Each logged meal can be modified (it reopens in the three steps, and saving swaps old for new in one step) or undone (its food goes back to stock). The Dashboard and the Meals and rations report carry it day over day.' },
    { title: 'Radio', why: 'Radio stations and services near home: how news and warnings arrive when phones and internet are down.' },
    { title: 'Our radios', why: 'The radios the household owns and what each can hear or talk on, so the frequency list shows what is actually usable.' },
    { title: 'Frequencies', why: 'The frequencies worth knowing near home, filtered to the household’s own radios.' },
    { title: 'How radio works', why: 'A plain explainer of bands, range and licenses, so the household knows what to expect from each radio.' },
  ],
  shopping: [
    { title: 'How much will you spend on this trip?', why: 'Setting the budget first, so the list fits the money and is split across needs by priority.' },
    { title: 'The list', why: 'What to buy, by store and need, checked off in the store and put away in one step.' },
    { title: 'Recent trips', why: 'Past trips and what they cost, so spending can be seen over time.' },
  ],
  fuel: [
    { title: '1. Fuel: what you have', why: 'Tab 1 of 3. Every fuel the household keeps: each container, its fuel type and how much it holds, as printed on it. Fuel added here is an Inventory product too, and fuel added in Inventory shows here.' },
    { title: '2. Burners: what burns it', why: 'Tab 2 of 3. Every stove, heater, light and engine that burns fuel. A burner added here is an Inventory product too, and waits, stored, until it is combined with its fuel in tab 3.' },
    { title: '3. Stock and Use: each burner with its fuel', why: 'Tab 3 of 3. Each burner with one fuel at a time, where it runs and its setting (Low, Medium or High). Each combination is checked against the safety sources and an unsafe one is refused. Mark it In use or Stored and say how long a day; the table shows how long the fuel lasts at each setting. Only this tab flows into Readiness.' },
    { title: 'What it adds up to: how long each fuel lasts', why: 'One line per fuel: what is on hand, what burns it and for how long a day, and how many days that lasts against the days you plan for. Readiness counts the same figures.' },
  ],
  locations: [
    { title: 'Locations', why: 'The places things are kept, and what each is for: hunkering down, bugging out, or both. Spreading stock across places guards against one flood or fire taking everything.' },
    { title: 'Moving goods from one place to another', why: 'The three ways stock changes place (Pack a kit, Move a lot, Take › Moved?), so what is packed to leave and what stays home are each counted where they really are.' },
  ],
  kits: [
    { title: '1. How much can we carry?', why: 'How much each person can safely carry, from their body weight, so kits are planned within what people can bear.' },
    { title: '2. Vehicles', why: 'The household’s vehicles, their range and fuel, for when leaving is by road rather than on foot.' },
    { title: '3. Kits', why: 'Each kit, what is in it, what it weighs and what kind of kit still lacks, so a bag is ready before it is needed.' },
    { title: 'Start over', why: 'What it would take to start again after losing the home: documents, money, tools, packed or not.' },
    { title: 'Sources', why: 'Where the carrying limits and kit lists come from.' },
  ],
  readiness: [
    { title: 'Water', why: 'Days of stored water for the household, never rationed.' },
    { title: 'Food, in days', why: 'Days of food by nutrient, at full and reduced rations, set by whatever runs out first, so a pantry full of one thing is not mistaken for readiness.' },
    { title: 'If you leave', onlyWhen: 'the household has a kit, or a place ticked for bugging out.', why: 'The days above count everything, kits included. Set out like a balance sheet: total on hand, less what is packed in kits, less what is in other bug-out places, equals what stays home if the household leaves (audit D1, 2026-12-14).' },
    { title: 'Cooking, heating and lighting fuel', why: 'Days of cooking, heating and lighting fuel: food that needs heat counts only while the fuel lasts, and a fuel that also heats or lights cooks fewer meals.' },
    { title: 'Limits (no days figure)', why: 'Nutrients with an upper safe limit, such as sodium, where too much stored food of one kind is a risk.' },
    { title: 'Each lifeline', of: 'Readiness.svelte', why: 'One card per FEMA lifeline with the items that serve it and their days, so a weak lifeline can be traced to its items.' },
    { title: 'Each need’s pathways', of: 'Readiness.svelte', why: 'The ways each need can be met, in order, so the household sees what takes over when the first way fails.' },
    { title: 'Who goes?', why: 'Some errands serve every household on the street, such as reporting an outage. If each waits for another, no one goes; naming who goes, and a backup, beforehand solves it.' },
    { title: 'Outside dependencies', why: 'What the household relies on from outside (grid, water, pharmacy, a person), and what fails if it stops.' },
    { title: 'What depends on what', why: 'The chains inside the household’s own systems: the pump needs power, the freezer needs the generator.' },
    { title: 'If this fails', why: 'Pick one thing and see everything that fails with it, the quickest way to find a hidden single point of failure.' },
  ],
  testrun: [
    { title: 'Choose a scenario', why: 'Pick an event and a length; the test runs the household’s real stock through it day by day.' },
    { title: 'The result of a run', onlyWhen: 'a run has been made.', of: 'TestRun.svelte', why: 'What runs out first and on which day, in the best, likely and worst cases.' },
    { title: 'The plan for this scenario', onlyWhen: 'a run has been made.', why: 'The event’s plan beside the result, so gaps in the plan and gaps in stock are read together.' },
    { title: 'SWOT for this scenario', onlyWhen: 'a run has been made.', why: 'Strengths, weaknesses, opportunities and threats drawn from the run, the start of better goals.' },
    { title: 'After-action review', onlyWhen: 'a run has been made.', why: 'What went well and what to change, written down while it is fresh.' },
    { title: 'Assumptions you can change', why: 'The figures the test assumes, each from a source, open to the household’s own better numbers.' },
    { title: 'Saved runs', why: 'Earlier runs kept so progress can be compared over time.' },
  ],
  risk: [
    { title: 'Measured against', why: 'The tolerance and the Hunker-Down case and length the scores use, set in Household, so the line between acceptable and not is the household’s own.' },
    { title: 'The register', why: 'Every scenario, biggest risk first: likelihood × severity, with a response, owner and next step, so attention goes where the risk is greatest (author, 2026-12-07).' },
    { title: 'How the scores are worked out', why: 'The rules behind each score and their sources (FEMA, NIST, Holt and Laury), so the numbers can be checked and argued with.' },
  ],
  bugouttest: [
    { title: 'Test this bug-out', why: 'Two answers: leaving right now, with only the kits, and with time to get ready, when the places ticked for bugging out go too (and the vehicle when driving). What runs out first at 1, 3, 7 and 30 days.' },
    { title: 'Earlier runs', why: 'Every run is kept, as Hunker-Down runs are, so the household sees leaving get safer as kits are packed (audit D2, 2026-12-14).' },
  ],
  network: [
    { title: '1. Single points of failure', why: 'People or things the household relies on with no backup, the first places to add redundancy.' },
    { title: '2. Your bridges', why: 'The ties that link you to other groups, and what is left if they break.' },
    { title: '3. Tie quality', why: 'Not every tie is equal; how often you meet, help and trust each other shows which ties will hold in a crisis.' },
    { title: '4. Bonding, bridging and linking', why: 'Close ties, ties across groups, and ties to institutions: a household needs all three.' },
    { title: '5. Who takes charge', why: 'Who leads in which situation, settled before it is needed.' },
    { title: '6. The stages of an emergency', why: 'How needs change from the first hours to recovery, so plans fit each stage.' },
    { title: '7. Repair and response times', why: 'How often things break and how long repairs take, from the household’s own repair log, so it plans for the wait.' },
  ],
  reports: [
    { title: 'Household strengths', why: 'What the household already does well, from each person’s skills and hobbies, so planning builds on strengths as well as gaps.' },
    { title: 'Count', onlyWhen: 'the Reconciliation report is open (Reports › Stewardship).', why: 'A physical count of stock against the records, the steward’s check that the books are true.' },
    { title: 'Settle what is still open', onlyWhen: 'a count found differences not yet settled.', why: 'Differences from the count, explained and settled before the period closes.' },
    { title: 'Close the period', onlyWhen: 'the Steward’s report is open (Reports › Stewardship).', why: 'Both heads close the month or quarter together, so the household’s accounts are agreed.' },
  ],
  plans: [
    { title: 'Plans by event', why: 'One plan per kind of event, because a tornado and an evacuation call for different steps.' },
    { title: 'Who does what', why: 'Each person’s role in each plan, so no one wonders what to do.' },
    { title: 'Who takes charge', why: 'The head of household first, then who coordinates if they are hurt, away or out of reach, so leadership never lapses.' },
    { title: 'Routes', why: 'Ways out and meeting places, with backups for when a road is closed.' },
    { title: 'Child pickup', why: 'Who collects each child from school or care, and who is next if they cannot.' },
    { title: 'Utility shutoffs', why: 'Where the gas, water and power shutoffs are and how to work them, written down before it is urgent.' },
    { title: 'Drills and practice stressors', why: 'Practice that tests the plan under mild stress, because untested plans fail.' },
    { title: 'Triggers: when to act before it hits', why: 'The signs that mean act now (a warning, a river level), decided in advance so action is not delayed.' },
    { title: 'Sources', why: 'Where each plan’s guidance comes from.' },
  ],
  tasks: [
    { title: 'Your tasks', why: 'Reusable tasks (meals, maintenance, drills) that post what they use in one step and come due on schedule.' },
  ],
  skills: [
    { title: 'Skills by person', why: 'Each person’s skills at four levels, so the household knows who can do what and who could teach it.' },
    { title: 'Certifications', why: 'First aid and other certificates with expiry dates, so they are renewed in time.' },
    { title: 'Skills and hobbies library', why: 'The list of skills to choose from, with a note on each and how to start learning it.' },
  ],
  goals: [
    { title: 'Milestone ladder', why: 'From 72 hours to 5 years, one rung at a time, so preparation grows steadily instead of all at once.' },
    { title: 'Stock targets for the rung', of: 'Goals.svelte', why: 'What the household needs to hold for its target rung, and how far it has to go.' },
    { title: 'Goals', why: 'The household’s own goals, with steps, resources and a pace, checked each month.' },
  ],
  giving: [
    { title: 'The 3-month floor', why: 'Giving never takes the household below three months of supply, so generosity does not become a new emergency.' },
    { title: 'Waiting for approval', onlyWhen: 'a gift of surplus waits for a head of household to approve it.', why: 'Gifts of surplus wait for a head of household to approve them.' },
    { title: 'Near expiry: give first', why: 'Goods about to expire are better given than wasted.' },
    { title: 'Giving reserve', why: 'The extra tenth held for others, kept apart from the household’s own stock.' },
    { title: 'Surplus above the floor', why: 'What can be given without harm, worked out from real use.' },
    { title: 'Skills, time and money', why: 'Giving is more than goods: time and skills are recorded too.' },
    { title: 'Giving record', why: 'What was given, to whom and when, so the household can look back on its giving.' },
  ],
  calculator: [
    { title: 'Calculator', why: 'Sums worked out on the spot (prices, doses, rations, distances), with brackets, powers, roots and angles, typed or pressed.' },
    { title: 'Convert', why: 'Measures from metric (as in Europe), US and British imperial, each labeled, so a manual, a recipe or a map from anywhere can be read: a US gallon is not a British one.' },
    { title: 'Kitchen measures', why: 'Cups and spoons to weights and back, by food, from USDA’s household measures, since a cup of flour and a cup of honey weigh very differently.' },
  ],
  library: [
    { title: 'Search the library', why: 'One search across guides, cards, manuals, herbs and finds.' },
    { title: 'Guides and cards', why: 'Step-by-step guides and quick cards for tasks, readable without the internet.' },
    { title: 'Manuals', why: 'Full manuals and books kept on this computer, for depth when a card is not enough.' },
    { title: 'Books on this computer', why: 'The book packs added from a folder or stick, checked so a damaged copy is caught.' },
    { title: 'Skills and roles', why: 'Paths from beginner to leader for each role, so learning has a direction.' },
    { title: 'Herbs and fungi', why: 'Plants and fungi with their evidence and look-alike warnings, because a wrong identification can kill.' },
    { title: 'Finds', why: 'What the household has found and identified, logged only after the safety checklist.' },
    { title: 'The printed binder', why: 'The pages to print and keep on paper, for when the computer is out of reach.' },
  ],
  settings: [
    { title: 'Move to a new device', why: 'Sends this household to another computer by Wi-Fi, Bluetooth or USB stick, still encrypted; the new computer opens it with the same PIN (author, 2026-12-10). Afterwards it asks whether to keep a copy here.' },
    { title: 'This household on this computer', why: 'The name this household shows at sign-in, and whether it is on the list, for when more than one household shares the computer (author, 2026-12-10). Each household has its own encrypted data and PIN.' },
    { title: 'Before you begin', why: 'The Terms of Use and Privacy, accepted before use and shown again when they change.' },
    { title: 'Security', why: 'The PIN, the recovery key and locking, which keep the household’s records private.' },
    { title: 'Backups', why: 'Copies on a stick and the restore drill, so a lost computer does not lose the household’s records.' },
    { title: 'Data and exports', why: 'Where the data lives, and copies the household chooses to export.' },
    { title: 'Currency', why: 'The money the household counts in, used for costs and budgets.' },
    { title: 'Newer public data', why: 'Checking for newer USDA food data, only when pressed, keeping the old data if anything looks wrong.' },
    { title: 'Where we live', why: 'The home’s ZIP code, from which nearby places and radio are worked out, kept up to date after a move, and a temporary one while on the move.' },
    { title: 'Thresholds', why: 'The lines the app draws when it says “too few backups” or “too many in charge”, open to change to fit the household, each with where it comes from.' },
    { title: 'Firearms at the Table', onlyWhen: 'the household has been set up for the Village (Community › Set up this household).', why: 'Whether firearms and ammunition show in “You have” at the Table. Transfer laws vary by state; the app records an exchange and never arranges a transfer.' },
    { title: 'Appearance', why: 'Theme, text size and contrast, so every member can read the app.' },
    { title: 'Motion and sound', why: 'Animation and sounds on or off, for comfort and for quiet.' },
    { title: 'Keyboard shortcuts', why: 'The keys that work everywhere, for use without a mouse.' },
  ],
  about: [
    { title: 'The verse', why: 'Psalm 69:2, the prayer the app is named from.' },
    { title: 'The name', why: 'What “Adjuvandum” means and why it was chosen.' },
    { title: 'Purpose', why: 'What the app is for, in a few sentences.' },
    { title: 'Principles', why: 'The four principles the app is built on: systems thinking, robustness, antifragility and communitarianism.' },
    { title: 'Terms of Use', why: 'The terms the household accepted, kept here to read again.' },
    { title: 'This copy', why: 'Version, license and where the data is, for support and for sharing the app.' },
    { title: 'Credits and licenses', why: 'The sources, fonts and libraries the app stands on, credited.' },
  ],
  menumap: [
    { title: 'Each stage of the map', of: 'MenuMap.svelte', why: 'The app’s screens grouped as the work flows: parameters, assessment, planning, reference and tools.' },
  ],
  tutorial: [
    { title: 'A walk through Adjuvandum', why: 'How the tour works, and where to start or continue.' },
    { title: 'A practice household (optional)', why: 'A made-up household kept only in memory, to try every screen without touching your own records; offered, never required (author, 2026-12-07).' },
    { title: 'Each stage’s lessons', of: 'Tutorial.svelte', why: 'Every lesson in writing, by stage, to read straight through.' },
  ],
  bugout: [
    { title: 'The grab list', of: 'GrabList.svelte', why: 'Everything to grab or pack on the way out, and who carries it, so leaving takes minutes, not hours.' },
    { title: 'Sources', why: 'Where the bug-out guidance comes from.' },
  ],
};
