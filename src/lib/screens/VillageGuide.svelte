<!--
  How the Village works (author, 2026-11-27): a permanent page, not only a tutorial, on connecting
  with other households and how the Village and the Fellowship work. Plain words, short steps.
  The rules it describes live in src-tauri/src/community (peers.rs, share.rs, nearby.rs, requests.rs,
  visit.rs, table.rs, exchange.rs). Brought up to date 2026-11-30: the four Village tabs, the Table's
  Seal and part, Just received, changing and reopening, and finding each other on the network.
-->
<script lang="ts">
  import VillageTabs from '../components/VillageTabs.svelte';
  import { go } from '../stores/nav.svelte';
</script>

<h1 id="screen-title" tabindex="-1">How the Village works</h1>
<VillageTabs />
<p class="lead">
  Households who know and trust each other, helping each other: no server, no one in charge, nothing on the internet. Each household keeps its own
  records and shares only what it chooses, with the households it chooses.
</p>
<p class="jump">
  <a href="#vg-screen">The Village screen</a> · <a href="#vg-circles">The two circles</a> · <a href="#vg-meet">Meeting a household</a> · <a href="#vg-prep">Before you go</a> ·
  <a href="#vg-twice">Each time you meet: the Table</a> · <a href="#vg-seats">Several households</a> ·
  <a href="#vg-requests">Requests</a> · <a href="#vg-true">Keeping ties true</a> · <a href="#vg-lost">A lost or stolen computer</a> ·
  <a href="#vg-notfound">If the other household is not found</a> · <a href="#vg-bt">Bluetooth between two laptops</a> · <a href="#vg-other">Other ways</a>
</p>

<section class="card" aria-labelledby="vg-screen">
  <h2 id="vg-screen">The Village screen</h2>
  <p>Four tabs, in the order you use them:</p>
  <ul>
    <li><strong>Start here:</strong> 1, Meet a new household (once); 2, Prepare for a visit (it shows which households a visit is ready for); 3, Go to the Table; 4, Record help.</li>
    <li><strong>Records:</strong> Exchanges (the receipts, and what is still owed), Requests, and the Aid ledger.</li>
    <li><strong>Households:</strong> This household (your words, your card, your key) and Paired households (what each one sees).</li>
    <li><strong>Other ways to swap:</strong> the USB stick, for when the computers cannot reach each other.</li>
  </ul>
</section>

<section class="card" aria-labelledby="vg-circles">
  <h2 id="vg-circles">The two circles</h2>
  <h3>The Village</h3>
  <p>Every household you have met in person and paired with. You choose, household by household, what they see:</p>
  <ul>
    <li>how many days each lifeline holds (water, food, power and the rest), and how many people it feeds;</li>
    <li>what you have extra and what you lack, by category;</li>
    <li>how many of you hold each skill (no names);</li>
    <li>each person's work, roles and what they can teach;</li>
    <li>outside contacts, ticked one by one; and the aid ledger between you.</li>
  </ul>
  <h3>The Fellowship</h3>
  <p>
    The households of your village you would stand beside: close friends who plan together. They also see who holds each skill, by name, and your
    town (never the street). To move a household up, trust must have been reconfirmed in person within the year. It is also advised that help has gone
    both ways about three times in a year, and that you have practiced together at least once: a drill, a skill session, a meal from stores.
  </p>
  <p class="never"><strong>Never shared, with anyone:</strong> your items, how many you have, where they are kept, and your street address.</p>
  <h3>Both of you agree</h3>
  <p>
    Before anything is shared, the heads of the household tick their names to show they have talked it over. If one is missing or has died, the other
    decides; if neither can, the next in the household's succession.
  </p>
</section>

