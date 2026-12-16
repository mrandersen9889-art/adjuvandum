<!--
  About: the name, the verse, its origin, the app's purpose, version and
  credits. Reached from the sidebar, from Settings and from Ctrl+K; also shown
  once right after first-time setup.

  Wording of "The name" and "Purpose" approved by the author, Brother Peter
  Longo, T.O.P., on 2026-11-16. Do not change it without asking.
  "Principles" wording approved by the author on 2026-11-17; principles 5 and 6
  (Ecological Systems, Network Science) approved on 2026-11-21. Rewritten as one
  narrative, with principle 7 (Complexity Science), principle 8 (Game Theory, 2026-11-24), "Resilience" for principle 2
  and one virtue per principle, approved on 2026-11-23
  (approved 2026-11-23; the draft is in git history before 2026-11-28). Each principle rolls down and up.
-->
<script lang="ts">
  import { api, type AppInfo } from '../api';
  import TermsOfUse from '../components/TermsOfUse.svelte';
  import { go } from '../stores/nav.svelte';

  let { firstLaunch = false, oncontinue, ontutorial }: { firstLaunch?: boolean; oncontinue?: () => void; ontutorial?: () => void } = $props();

  /** The Tutorial: on first launch through the shell (which leaves the welcome), otherwise straight there. */
  function toTutorial() {
    if (typeof welcome?.close === 'function' && welcome.open) welcome.close();
    if (ontutorial) ontutorial();
    else go('tutorial');
  }

  let info = $state<AppInfo | null>(null);

  // Donations (author, 2026-12-04): one fixed address, handed to the web browser by the backend.
  // The app itself fetches nothing; the window never navigates away. The full address lives only in the
  // backend (commands::DONATION_PAGE): the interface holds no web address (tests/offline.test.ts).
  const DONATION_SHOWN = 'www.buymeacoffee.com/peterlongo';
  let donateNote = $state('');
  function openDonation(e: MouseEvent) {
    e.preventDefault();
    donateNote = '';
    api.openDonationPage().catch((err) => (donateNote = `Could not open the web browser. The address is ${DONATION_SHOWN}. (${String(err)})`));
  }

  // Each principle folds on its own; the button opens or closes all eight.
  const PRINCIPLE_IDS = ['p-systems', 'p-resilience', 'p-antifragile', 'p-community', 'p-ecology', 'p-network', 'p-complexity', 'p-gametheory'];
  let open = $state(PRINCIPLE_IDS.map(() => false));
  const allOpen = $derived(open.every(Boolean));
  function setAll(v: boolean) {
    open = open.map(() => v);
  }
  api.appInfo().then((i) => (info = i)).catch(() => {});

  // First launch (hand-test 2026-11-30): a small window says why this page comes first and
  // where the way on is (the button at the bottom).
  let welcome = $state<HTMLDialogElement | null>(null);
  $effect(() => {
    if (firstLaunch && welcome && !welcome.open) {
      if (typeof welcome.showModal === 'function') welcome.showModal();
      else welcome.setAttribute('open', '');
    }
  });
  function startReading() {
    if (typeof welcome?.close === 'function') welcome.close();
    else welcome?.removeAttribute('open');
    document.getElementById('screen-title')?.focus();
  }

  const CREDITS: { name: string; use: string; license: string }[] = [
    { name: 'Big Shoulders Stencil', use: 'Heading font, by Patric King', license: 'SIL Open Font License 1.1' },
    { name: 'Atkinson Hyperlegible', use: 'Body font, by the Braille Institute of America', license: 'SIL Open Font License 1.1' },
    { name: 'Tauri', use: 'Desktop window and Rust core', license: 'MIT or Apache 2.0' },
    { name: 'Svelte', use: 'Interface', license: 'MIT' },
    { name: 'SQLite', use: 'Database engine', license: 'Public domain' },
    { name: 'SQLCipher', use: 'Database encryption, by Zetetic LLC', license: 'BSD 3-Clause' },
    { name: 'OpenSSL', use: 'Cryptography used by SQLCipher', license: 'Apache 2.0' },
    { name: 'RustCrypto (argon2, chacha20poly1305)', use: 'PIN protection and key sealing', license: 'MIT or Apache 2.0' },
    { name: 'dalek-cryptography (ed25519-dalek, x25519-dalek)', use: 'Community: signing and sealing what households exchange', license: 'BSD 3-Clause' },
    { name: 'RustCrypto (sha2, hkdf)', use: 'Community: household IDs, fingerprints and package keys', license: 'MIT or Apache 2.0' },
    { name: 'node-qrcode', use: 'Community: drawing QR codes for household cards and news, offline', license: 'MIT' },
    { name: 'jsQR', use: 'Community: reading QR codes with the camera, offline', license: 'Apache 2.0' },
    { name: 'EFF Short Wordlist 1', use: 'The six words each household reads aloud when pairing, by the Electronic Frontier Foundation (eff.org/dice)', license: 'CC BY 3.0 US' },
    { name: 'O*NET 30.3 Database', use: 'Careers, interests and their keywords for matching careers to survival roles, by the U.S. Department of Labor, Employment and Training Administration (USDOL/ETA). Modified: interest codes, top elements and keywords extracted. O*NET® is a trademark of USDOL/ETA', license: 'CC BY 4.0' },
    { name: 'USDA FoodData Central', use: 'Reference foods for nutrition estimates (SR Legacy 2018, Foundation Foods 2026), by the U.S. Department of Agriculture, Agricultural Research Service', license: 'Public domain (CC0 1.0)' },
    { name: 'USDA FoodKeeper', use: 'Food shelf life for the longevity score (data version 128), by the U.S. Department of Agriculture, Food Safety and Inspection Service. Times are for best quality, not safety', license: 'Public domain (CC0 1.0)' },
    { name: 'USDA PLANTS Database', use: 'Where each herb grows in the United States and Canada, and whether it is native, by the U.S. Department of Agriculture, Natural Resources Conservation Service', license: 'Public domain (U.S. government work)' },
    { name: 'U.S. Census Bureau', use: 'Towns, places and ZIP code areas (2024 Gazetteer), population estimates (Vintage 2024) and metropolitan areas (OMB 2023 delineation), for Towns in reach and finding a ZIP from a town', license: 'Public domain (U.S. government work)' },
    { name: 'GeoNames', use: 'Towns and postal codes beyond the United States: Canada (full six-character codes), Mexico, Central America and the Caribbean, by GeoNames (www.geonames.org). Modified: filtered to North America and placed by state or province', license: 'CC BY 4.0' },
    { name: 'Natural Earth', use: 'The map of North America: countries, states and provinces (version 5.1.2), by Natural Earth (www.naturalearthdata.com). Modified: projected and simplified', license: 'Public domain' },
    { name: 'mgrs (proj4js)', use: 'The method for U.S. National Grid references, followed in the app\'s own code and checked against it', license: 'MIT' },
    { name: 'U.S. Army field manuals', use: 'Walking pace (FM 21-18, Foot Marches, 1990), map reading and the grid (FM 21-26), and the other manuals in the Library', license: 'Public domain (U.S. government works)' },
    { name: 'Health Canada', use: 'Dietary Reference Intakes tables for vitamins and minerals', license: 'Open Government Licence (Canada)' },
    { name: 'National Academies (NASEM)', use: 'Energy equations, Dietary Reference Intakes for Energy (2023), cited', license: 'Cited, not copied' },
    { name: 'iNaturalist contributors', use: 'Plant and fungus photos, each credited on its page', license: 'CC0, CC BY or CC BY-SA, as marked' },
    { name: 'Internet Archive and Project Gutenberg', use: 'The scans and texts of the public-domain books in the Library', license: 'Public domain texts; Project Gutenberg terms for its editions' },
    { name: 'Tony R. Kuphaldt, Harold Abelson and Gerald Jay Sussman, and Jeff Erickson', use: 'Lessons in Electric Circuits (I and IV), Structure and Interpretation of Computer Programs, and Algorithms, in the Library', license: 'Design Science License; CC BY-SA 4.0; CC BY 4.0' },
    { name: 'Corpus Thomisticum', use: 'The Latin text of De modo studendi (Busa; Turin 1954 edition), translated for the app', license: 'Public domain text' },
    { name: 'flate2 (Rust)', use: 'Reading the compressed postal codes', license: 'MIT or Apache 2.0' },
  ];
