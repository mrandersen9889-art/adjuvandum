<!--
  Inventory › Radio › How radio works (author, 2026-11-30: "explaining Antennas, Frequencies, and
  Bands so people can understand how these work; what Repeaters are and other basic terms; tips for
  use and safety considerations"). Written for this app, in plain words, from the FCC's service rules
  (47 CFR Parts 95 and 97), NOAA Weather Radio, the U.S. Coast Guard and OSHA guidance. Direction finding (author,
  2026-11-30: "an understanding of Triangulation and how if you don't want to be found via radio what you need to do").
-->
<script lang="ts">
  let { onclose }: { onclose: () => void } = $props();
</script>

<section class="card guide" aria-labelledby="rg-h">
  <h2 id="rg-h">How radio works</h2>
  <p class="jump">
    <a href="#rg-freq">Frequencies and bands</a> · <a href="#rg-ant">Antennas</a> · <a href="#rg-rpt">Repeaters</a> · <a href="#rg-terms">Other words</a> ·
    <a href="#rg-lic">Licenses</a> · <a href="#rg-air">On the air</a> · <a href="#rg-tips">Tips</a> · <a href="#rg-safe">Safety</a> · <a href="#rg-df">Being found by radio</a>
  </p>

  <h3 id="rg-freq">Frequencies and bands</h3>
  <p>
    A radio sends and hears on a <strong>frequency</strong>, counted in megahertz (MHz): how many million times a second the wave swings. Two radios
    must be on the same frequency to hear each other. A <strong>channel</strong> is just a name for a frequency (FRS channel 20 is 462.675 MHz).
    A <strong>band</strong> is a range of frequencies that behave alike.
  </p>
  <ul>
    <li><strong>HF (3-30 MHz), "shortwave":</strong> bounces off the upper atmosphere, so it can reach hundreds or thousands of miles. How far changes with the time of day, the season and the sun. CB (27 MHz) and the ham HF bands are here.</li>
    <li><strong>VHF (30-300 MHz):</strong> mostly line of sight, a few miles to tens of miles. Carries well outdoors, over open ground and water. MURS, marine radio, aviation, NOAA Weather Radio and the ham 2-meter band are here.</li>
    <li><strong>UHF (300-3000 MHz):</strong> also line of sight, a bit shorter outdoors, but slips through buildings better. FRS, GMRS and the ham 70-centimeter band are here.</li>
  </ul>
  <p>Ham bands are often named by wavelength instead: the 2-meter band is about 144-148 MHz; 70 centimeters about 420-450 MHz.</p>

  <h3 id="rg-ant">Antennas</h3>
  <p>The antenna does more for range than the radio's power. A better antenna, mounted higher, helps both sending and hearing.</p>
  <ul>
    <li><strong>Height matters most</strong> at VHF and UHF: the signal travels in nearly straight lines, so getting the antenna above roofs, trees and hills reaches much further. Every few feet up helps.</li>
    <li><strong>Match the antenna to the band.</strong> An antenna is cut for a range of frequencies; on the wrong band it works poorly and can harm the radio's transmitter. Use antennas made for that radio and band.</li>
    <li><strong>The rubber "duck"</strong> on a handheld is short and weak. A longer whip, or a mobile antenna on a car roof, often doubles the useful range.</li>
    <li><strong>Hold it upright.</strong> Most VHF and UHF radios send with the antenna vertical; tilted, they are heard less well.</li>
    <li><strong>Coax</strong> (the cable to an outside antenna) loses signal over long runs, more at UHF. Keep it short and use good cable.</li>
    <li>On FRS radios the antenna may not be changed (FCC rules); GMRS, MURS, CB and ham radios may use better antennas within their rules.</li>
  </ul>

  <h3 id="rg-rpt">Repeaters</h3>
  <p>
    A <strong>repeater</strong> is a radio on a tall tower or hilltop that hears you on one frequency and re-sends you, at once, on another, with more
    power and from high up. Two handhelds that could not reach each other across town can talk through it. Repeaters belong to clubs, counties and
    businesses; ham and GMRS repeaters are often open to licensed users, and many run emergency nets.
  </p>
  <ul>
    <li><strong>Output:</strong> the frequency you listen to (the one listed for the repeater).</li>
    <li><strong>Offset:</strong> how far the frequency you send on is from the output, so the repeater can hear and send at once. 2-meter repeaters use 0.6 MHz (+ or -); 70-centimeter use 5 MHz; GMRS repeaters listen 5 MHz above channels 15-22.</li>
    <li><strong>Tone</strong> (CTCSS or "PL", for example 131.8 Hz): a quiet tone your radio adds so the repeater opens only for those meant to use it. Without the right tone you will hear the repeater but it will not hear you.</li>
    <li>Pause a second or two before answering, so the repeater (and anyone with an emergency) can get in.</li>
    <li>When the power is out, a repeater may run on batteries for a while, or go silent. Know a <strong>simplex</strong> plan as well.</li>
  </ul>

  <h3 id="rg-terms">Other words</h3>
  <dl>
    <dt>Simplex</dt><dd>Radio to radio on one frequency, no repeater. Works when nothing else does, over shorter distances.</dd>
    <dt>Duplex</dt><dd>Sending on one frequency and hearing on another, as with a repeater.</dd>
    <dt>FM, AM, SSB</dt><dd>Ways of putting a voice on the wave. FM is clear and common on VHF and UHF; AM is used by aircraft and CB; SSB (single sideband) reaches further on HF and CB channels 36-40.</dd>
    <dt>Squelch</dt><dd>Silences the hiss when no one is talking. Set it just past where the hiss stops; too high and weak voices are cut off.</dd>
    <dt>Watts</dt><dd>Sending power. Doubling the watts helps less than people expect; height and antenna help more.</dd>
    <dt>Scanner</dt><dd>A receiver that steps through many frequencies to find who is talking. Listening is legal; some states limit scanners in cars.</dd>
    <dt>SAME</dt><dd>Specific Area Message Encoding: the county code you set on a weather radio so it alarms only for your area (shown above once you choose your county).</dd>
    <dt>Net</dt><dd>A scheduled on-air meeting run by a "net control" station, who takes check-ins and passes messages in order.</dd>
    <dt>Call sign</dt><dd>The ID the FCC issues with a license (ham and GMRS). It must be said when you transmit, as the rules require.</dd>
  </dl>

  <h3 id="rg-lic">Licenses</h3>
  <ul>
    <li><strong>No license:</strong> FRS, MURS, CB, and all listening (weather radio, scanners, shortwave).</li>
    <li><strong>GMRS:</strong> an FCC license, no test, a modest fee, good for ten years and covering the immediate family.</li>
    <li><strong>Ham (amateur) radio:</strong> an FCC license by exam. Technician opens VHF and UHF and repeaters; General opens most of HF. Local clubs give the exams.</li>
    <li><strong>Marine and aviation:</strong> for those services; others may call on them only in a real emergency.</li>
    <li>In an emergency that threatens life or property, anyone may use any means to call for help (47 CFR 97.403 and the like). It is a last resort, not a plan.</li>
  </ul>

  <h3 id="rg-air">On the air</h3>
  <ul>
    <li><strong>Listen first.</strong> Make sure the channel is clear before talking.</li>
    <li>Press, wait a breath, speak across the microphone (not into it), then let go. Keep it short.</li>
    <li>Say who you are calling, then who you are: "Miller base, this is John."</li>
    <li>Plain words, no codes. Spell names with the phonetic alphabet (Alpha, Bravo, Charlie...).</li>
    <li><strong>Emergency words:</strong> "Mayday" (life in danger, three times), "Pan-pan" (urgent, no immediate danger), "Break" or "Priority" to break into a conversation with an emergency. Everyone else stays off the air until it is handled.</li>
    <li>Agree a household plan: which channel first, which next, and a time to listen each day (for example, the top of every hour for five minutes) to save batteries.</li>
  </ul>

  <h3 id="rg-tips">Tips</h3>
  <ul>
    <li>Program and label every radio the same way, before you need them. Keep a printed card of your channels and frequencies.</li>
    <li>Charge and rotate batteries; carry spares or an AA pack. Turn power down when close by: it saves the battery.</li>
    <li>Practice monthly with the household and neighbors: it is how you learn real range from your own house.</li>
    <li>Keep a NOAA weather radio on, with your SAME code set and fresh backup batteries.</li>
    <li>When phones fail, listen first: local repeaters and nets will tell you what is happening.</li>
  </ul>

  <h3 id="rg-safe">Safety</h3>
  <ul>
    <li><strong>Power lines:</strong> never put up an antenna or mast where it could fall onto, or touch, a power line. Keep at least the antenna's full height plus several feet away. People are killed this way every year.</li>
    <li><strong>Lightning:</strong> ground outdoor antennas and masts properly, and disconnect the coax outside the house when storms come. Do not use outdoor antennas during a storm.</li>
    <li><strong>Radio-frequency energy:</strong> keep the antenna of a transmitting radio away from eyes and face; do not touch an antenna while transmitting; follow the radio's manual for distance from people. High-power antennas belong out of reach.</li>
    <li><strong>Batteries:</strong> use the right charger; do not charge damaged or swollen lithium packs; store them cool and away from metal objects.</li>
    <li><strong>Driving:</strong> pull over to talk; follow your state's laws on hand-held devices.</li>
    <li><strong>Children:</strong> teach them how to call for help, and that emergency channels are not for play.</li>
    <li><strong>Privacy:</strong> anyone can listen. Never say where supplies are kept, who is away from home, or other things you would not shout in the street.</li>
  </ul>
  <h3 id="rg-df">Being found by radio (direction finding)</h3>
  <p>
    <strong>Every time you transmit, you can be located.</strong> A listener with a directional antenna turns it until your signal is strongest:
    that gives a line toward you. Two or three listeners in different places draw lines that cross where you are: this is
    <strong>triangulation</strong>. Ham radio clubs practice it for fun ("fox hunts"), and search-and-rescue teams use it to find people; with simple
    gear an organized group can do it in minutes. <strong>Listening cannot be located</strong>: a receiver gives off almost nothing.
  </p>
  <p>When you would rather not draw attention to where you are:</p>
  <ul>
    <li><strong>Listen much, talk little.</strong> Fewer, shorter transmissions leave less to take a bearing on.</li>
    <li><strong>Use the lowest power that works</strong>, and VHF or UHF rather than HF: the signal goes less far, so fewer people hear it.</li>
    <li><strong>Transmit away from home</strong>, then move on, and do not keep to the same time and place every day.</li>
    <li><strong>Let the land help:</strong> a hill or a building between you and those you want to avoid blocks VHF and UHF.</li>
    <li><strong>A directional antenna</strong> aimed at the people you mean to reach sends less elsewhere.</li>
    <li><strong>Say less:</strong> no names, addresses, supplies or plans on the air. Agree meeting places in person beforehand. (Ham and other licensed services forbid codes meant to hide meaning, so plan what not to say instead.)</li>
    <li><strong>Carry it by hand:</strong> a message walked or cycled to a neighbor gives nothing away on the air.</li>
  </ul>
  <p>
    <strong>When you want to be found</strong> (lost, hurt, trapped), do the opposite: transmit regularly and for longer, from the highest ground you
    can reach, with full power, and keep the radio on so searchers can home in on you.
  </p>
  <button type="button" onclick={onclose}>Back to Radio</button>
</section>

<style>
  .guide {
    max-width: 52rem;
  }
  .jump {
    margin: 0.3rem 0 0.8rem;
  }
  h3 {
    margin-top: 1rem;
  }
  dt {
    font-weight: 700;
    margin-top: 0.4rem;
  }
  dd {
    margin-left: 1rem;
  }
  li {
    margin: 0.25rem 0;
  }
</style>