<section class="card" aria-labelledby="vg-meet">
  <h2 id="vg-meet">Meeting a household (once, in person)</h2>
  <ol>
    <li>
      Sit together, each at your own computer. The two computers find each other in one of two ways, and you do not have to choose:
      <ul>
        <li><strong>Same Wi-Fi:</strong> both on the same network. A phone's hotspot will do; it does not need the internet.</li>
        <li>
          <strong>Bluetooth:</strong> when there is no network at all, as in an outage. Within about 30 feet of each other, with Bluetooth on in
          Windows. <strong>Pair the two computers once</strong>, the first time: on one of them, Start › Settings › Bluetooth &amp; devices ›
          Add device › Bluetooth, choose the other computer, check that both screens show the same code, and press Connect (accept on the other).
          Pair in Settings, not from the Bluetooth list on the taskbar (that list is for headphones; it connects and drops again).
          After that, the app finds the other computer by itself whenever both of you press the button.
        </li>
      </ul>
    </li>
    <li>Both of you open <strong>Village › Start here</strong> and press <strong>1, Meet a new household</strong>, then <strong>Meet nearby</strong>.</li>
    <li>
      <strong>Check the number.</strong> Both screens show a six-digit number. Look at each other's screens side by side: it must be the same.
    </li>
    <li>Choose what to share (the basics are ticked for you), and both of you agree.</li>
    <li>Then both press <strong>3, Go to the Table</strong>: your news crosses as soon as you sit down.</li>
  </ol>
  <h3>Why the number matters</h3>
  <p>
    Each computer works the number out by itself, from the two cards it actually received. If another computer nearby, on the network or by Bluetooth, slipped its own
    card in between, pretending to be your neighbor, your two screens would hold different cards and show different numbers. <strong>If the numbers
    differ, do not finish.</strong> Try Meet nearby again; if they still differ, meet with the USB stick instead.
  </p>
  <p>
    A copied card is harmless by itself: it carries no secret key, so whoever copied it can neither open your news nor send news in that household's
    name. Every package between households is sealed so only the other household can open it, and signed so any change is caught.
  </p>
</section>

<section class="card" aria-labelledby="vg-prep">
  <h2 id="vg-prep">Before you go: prepare for a visit</h2>
  <p>
    On <strong>Village › Start here › 2, Prepare for a visit</strong>, choose the household. The app shows everything it could tell
    them today, ticked: your days of coverage, what you have extra and what you lack, skills, work and roles, contacts and the help between you.
  </p>
  <ol>
    <li><strong>Sit down together</strong>, the heads of the household, and untick anything this household should not see.</li>
    <li>
      <strong>Make your list:</strong> what to bring, lend or do for them; what to ask them for; what to talk over; what to promise. Loans due back and open
      requests between you are shown beside it.
    </li>
    <li>
      <strong>Agree once, here.</strong> Anyone in the household can jot things on the list in between; if it changes after you agree, the app asks
      you to agree again before you go.
    </li>
  </ol>
  <p>
    Then, when you are together, <strong>Go to the Table</strong>: your list waits at the top of <em>You have</em>. <strong>Lay down the whole list</strong>
    puts it all on the table in one press (anything that needs a reason or a date is left for you to choose by hand), and each line shows
    <em>ON THE TABLE</em> once it is down. What you promised to bring shows how many you have now.
  </p>
</section>