</script>

<h1 id="screen-title" tabindex="-1">About Adjuvandum</h1>

<section class="card verse" aria-labelledby="verse-h">
  <h2 id="verse-h" class="sr-only">The verse</h2>
  <blockquote>
    <p lang="la"><em>Deus, in adiutorium meum intende; Domine, ad adiuvandum me festina.</em></p>
    <p>“O God, come to my assistance; O Lord, make haste to help me.”</p>
    <footer>Psalm 69:2 (Vulgate numbering; Psalm 70:1 in most modern Bibles)</footer>
  </blockquote>
</section>

<section class="card" aria-labelledby="origin-h">
  <h2 id="origin-h">The name</h2>
  <p>
    For centuries this verse has opened every hour of the Divine Office, the Church's daily prayer, and it has long
    been a short prayer for any time of trouble. <em lang="la">Adjuvandum</em> means “to help.”
  </p>
  <p>
    In praying the Office, I found it a fitting name. It is right to call upon God's Providence for help, and it is
    just as right to use the God-given virtues of prudence and foresight to prepare for times of trial. This app is
    meant to serve both: a reminder to ask for help, and a tool for making ready.
  </p>
  <p class="signature">Brother Peter Longo, T.O.P.</p>
</section>

<section class="card" aria-labelledby="purpose-h">
  <h2 id="purpose-h">Purpose</h2>
  <p>
    Adjuvandum helps a household know what it has, how long it can last, and what to do next. It is meant as a tool
    of good stewardship: to protect the family, especially its children; to grow in skill and self-reliance; to bring
    peace of mind in ordinary times; and, when hard times come, to be ready to care for its own and to serve its
    neighbors.
  </p>
  <p>
    <strong>The stockpile, not the pantry.</strong> The inventory is the household's stockpile. Everyday groceries and
    supplies are not entered: in an emergency they are used first, and the stockpile after. That keeps a buffer, and the
    buffer is resilience.
  </p>
</section>