<section class="card" aria-labelledby="vg-twice">
  <h2 id="vg-twice">Each time you meet: the Table</h2>
  <ol>
    <li>
      <strong>When you are together, both press 3, Go to the Table</strong>, each on your own computer, on the same Wi-Fi. The Table opens in its own
      window and finds the other household; your news crosses at once, so you talk from today's figures, not last month's.
    </li>
    <li>
      <strong>Lay things on the table.</strong> <em>You have</em> (right) is your own inventory, skills and the list you prepared; only you see it.
      <em>They have</em> (left) is what they shared and what they put on their list for you. Choose something to put it on the table: a gift, a loan
      with a date due back, work, a lesson, information. Choose something of theirs to ask for it. Each of you can answer each line: yes, no, or let's
      talk it over.
    </li>
    <li>
      <strong>The buttons follow you.</strong> Beside the table, a line says what comes next ("Waiting for them to accept", "They proposed…"), and only the
      buttons that fit that moment are shown; the rarer ones (ask what they need, make it a gift, save as a draft, leave) wait under <em>More</em>.
      <strong>Ctrl+Enter</strong> proposes, or accepts their proposal.
    </li>
    <li>
      <strong>Propose, then accept.</strong> One of you proposes the whole table; the other accepts, or counters by changing something. One head may
      agree to what was prepared; anything new, and any loan longer than 30 days, needs every head. Before you propose or accept, the Table shows how
      your own coverage would change.
    </li>
    <li>
      <strong>Check the number.</strong> Once accepted, both screens show the same six-digit number: you both hold the same record. If the numbers differ,
      cancel and sit down again.
    </li>
    <li>
      <strong>Made a mistake?</strong> Before you accept, <em>Change</em> or <em>Take back</em> any line you put down. After accepting, and until you seal,
      either of you can <em>Reopen to change something</em>: the agreement is withdrawn on both computers, you fix it, and propose again (a new number).
    </li>
    <li>
      <strong>Seal and part.</strong> A window shows the terms before anything happens: what is <em>handed over today</em> (and how your inventory
      changes, for example "3 → 2 on hand") and what is <em>owed later</em> (work, lessons, goods on a later date, loans coming back). Press
      <strong>Seal and part</strong> and it all happens in one step: what you give leaves your inventory (a loan until it comes back), the same entry
      goes into both aid ledgers, and the window closes with the connection.
    </li>
    <li>
      <strong>Put away what you received.</strong> It is already counted in your inventory, waiting at <em>Just received</em>. Inventory › Just received
      asks you to check each one (its name, category and dates) and choose where it is kept; the "!" window reminds you until it is done.
    </li>
    <li>
      <strong>Lessons and work carry on after the Table.</strong> A lesson is always a skill, chosen from the skills your household holds at
      "Practiced" or better; you may name who will teach, and the other household sees that name. A lesson you receive goes on your <em>Goals</em>
      ("Have Tony Testy teach you canning"): add who will learn, and when you mark it done, the skill is added to their profile and the Skills page
      at <em>Novice</em>. A lesson you give goes on your Goals too ("Teach canning to …"), since a second household that can do it is redundancy for
      you both. Work done for you goes on your <em>Tasks</em>; marking it done records that it was received.
    </li>
    <li>
      <strong>Later:</strong> Village › Records › Exchanges keeps the receipt, and <em>Still owed</em> at the top lists what is left. Mark your own work
      or goods <em>Done</em> when it happens.
    </li>
  </ol>
  <p>
    Some things never go on the table: prescription medicines, and carrot-family plants (their deadly look-alikes are too close). Firearms and ammunition
    stay hidden unless both heads turn them on in Settings. Giving below your 3-month supply asks you for a reason first; it never stops you.
  </p>
</section>

<section class="card" aria-labelledby="vg-seats">
  <h2 id="vg-seats">Several households at one table</h2>
  <p>More than two households can sit at the Table together.</p>
  <ul>
    <li><strong>A Fellowship table:</strong> you pick who comes, up to 9 households counting yours.</li>
    <li><strong>A Village meeting:</strong> anyone you have paired with can sit down, as many as come.</li>
  </ul>
  <ol>
    <li>Everyone goes to <strong>Village › 3, Go to the Table</strong>, opens <strong>Several households at one table</strong>, and makes the same choice.</li>
    <li>The top of the Table shows everyone who sat down. Click a household to deal with them. You deal with one household at a time.</li>
    <li><strong>They have</strong> lists what everyone offers, with whose it is. If two households have the same thing, a <strong>From</strong> list lets you pick whose to ask.</li>
    <li>Each pair of households keeps its own record and its own six-digit number. No one sees another pair's business.</li>
    <li><strong>Who goes?</strong> lists the errands that help everyone. Press <strong>We'll go</strong> so nobody waits for someone else.</li>
  </ol>
  <p class="hint">At a Village meeting you can only see and deal with households you have met. The Table counts the others; meet them first (1, Meet a new household).</p>
</section>

<section class="card" aria-labelledby="vg-requests">
  <h2 id="vg-requests">Requests</h2>
  <p>
    On <strong>Village › Records › Requests</strong>, post something you need or can offer, in plain words, to the households you tick. It travels the next time you sit at the
    Table or swap news. They answer <strong>We can help</strong>, and you see who can fill it, and why, on your side. An urgent need from another household shows
    in the <strong>!</strong> window until you answer it.
  </p>
  <p>
    A household that speaks for a group (a parish, a CERT team, a co-op) may pass a request along to the rest of its village, but only if you allowed
    it when posting. Your signature goes with it, so no one on the way can change it.
  </p>
</section>

<section class="card" aria-labelledby="vg-true">
  <h2 id="vg-true">Keeping ties true</h2>
  <ul>
    <li>What a household shared goes <strong>stale after 30 days</strong> and is <strong>removed after 90</strong>: a reason to visit.</li>
    <li>Trust is <strong>reconfirmed in person once a year</strong>. Until then, a household counts as unsure in every report and plan.</li>
    <li>Each Fellowship household is checked <strong>twice a year</strong>: are you still close?</li>
    <li>You can revoke a pairing at any time (Village › Households › Paired households); sharing stops at once.</li>
  </ul>
</section>

<section class="card" aria-labelledby="vg-other">
  <h2 id="vg-other">Other ways to meet and swap</h2>
  <p>
    Meet nearby and the Table use Wi-Fi and Bluetooth. If neither works (no network, a computer with no Bluetooth, or one that will not
    connect): a <strong>USB stick</strong> carries the same sealed packages (hand it over and back), and <strong>QR codes</strong> pass them by camera.
    The USB stick is on the <em>Other ways to swap</em> tab; QR codes are under <em>Other ways to swap news</em> on Start here. When meeting this way, each of you reads your six words aloud from your own screen, and the other
    types them.
  </p>
</section>

<h2 class="group">When something goes wrong</h2>
<p class="hint group-hint">The other household is not found, the network is down, or a computer is lost.</p>

<section class="card" aria-labelledby="vg-notfound">
  <h2 id="vg-notfound">If the other household is not found</h2>
  <p>When you press Meet nearby or Go to the Table, both computers call out on the Wi-Fi once a second for three minutes. If they never find each other, check these, in order:</p>
  <ol>
    <li>
      <strong>The same Wi-Fi.</strong> Both computers must be on the same network, and not a "guest" one (guest Wi-Fi keeps devices from seeing each other).
      After 30 seconds the app shows this computer's network address, like 192.168.0.16. On the other computer, the first three numbers should be the same.
    </li>
    <li>
      <strong>Let Adjuvandum through the firewall.</strong> The first time, Windows asks whether to allow Adjuvandum on networks: tick <em>both</em> boxes and
      press <strong>Allow</strong>. If you missed it: press Start, type <strong>Allow an app through Windows Firewall</strong>, open it, press
      <strong>Change settings</strong>, find Adjuvandum and tick both <em>Private</em> and <em>Public</em>, then press OK. Do this on both computers.
    </li>
    <li><strong>Press the button on both computers</strong> within a minute or two of each other.</li>
  </ol>
  <p>Nothing on the network can be read by anyone else: what passes between the two computers is sealed for the other household alone.</p>
  <p>
    <strong>Adjuvandum never changes your computer's settings.</strong> It never switches Wi-Fi, Bluetooth or airplane mode on or off. It only listens
    for the other household while the Meet or Table window is open, and stops the moment the window closes or after three minutes. If Wi-Fi is off,
    the app tells you and you turn it on yourself in Windows (the Wi-Fi icon at the bottom right of the screen). Bluetooth follows the same rule:
    if it is off, the app says so and you turn it on in quick settings. The app looks over Wi-Fi and Bluetooth at once; the first to connect is used.
  </p>
  <h3 id="vg-adapters">A computer with more than one network adapter</h3>
  <p>
    A <strong>network adapter</strong> is the part of a computer that connects to Wi-Fi or a cable. Some computers have two. For example, the
    laptop's own Wi-Fi, plus a USB Wi-Fi stick plugged in. Adjuvandum never turns these on or off. But Windows sometimes does by itself, like
    after Wi-Fi is turned off and on, after a restart, or after an update.
  </p>
  <p>
    So Adjuvandum checks which ones are connected when you open Meet nearby or the Table, and again when you close it. If something changed,
    or more than one is connected, a message shows at the top of the screen.
  </p>
  <p>To check which one is connected:</p>
  <ol>
    <li>Click <strong>Start</strong>. Type <strong>View network connections</strong>. Open it.</li>
    <li>Find the one you use (for example, the USB one). It should say it is connected.</li>
    <li>
      Do you never want the other one used (an old one that gives trouble)? Right-click it and choose <strong>Disable</strong>. Windows keeps it
      off until you turn it back on (right-click, <strong>Enable</strong>).
    </li>
  </ol>