<section class="card principles" aria-labelledby="principles-h">
  <h2 id="principles-h">Principles</h2>
  <p>
    Eight principles undergird Adjuvandum. Read in order, they tell one story: a household meets a long winter
    outage, comes through it, and helps its neighborhood recover. Each principle names something that story teaches.
    Each is paired with one of the classical virtues as St. Thomas Aquinas taught them, because a principle tells us
    how the world works, and a virtue is the settled habit that lets a person act well within it. Each shapes what the
    app records, how it scores, and what it suggests.
  </p>
  <p class="fold-all">
    <button type="button" onclick={() => setAll(!allOpen)} aria-controls={PRINCIPLE_IDS.join(' ')}>
      {allOpen ? 'Close all eight' : 'Open all eight'}
    </button>
  </p>

  <details id="p-systems" bind:open={open[0]}>
    <summary><h3>1. Systems Thinking (Prudence)</h3></summary>
    <p>
      On the second night of an ice storm, the furnace fan stops, and a family learns what it actually runs on. The
      pantry is a stock: what is on hand. The meals drawn from it are a flow out, and a neighbor's eggs are a flow in.
      How long the pantry lasts depends less on the count on the shelf than on the rate of the draw and on how long it
      takes to bring more home: the delay. Donella Meadows, who taught a generation to see the world this way, defined
      a system as “an interconnected set of elements that is coherently organized in a way that achieves something.”
      Its behavior comes from its structure: feedback loops that steady or amplify change, delays that cause
      overshoot, and limits that set the outcome. The weakest need, not the strongest, decides how long the family
      lasts. The strongest levers are information, rules, goals and mindset rather than quantities alone.
    </p>
    <p>
      <strong>Prudence</strong> is the virtue of this lens. Aquinas, following Aristotle, calls it “right reason
      applied to action”: it takes counsel, judges, and then commands the deed. Among its parts he names foresight,
      circumspection and caution. To see the whole, to look ahead along its delays, and to act on the weak point
      rather than the comfortable one is prudence put to work on a household.
    </p>
    <p>
      Adjuvandum treats the household as such a system. It tracks burn rates and lead times, not just counts; finds
      the most limiting need and the one behind it; maps outside dependencies; watches for known traps such as drift
      to low performance; and learns from every drill and event. <span class="source">Sources: Meadows, <cite>Thinking
      in Systems: A Primer</cite> (2008); Aquinas, <cite>Summa Theologiae</cite> II-II q.47, q.49.</span>
    </p>
  </details>

  <details id="p-resilience" bind:open={open[1]}>
    <summary><h3>2. Resilience (Fortitude)</h3></summary>
    <p>
      The family that keeps its candles in one drawer, and its only lighter in a coat left at the office, learns by
      nightfall what a single point of failure is. Resilience is the capacity to absorb a shock and keep working,
      bending without breaking, and then to recover. A resilient household carries margin beyond its expected need,
      so a storm that lasts a week instead of three days is a hardship and not a crisis. It meets each need by more
      than one independent pathway: water stored, water filtered from the rain barrel, water from a neighbor's well. It
      spreads its stores, so one fire or flood cannot take everything, and it prefers what is simple, durable and
      repairable to what is clever and fragile. The old rule holds: two is one, and one is none.
    </p>
    <p>
      The idea has a history across several sciences. In 1973 the ecologist C. S. Holling gave the word its modern
      sense: a measure of how much change and disturbance a system can absorb and still hold together, as distinct
      from how quickly it returns to balance. In 1955 Emmy Werner and Ruth Smith began following all 698 children born
      that year on the Hawaiian island of Kauai, many into poverty, family discord or illness. About two in three of
      the children at highest risk had serious problems by age ten. The other one in three grew up to do well. What set
      them apart was ordinary: at least one steady, caring adult, and a place to belong and be useful. Ann Masten
      (2001) drew the lesson in a phrase: resilience is “ordinary magic.” It comes from common human strengths
      (attachment, competence, the hope of a working family and community), not from rare heroes. Fran Norris and her
      colleagues (2008) carried the idea to whole communities. A community recovers from disaster through a network
      of adaptive capacities: economic resources, social ties, trusted information and communication, and the
      community's competence to act together. Among their counsels is to “plan for not having a plan.” Brian Walker
      and David Salt (2006) gathered the field's lesson: resilience is the capacity to take a disturbance and still
      keep one's basic function and structure. For a household that means it is still a family, still fed, still
      together, still itself.
    </p>
    <p>
      <strong>Fortitude</strong> is the virtue of this lens. Aquinas, quoting Cicero, describes it as the deliberate
      facing of dangers and bearing of toils. He holds that its chief act is not attack but endurance: standing firm
      when fear and weariness urge flight. Margin, spares and second pathways are fortitude prepared in advance, so
      that when the hard week comes, the family can endure it without despair.
    </p>
    <p>
      Adjuvandum marks critical items and their spares, shows safety stock openly, warns when all of something sits
      in one place, scores each need by its independent pathways, weighs repairability and independence in its advice,
      and counts the people and ties that carry a family, not only its goods. <span class="source">Sources: Holling,
      “Resilience and Stability of Ecological Systems,” <cite>Annual Review of Ecology and Systematics</cite> (1973);
      Werner and Smith, <cite>Vulnerable but Invincible</cite> (1982); Masten, “Ordinary Magic: Resilience Processes in
      Development,” <cite>American Psychologist</cite> (2001); Norris et al., “Community Resilience as a Metaphor,
      Theory, Set of Capacities, and Strategy for Disaster Readiness,” <cite>American Journal of Community
      Psychology</cite> (2008); Walker and Salt, <cite>Resilience Thinking</cite> (2006); Aquinas, <cite>Summa
      Theologiae</cite> II-II q.123.</span>
    </p>
  </details>

  <details id="p-antifragile" bind:open={open[2]}>
    <summary><h3>3. Antifragility (Temperance)</h3></summary>
    <p>
      When the lights come back, the family does not simply return to normal. They sit down, ask what failed and why,
      and change something: a second lighter in the car, a hand pump on the well, a weekend each fall with the breaker
      off on purpose. Antifragility, Nassim Nicholas Taleb's term, describes things that gain from stress, disorder and
      the unexpected, within limits. As he puts it, the resilient resists shocks and stays the same; the antifragile
      gets better. Muscle grows from strain and an immune system from exposure, and a household grows the same way: by
      meeting small, survivable stressors on purpose and turning every hardship into an improvement. It keeps its
      options open and removes harmful dependencies before adding new things. It follows the barbell: most resources
      in what is proven, a small and bounded share in experiments whose loss can be borne, and little in the middle,
      where moderate risk is spread everywhere. The barbell applies to every resource, not only money: time and labor,
      attention and learning, land, materials, fuel, and the goodwill of others.
    </p>
    <p>
      <strong>Temperance</strong> is the virtue of this lens. It is the virtue of measure, which keeps desire within
      the bounds of reason. Aquinas counts abstinence and fasting among its parts: hardships chosen freely, in small
      and bounded doses, that leave a person stronger and freer. The weekend with the breaker off is a household's
      fast. The barbell is measure applied to risk. Removing a dependency before buying something new is restraint
      that leaves the family less bound.
    </p>
    <p>
      Adjuvandum schedules practice stressors beside drills, records every stress event with what it changed, ranks
      versatile items higher, tags plans as staple or experiment for each resource, and counts a dependency removed as
      progress. <span class="source">Sources: Taleb, <cite>Antifragile: Things That Gain from Disorder</cite> (2012);
      Aquinas, <cite>Summa Theologiae</cite> II-II q.141, q.146–147.</span>
    </p>
  </details>

  <details id="p-community" bind:open={open[3]}>
    <summary><h3>4. Communitarianism through a Distributist and Catholic Social Teaching Lens (Charity and Justice)</h3></summary>
    <p>
      No family weathers a long outage alone, and none should try. By the third day the widow across the street needs
      her insulin kept cold, and the family down the block has a generator but no fuel. Aristotle wrote that man is by
      nature a political animal, and Aquinas, opening his treatise <cite>On Kingship</cite>, that “it is natural for
      man, more than for any other animal, to be a social and political animal, to live in a group.” The human person
      is made for others. Communitarianism rejects two errors. Individualism treats each household as a
      self-sufficient island owing nothing to anyone. Collectivism absorbs persons and families into the group or the
      state, which then owns and decides for them. Between them stands a community of free persons and families bound
      by real obligations to one another and to the common good.
    </p>
    <p>
      Catholic social teaching gives this its shape. It begins from the dignity of every person and the family as the
      first society. The common good is the set of conditions that let every person and group flourish. Subsidiarity
      holds that a need should be met by the smallest, closest community able to meet it, with larger bodies helping
      rather than replacing it (Pius XI, <cite>Quadragesimo Anno</cite>, 1931): the family first, then the street, the
      parish and the town, with the county and the state behind them. Solidarity is “a firm and persevering
      determination to commit oneself to the common good” (John Paul II, <cite>Sollicitudo Rei Socialis</cite>, 1987).
      Private property is a right, yet the goods of the earth are destined for all (Leo XIII, <cite>Rerum
      Novarum</cite>, 1891).
    </p>
    <p>
      Distributism, from G. K. Chesterton and Hilaire Belloc, adds that productive property should be widely held, so
      that families own the means of their own living: land, tools, workshops and skills. A family with its own
      garden, tools and know-how can give in a crisis, and not only receive. Others in the communitarian tradition
      deepen the picture. Alasdair MacIntyre shows that virtue is learned within communities and their practices.
      Amitai Etzioni pairs every right with a responsibility. Michael Sandel reminds us that we are bound by
      obligations we did not choose. Wendell Berry speaks of the membership of a place, its people, and its land.
    </p>
    <p><strong>Charity and Justice</strong> are the virtues of this lens, and a crisis shows why both are needed.</p>
    <p>
      <em>Fear narrows; charity widens.</em> Under threat, the mind closes in. The psychologist J. A. Easterbrook
      (1959) found that as arousal rises, a person attends to fewer and fewer cues: the immediate danger stays in view,
      and the edges of the picture drop away. In a disaster those edges are the neighbor, the stranger, and the longer
      future. Barbara Fredrickson's broaden-and-build theory (2001) found the reverse in positive emotions such as love:
      they widen the range of thoughts and actions a person can see, and over time they build lasting resources,
      physical, intellectual, social and psychological. Scripture said it first: “Fear is not in charity: but perfect
      charity casteth out fear” (1 John 4:18). The household that meets a crisis in charity sees more, the widow's
      insulin and the neighbor's empty fuel can, and has more to work with.
    </p>
    <p>
      <em>Charity is the form of the virtues.</em> For Aquinas, charity is the love of God and of neighbor for God's
      sake. It does not replace the other virtues; it gives them life. Because charity directs the acts of every other
      virtue to their last end, he calls it their form and their mother: it moves them and conceives their acts.
      Prudence without charity can become mere calculation, and fortitude mere stubbornness. Stores become a hoard
      unless charity orders them toward someone. With charity, the same prudence and the same stores become a
      household's means of service.
    </p>
    <p>
      <em>Justice renders each his due.</em> Charity gives beyond what is owed; justice makes sure what is owed is
      given first. Aquinas accepts the classical definition of justice as “the perpetual and constant will to render to
      each one his right”: not one fair deed, but a settled will. In a crisis, justice means the household's own
      dependents are provided for, promises are kept, what is lent comes back, and no one gives away what is not theirs
      to give. Charity without justice can become careless; justice without charity grows cold. Together they let a
      family be generous and trustworthy at once.
    </p>
    <p>
      Adjuvandum serves the household first, then its circles of obligation: extended family, neighbors, parish, and
      town. It meets each need at the closest capable circle, favors producing over only storing, marks what is held
      for giving or lending, keeps a giving reserve, records help as gift rather than debt, asks the head of household
      to approve every gift (so that giving stays just), and warns against both hoarding and leaning on others for what
      the household could do itself. Households stay equal peers, with no central owner or coordinator. <span
      class="source">Sources: Aristotle, <cite>Politics</cite> I.2; Aquinas, <cite>On Kingship</cite> (<cite>De
      Regno</cite>) I.1 and <cite>Summa Theologiae</cite> II-II q.23 a.8, q.58 a.1; Easterbrook, “The Effect of Emotion
      on Cue Utilization and the Organization of Behavior,” <cite>Psychological Review</cite> (1959); Fredrickson, “The
      Role of Positive Emotions in Positive Psychology: The Broaden-and-Build Theory of Positive Emotions,”
      <cite>American Psychologist</cite> (2001); 1 John 4:18, Douay-Rheims.</span>
    </p>
  </details>

  <details id="p-ecology" bind:open={open[4]}>
    <summary><h3>5. Ecological Systems (Piety)</h3></summary>
    <p>
      The family's recovery depends on more than the family. Whether the school reopens, whether a parent's employer
      pays through the outage, whether the county clears the road: each shapes the household's days, though the
      household controls none of it. Urie Bronfenbrenner (1917–2005), a Cornell psychologist who served on the
      committee that planned Head Start, held that a person cannot be understood apart from the settings that surround
      them. In <cite>The Ecology of Human Development</cite> (1979) he pictured those settings as systems nested one
      inside the next, and he later added time as a dimension of its own. The <strong>microsystem</strong> is the
      settings a person lives in day to day: home, parish, school, work. The <strong>mesosystem</strong> is the links
      between them, such as a home and a school that know each other's plans. The <strong>exosystem</strong> is the
      settings a person never enters that still shape their life: a parent's employer, the power company, the county's
      emergency managers. The <strong>macrosystem</strong> is the wider culture, with its beliefs, laws and economy.
      The <strong>chronosystem</strong> is change over time: a child growing old enough to carry a pack, a grandparent
      growing too frail for the basement stairs, and an emergency passing from the event itself through recovery and
      rebuilding.
    </p>
    <p>
      The lens honors the family as the first society. The household stands at the center, and each wider circle can
      strengthen or strain it. It also mirrors subsidiarity's ordering of nearer and farther communities.
    </p>
    <p>
      <strong>Piety</strong> is the virtue of this lens. Aquinas places it next after religion: the honor and service
      owed to our parents and our country, because they are, after God, “the principles of our being and government.”
      Piety teaches that we did not make ourselves. We owe something to the circles that formed us, nearest first, and
      to the elders whose care is now ours to give. Bronfenbrenner draws the map of those circles, and piety tells us
      what we owe within it.
    </p>
    <p>
      Adjuvandum sorts relationships into circles from the household outward, and it maps the outside systems the
      household depends on. It follows each person's life stage as children grow and elders age. It treats an
      emergency as a passage through time, from preparation through the event to recovery, rebuilding and adaptation,
      each stage asking something different of the household. <span class="source">Sources: Bronfenbrenner, <cite>The
      Ecology of Human Development: Experiments by Nature and Design</cite> (1979); Aquinas, <cite>Summa
      Theologiae</cite> II-II q.101.</span>
    </p>
  </details>

  <details id="p-network" bind:open={open[5]}>
    <summary><h3>6. Network Science (Affability)</h3></summary>
    <p>
      When the phones go quiet, news and help travel the way they always have: person to person. Who learns first that
      the parish hall has heat, and who can bring a chainsaw to the fallen tree, depends on who knows whom. Network
      science studies how things are connected. It began in 1736, when Leonhard Euler proved that no walk through
      Königsberg could cross each of its seven bridges exactly once, by reducing the city to points and the lines
      between them. The same picture now describes power grids, supply chains and human communities as <strong>nodes
      and ties</strong>. Mark Granovetter (1973) showed that weak ties are often the bridges through which news and help
      travel between groups: the coworker in the next town, the mechanic, the cousin's neighbor. A
      <strong>bridge</strong> is a tie that alone connects one cluster to another; lose it and a group is cut off.
      <strong>Hubs</strong> are nodes with many ties, and Réka Albert, Hawoong Jeong and Albert-László Barabási (2000)
      found that networks with hubs shrug off random failures but break apart quickly when their hubs are lost. Daniel
      Aldrich (2012) found that after disasters the communities rich in <strong>bonding</strong> ties (within a close
      group), <strong>bridging</strong> ties (across groups) and <strong>linking</strong> ties (to people who hold
      authority or resources) recovered faster. Close ties carried survivors through the first days, while bridging
      and linking ties drove the long recovery.
    </p>
    <p>
      The head of household tends the family's network as a steward tends land: knowing who can be counted on, mending
      ties before they are needed, and making sure no one person or link is all that holds the family to help.
    </p>
    <p>
      <strong>Affability</strong> is the virtue of this lens. Aquinas treats it as a kind of friendliness owed to
      everyone: not the full friendship of close companions, but conducting oneself becomingly toward all one meets, in
      word and deed. It is a part of justice, since people who live together owe each other that much. Affability keeps
      weak ties alive: the greeting to the mechanic, the thank-you to the county clerk, the visit to the neighbor one
      barely knows. Those are the bridges that carry help when it is most needed.
    </p>
    <p>
      Adjuvandum records how far each relationship can be relied on in a crisis, and whether a contact is a person or
      an organization. It finds the single people or ties whose loss would cut the household off, and tests what
      happens if the three most important bridges are unavailable. It counts the household's bonding, bridging and
      linking ties, and sets a succession order so responsibilities pass smoothly when someone cannot act. <span
      class="source">Sources: Granovetter, “The Strength of Weak Ties” (1973); Albert, Jeong and Barabási, “Error and
      attack tolerance of complex networks” (2000); Aldrich, <cite>Building Resilience: Social Capital in Post-Disaster
      Recovery</cite> (2012); Aquinas, <cite>Summa Theologiae</cite> II-II q.114.</span>
    </p>
  </details>

  <details id="p-complexity" bind:open={open[6]}>
    <summary><h3>7. Complexity Science (Humility)</h3></summary>
    <p>
      The storm teaches one more lesson: things fail together. The power goes, so the charger stops; a day later the
      phones die, so no one can call the neighbor whose generator might have kept the freezer cold. Complexity science
      studies systems made of many interacting parts, whose behavior as a whole cannot be read off any one part. It
      took shape as a field in 1984, when scientists including George Cowan and Murray Gell-Mann founded the Santa Fe
      Institute to study such systems across physics, biology and economics. A household and its street are such a
      system. Much of what happens there is <strong>emergent</strong>: a pattern no one plans, such as a street that,
      without any meeting, starts checking on its elders. <strong>Feedback</strong> loops build or steady it: practice
      brings speed and speed brings confidence, while rationing slows the draw on stores. Failures
      <strong>cascade</strong> from one system to the next unless <strong>redundancy</strong>, a second way to do what
      matters, stops the chain. And there are <strong>tipping points</strong>, thresholds where a slow strain turns
      suddenly into collapse, as when reserves fall below what a household can recover from.
    </p>
    <p>
      Not every situation calls for the same response. Dave Snowden's Cynefin framework (1999; with Mary Boone, 2007),
      named for the Welsh word for habitat, sorts situations by how well cause and effect can be known. In a
      <strong>clear</strong> situation the right answer is plain: follow the plan. In a <strong>complicated</strong>
      one, finding it takes expertise. In a <strong>complex</strong> one the answer shows only looking back, so one
      tries small, safe steps and watches. In a <strong>chaotic</strong> one there is no time to think, and one acts
      first to stop the harm.
    </p>
    <p>
      <strong>Humility</strong> is the virtue of this lens. Aquinas describes it as the virtue that tempers the mind, so
      that it does not reach for great things beyond right reason. Humility does not deny the household's strength; it
      measures that strength truly. No plan foresees everything. The prudent household prepares for the disasters it
      can name, and it builds the general strength (skills, varied means and good neighbors) to meet the ones it
      cannot. Humility also makes a household teachable. Aquinas counts docility, the readiness to learn from others,
      among the parts of prudence. A humble household learns from every drill and from those who know more.
    </p>
    <p>
      Adjuvandum maps what each household system depends on and follows a failure through every system it would bring
      down. It measures how varied the household's ways of meeting each need are, weighs readiness for named disasters
      against readiness for surprise, charts whether practice is making drills faster, and shows how near each lifeline
      is to its tipping point. Each hazard can carry a trigger set in calm, and each review can name the kind of
      situation it was. <span class="source">Sources: Snowden and Boone, “A Leader's Framework for Decision Making,”
      <cite>Harvard Business Review</cite> (2007); Shannon, “A Mathematical Theory of Communication,” <cite>Bell System
      Technical Journal</cite> (1948); Aquinas, <cite>Summa Theologiae</cite> II-II q.161, q.49.</span>
    </p>
  </details>

  <details id="p-gametheory" bind:open={open[7]}>
    <summary><h3>8. Game Theory (Gratitude)</h3></summary>
    <p>
      On the fourth day the road out is still blocked by a fallen oak. If every household on the street sends someone
      with a saw, the road is open by noon; if one stays home to guard its own woodpile, the rest cannot finish, and
      each is tempted to stay home too. Down the street a neighbor has fuel to spare and needs medicine; the family has
      medicine and needs fuel. What each should do depends on what the others will do. Game theory studies exactly
      this: choices that meet other people's choices. John von Neumann and Oskar Morgenstern founded it as a field in
      <cite>Theory of Games and Economic Behavior</cite> (1944), and John Nash (1950) described the
      <strong>equilibrium</strong> in which no one gains by changing course alone. In the <strong>prisoner's
      dilemma</strong>, worked out at the RAND Corporation in 1950, two people who each look only to themselves both
      end worse off than if they had trusted each other. In Rousseau's <strong>stag hunt</strong> (1755), hunters who
      all hold their posts take the stag, but one who leaves for a hare spoils it for all: shared efforts need
      <strong>assurance</strong>. Robert Axelrod's tournaments (1980; <cite>The Evolution of Cooperation</cite>, 1984)
      found that in dealings that repeat, the strategy that did best began kindly, returned kindness, answered wrong,
      and forgave quickly: <strong>reciprocity</strong>. Thomas Schelling (1960) showed that people who cannot talk
      still meet if they share a <strong>focal point</strong>, the answer everyone expects: the same corner, the same
      hour. And <strong>maximin</strong> chooses the course whose worst outcome is best, the prudence of a household
      that cannot afford to lose. Two simpler games belong beside these. When two must share one thing, one divides
      and the other chooses, and neither can call the result unfair: <strong>cut and choose</strong>. And when one
      errand serves everyone, as when the lights go out and someone must walk to tell the power company, each is
      tempted to wait for another to go: the <strong>volunteer's dilemma</strong>.
    </p>
    <p>
      Game theory describes how people choose; it does not say how they ought to. It is ordered here under Catholic
      Social Teaching, as a servant of charity and justice, never as their master. Its models often assume people who
      seek only their own advantage; the Church teaches that a person is made for communion, and that an economy
      cannot be ruled by competition alone, but must be governed by justice and charity toward the common good (Leo
      XIII, <cite>Rerum Novarum</cite>, 1891; Pius XI, <cite>Quadragesimo Anno</cite>, 1931). So the household uses
      game theory to see clearly, not to take advantage: to understand why a neighbor hesitates, to make its own
      promises credible, to set the meeting places everyone will remember, and to bargain without ever trading on
      another's need. Aquinas teaches that in buying and selling a thing must go for what it is worth, not for what
      another's distress will pay, and that justice in exchange is owed to everyone.
    </p>
    <p>
      <strong>Gratitude</strong> is the virtue of this lens. Aquinas places it among the parts of justice: the return of
      good for good received, given freely and in proportion, and given first by the one who received more. Gratitude
      is what turns the arithmetic of reciprocity into friendship. It remembers the neighbor who lent the generator, and
      repays it before being asked. It answers a wrong justly, but readily forgives. And where justice ends, charity
      goes further: it gives to those who cannot give back.
    </p>
    <p>
      Adjuvandum weighs the help the household gives and receives with each tie, and flags kindness not yet returned.
      It checks that everyone the plans rely on outside the household has said yes aloud, sets the meeting points and
      defaults the family would choose without a word, names who goes on each errand the street depends on, and finds
      each scenario's worst case. At the Table, a lot two households share is divided by cut and choose. It shows what the household
      brings to an exchange, what it lacks, and how long it can hold without trading, and it offers the just price and
      the Gospel's way of settling a quarrel. <span class="source">Sources: von Neumann and Morgenstern, <cite>Theory of
      Games and Economic Behavior</cite> (1944); Nash, “Equilibrium Points in n-Person Games” (1950); Rousseau,
      <cite>Discourse on the Origin of Inequality</cite> (1755); Axelrod, <cite>The Evolution of Cooperation</cite>
      (1984); Schelling, <cite>The Strategy of Conflict</cite> (1960); Nordstrom, <cite>Introduction to Game Theory: A
      Discovery Approach</cite> (2020, in the Library); Leo XIII, <cite>Rerum Novarum</cite> (1891); Pius
      XI, <cite>Quadragesimo Anno</cite> (1931); Aquinas, <cite>Summa Theologiae</cite> II-II q.106, q.77, q.61.</span>
    </p>
  </details>