</section>

<section class="card" aria-labelledby="vg-bt">
  <h2 id="vg-bt">Bluetooth between two laptops</h2>
  <p>
    No Wi-Fi? Two laptops can still meet and use the Table by Bluetooth. First, you connect the two laptops to each other one time. This is
    called <strong>pairing</strong>. After that, they remember each other. Adjuvandum never does this for you. You do it in Windows Settings.
  </p>

  <h3>Step 1: Pair the two laptops (only once)</h3>
  <ol>
    <li>On <strong>both</strong> laptops, open <strong>Settings</strong>. Click <strong>Bluetooth &amp; devices</strong>. Turn <strong>Bluetooth</strong> on.</li>
    <li>
      Pick one laptop to be <strong>Laptop A</strong>. On Laptop A, click <strong>Devices</strong>. Find <strong>Bluetooth devices
      discovery</strong> and set it to <strong>Advanced</strong>. Leave this page open.
    </li>
    <li>
      Find Laptop A's name. On Laptop A, open <strong>Settings › System › About</strong>. The name is at the top (it looks like
      <em>DESKTOP-ABC1234</em>).
    </li>
    <li>On the other laptop (<strong>Laptop B</strong>), click <strong>Add device</strong>, then <strong>Bluetooth</strong>.</li>
    <li>
      Wait for Laptop A's name to show up, then click it. <strong>It may be listed under "Audio." That is OK.</strong> Pick it anyway.
      Do not use "Wireless display or dock" or "Everything else." Laptops do not show up there.
    </li>
    <li>A number (PIN) shows on both screens. Check that the numbers are the same.</li>
    <li>If they match, click <strong>Connect</strong> on Laptop B and <strong>Allow</strong> on Laptop A. Done! They are paired.</li>
  </ol>
  <p class="hint">
    You may see something called a "Personal Area Network." Do not use it for Adjuvandum. It is not faster, and it opens up your laptop more than needed.
  </p>
  <p class="hint">
    <strong>Pair in Settings, not from the taskbar.</strong> The Bluetooth list in the bottom right of the screen is made for headphones and
    mice. If you press Connect there for the other laptop, it connects and then drops again and again. That is normal, and it does not matter.
    Once paired, you never need to press Connect: the app makes its own link when you go to the Table. Windows may say "Paired"
    rather than "Connected." That is fine.
  </p>

  <h3>Step 2 (if needed): Send a file by Bluetooth</h3>
  <p>For example, to put Adjuvandum's installer on the other laptop. No USB stick is needed.</p>
  <ol>
    <li>
      On the laptop <strong>getting</strong> the file: open <strong>Settings › Bluetooth &amp; devices › Devices</strong>. Scroll down. Click
      <strong>Send or receive files via Bluetooth</strong>. Click <strong>Receive files</strong>. It says "Waiting." Leave it there.
    </li>
    <li>
      On the laptop <strong>sending</strong> the file: open the same thing, but click <strong>Send files</strong>. Pick the other laptop. Click
      <strong>Next</strong>. Click <strong>Browse</strong>, pick the file, then click <strong>Next</strong>.
    </li>
    <li>Wait. A big file (like the installer) takes 5 to 10 minutes. Keep the laptops close and open. Do not let them go to sleep.</li>
    <li>On the laptop getting the file: choose where to save it. <strong>Desktop</strong> is easiest. Click <strong>Finish</strong>.</li>
  </ol>
  <p class="hint">Did it fail? Start <strong>Receive files</strong> again on the laptop getting it first. Then send again.</p>

  <h3>Step 3: Go to the Table by Bluetooth</h3>
  <ol>
    <li>
      To make sure Bluetooth is used, on <strong>both</strong> laptops click the Wi-Fi icon (bottom right of the screen). Click your network.
      Click <strong>Disconnect</strong>. <strong>Do not turn Wi-Fi off.</strong> Turning it off can switch on a different Wi-Fi part
      inside the laptop that you don't want (see <a href="#vg-adapters">more than one network adapter</a>).
    </li>
    <li>On both laptops, open Adjuvandum. Go to <strong>Village › 3, Go to the Table</strong>. Pick the other household. Do this within one minute of each other.</li>
    <li>Wait about <strong>5 to 20 seconds</strong>. Finding each other takes longer by Bluetooth than by Wi-Fi.</li>
    <li>When you are seated, the middle of the Table says <strong>Connected by Bluetooth</strong>.</li>
    <li>Now everything you do at the Table shows up on the other laptop in under a second, just like on Wi-Fi.</li>
  </ol>

  <h3>If it is slow or stops working</h3>
  <ul>
    <li><strong>Too far apart:</strong> Bluetooth reaches about 30 feet, less through walls. Sit next to each other.</li>
    <li>
      <strong>A laptop went to sleep or the lid closed:</strong> the connection drops. The app tells you. Press <strong>Go to the Table</strong>
      again to sit back down. Anything you already agreed on is saved.
    </li>
    <li><strong>Bluetooth headphones or a mouse:</strong> they share Bluetooth and can slow it a little. It still works.</li>
    <li>
      <strong>Still not found after 30 seconds:</strong> check that Bluetooth is on for both. Check that each laptop shows the other under
      <strong>Bluetooth &amp; devices</strong>. If not, remove the pairing on both and do Step 1 again.
    </li>
  </ul>
</section>

<section class="card" aria-labelledby="vg-lost">
  <h2 id="vg-lost">A lost or stolen computer</h2>
  <p>
    A computer's PIN protects it: without it, nothing on it can be read. Still, if your computer is lost or stolen, <strong>tell the households you are
    paired with at once</strong>. They revoke the pairing with you, and you meet again in person once you have set up again.
  </p>
  <p>
    Save your household key file now (Village › Households › This household). With it and your recovery key, a rebuilt computer keeps the same household, and paired
    households see the same six words.
  </p>
  <p>If a neighbor tells you their computer is lost or stolen, revoke the pairing with them until you can meet again in person.</p>
</section>

<p class="actions">
  <button type="button" class="primary" onclick={() => go('community')}>Open the Village</button>
  <button type="button" onclick={() => go('fellowship')}>Open the Fellowship</button>
</p>

<style>
  .group {
    margin: 2rem 0 0.25rem;
  }
  .group-hint {
    margin-top: 0;
  }
  .lead {
    max-width: 48rem;
  }
  .jump {
    margin: 0.5rem 0 1rem;
  }
  .card {
    max-width: 52rem;
  }
  .never {
    border-left: 4px solid var(--accent);
    padding-left: 0.6rem;
  }
  ol li,
  ul li {
    margin: 0.3rem 0;
  }
  .actions {
    display: flex;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
</style>