</section>

<section class="card" aria-labelledby="terms-h" id="terms-of-use">
  <h2 id="terms-h">Terms of Use</h2>
  <TermsOfUse />
</section>

<section class="card" aria-labelledby="version-h">
  <h2 id="version-h">This copy</h2>
  <dl>
    <dt>Created by</dt>
    <dd>
      <span>Brother Peter Longo, T.O.P.</span>
      <span class="donate">
        · Donations welcome:
        <a href="#buy-me-a-coffee" onclick={openDonation}>Buy me a coffee</a>
        <span class="hint">({DONATION_SHOWN}, opens in your web browser; every feature stays free)</span>
      </span>
      {#if donateNote}<span class="hint" role="status">{donateNote}</span>{/if}
    </dd>
    <dt>Version</dt>
    <dd>{info?.version ?? '…'}</dd>
    <dt>Built</dt>
    <dd>{info?.buildDate ?? '…'}</dd>
    <dt>License</dt>
    <dd>
      Free and open source under the GNU General Public License, version 3 or (at your option) any later version (GPL-3.0-or-later). Anyone may use, study,
      change and share Adjuvandum; every changed copy that is shared must stay under the same license, with its
      source, and keep this credit. Copyright © 2026 Brother Peter Longo, T.O.P. Comes with no warranty.
    </dd>
    <dt>Source code</dt>
    <dd>github.com/mrandersen9889-art/adjuvandum <span class="hint">(type it into a web browser on any computer; the app itself never goes online)</span></dd>
    <dt>Privacy</dt>
    <dd>
      No accounts, no servers, no tracking. Your household’s records live in an encrypted database on this computer,
      opened only with your PIN or recovery key, and backups are encrypted the same way. The reference data (USDA, Health
      Canada, the National Academies, the U.S. Census and others listed under Credits) comes built in. The app itself
      reaches the internet only when you press one of three buttons: Check for newer data, Download radio data for this
      address, and Save radio files to a stick (the same files, for a household without internet). Buy me a coffee opens
      your web browser. The downloads fetch public files for the whole country and sort them here, so your address is
      never sent. Information leaves this computer only for households you have met in person, over your own Wi-Fi, Bluetooth,
      a stick or QR codes, sealed so only they can read it, and only what you choose to share. Reports and printouts you
      make are not encrypted; keep them as carefully as the paper they replace.
    </dd>
  </dl>
</section>

<section class="card" aria-labelledby="credits-h">
  <h2 id="credits-h">Credits and licenses</h2>
  <div class="table-scroll"><table>
    <caption class="sr-only">Bundled fonts, libraries and data</caption>
    <thead>
      <tr><th scope="col">Component</th><th scope="col">Used for</th><th scope="col">License</th></tr>
    </thead>
    <tbody>
      {#each CREDITS as c (c.name)}
        <tr><th scope="row">{c.name}</th><td>{c.use}</td><td>{c.license}</td></tr>
      {/each}
    </tbody>
  </table></div>
</section>

<section class="card done" aria-labelledby="done-h">
  {#if firstLaunch && oncontinue}
    <h2 id="done-h">Finished reading?</h2>
    <p>
      Next, the Tutorial shows you around the app's features. You can come back to this page any time from the sidebar's
      lower-left corner (About).
    </p>
    <div class="row">
      <button type="button" class="primary" onclick={toTutorial}>Go to the Tutorial</button>
      <button type="button" onclick={oncontinue}>Continue to the dashboard</button>
    </div>
  {:else}
    <h2 id="done-h">Find your way around</h2>
    <p>The Tutorial walks you through the app's features, screen by screen.</p>
    <p><a href="#tutorial" onclick={(e) => (e.preventDefault(), toTutorial())}>Go to the Tutorial</a></p>
    <p>The Menu map shows the whole app on one page, in the sidebar's order, and opens any screen.</p>
    <p><a href="#menumap" onclick={(e) => (e.preventDefault(), go('menumap'))}>Open the Menu map</a></p>
  {/if}
</section>

{#if firstLaunch}
  <!-- First launch (author, 2026-12-02): About is optional but recommended; the Tutorial follows either way. -->
  <dialog bind:this={welcome} class="welcome" aria-labelledby="welcome-h" aria-describedby="welcome-p">
    <h2 id="welcome-h">Welcome to Adjuvandum</h2>
    <p id="welcome-p">
      You will now be sent to the About page. It is optional, but recommended: read it to understand the nature of the app
      and the thought behind building it. Either way, you will then be invited to a navigational tutorial to familiarize
      yourself with the app's features.
    </p>
    <div class="row">
      <button type="button" onclick={toTutorial}>Skip the About section, go to the Tutorial</button>
      <button type="button" class="primary" onclick={startReading}>Read the About section first</button>
    </div>
  </dialog>
{/if}

<style>
  .welcome {
    max-width: 30rem;
    border: 1px solid var(--divider);
    border-radius: 0.4rem;
    background: var(--surface, var(--bg));
    color: var(--text);
    padding: 1rem 1.25rem;
  }
  .welcome::backdrop {
    background: rgb(0 0 0 / 0.5);
  }
  .done {
    margin-top: 1.5rem;
  }
  blockquote {
    margin: 0;
    font-size: 1.15rem;
  }
  blockquote footer {
    color: var(--text-muted);
    font-size: 0.95rem;
  }
  .verse {
    border-left: 0.35rem solid var(--accent);
  }
  .fold-all {
    margin: 0.6rem 0 0.2rem;
  }
  .principles details {
    border-top: 1px solid var(--divider);
  }
  .principles summary {
    cursor: pointer;
    padding: 0.5rem 0;
    margin-left: 1.2rem;
  }
  .principles summary h3 {
    display: inline;
    margin: 0;
    font-size: 1.15rem;
  }
  .principles details[open] > summary {
    margin-bottom: 0.3rem;
  }
  .principles .source {
    color: var(--text-muted);
    font-size: 0.95rem;
  }
  .signature {
    font-style: italic;
    text-align: right;
    margin: 0;
  }
  dl {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.3rem 1.5rem;
    margin: 0;
  }
  dt {
    font-weight: 700;
  }
  dd {
    margin: 0;
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th,
  td {
    text-align: left;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--divider);
    vertical-align: top;
  }
  thead th {
    color: var(--text-muted);
  }
</style>
