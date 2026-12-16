// Anatomy figure: the structure of Adjuvandum as one bench instrument.
// Build: node docs/diagrams/anatomy/build.mjs [--light]   (needs the Anatomy skill at ~/.claude/skills/anatomy)
// Every number here was counted from the code on 2026-12-15 (see TRUTH below).
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { homedir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";

const SKILL = join(homedir(), ".claude", "skills", "anatomy");
const k = await import(pathToFileURL(join(SKILL, "kit", "iso-kit.mjs")).href);
const { kitScript } = await import(pathToFileURL(join(SKILL, "scripts", "inline-kit.mjs")).href);

const HERE = dirname(fileURLToPath(import.meta.url));
const theme = process.argv.includes("--light") ? "light" : "dark";

// ---------------------------------------------------------------- truth (counted from the code)
// src/lib/screens: 38 screens (148 .svelte files in all). src-tauri/src: 39 module folders.
// src-tauri/src/commands/mod.rs: 472 #[tauri::command]s. 112 CREATE TABLEs over 76 migrations.
// crypto: PIN -> Argon2id (64 MiB, 3 passes) unwraps the 32-byte database key (XChaCha20-Poly1305).
// vault.rs: MAX_ATTEMPTS = 5 wrong PINs, then a lockout. backup: one *.adjbackup, SHA-256 checked.
const SCREENS = ["About", "AsideWindow", "BeforeYouBegin", "Bugout", "BugoutTest", "Calculator", "Community", "Dashboard", "Emergency", "Fellowship", "FuelHeating", "Giving", "Goals", "Household", "Inventory", "KidsMode", "Library", "LocationsScreen", "Medicines", "MenuMap", "Network", "Placeholder", "Plans", "Readiness", "Relationships", "Reports", "Risk", "Settings", "Setup", "ShoppingTrip", "Skills", "SocialMap", "TableWindow", "Tasks", "TestRun", "Tutorial", "Unlock", "VillageGuide"];
const MODULES = ["attention", "backup", "bugout", "careers", "catalog", "commands", "community", "complexity", "crypto", "db", "emergency", "export", "household", "inventory", "kids", "knowledge", "library", "links", "location", "longevity", "medicine", "money", "network", "people", "planning", "profile", "radio", "readiness", "reports", "rhythm", "risk", "shopping", "stewardship", "templates", "testrun", "units", "updates", "usda", "welcome"];
// Tour: screen -> the module its work runs in -> commands in that section of commands/mod.rs.
const STOPS = [
  { screen: "Unlock", name: "Unlock", module: "crypto", text: "PIN → Argon2id → 32-byte key", unlock: true },
  { screen: "FuelHeating", name: "Fuel & Heating", module: "inventory", commands: 13 },
  { screen: "Readiness", name: "Readiness", module: "readiness", commands: 25 },
  { screen: "Emergency", name: "Emergency Plans", module: "emergency", commands: 21 },
  { screen: "Community", name: "Community", module: "community", commands: 24 },
  { screen: "Reports", name: "Reports", module: "stewardship", commands: 32 },
  { screen: "Bugout", name: "Bug-Out", module: "bugout", commands: 9 },
  { screen: "Risk", name: "Risk", module: "risk", commands: 7 },
  { screen: "ShoppingTrip", name: "Shopping trip", module: "shopping", commands: 12 },
  { screen: "Settings", name: "Settings", module: "backup", commands: 8, backup: true },
].map((stop) => ({ ...stop, at: SCREENS.indexOf(stop.screen), can: MODULES.indexOf(stop.module) }));
if (SCREENS.length !== 38 || MODULES.length !== 39 || STOPS.some((s) => s.at < 0 || s.can < 0)) throw new Error("truth tables out of step");

// ---------------------------------------------------------------- world
const WIDTH = 620;
const HEIGHT = 400;
const PLATE = { x: -162, y: -64, w: 324, d: 140, r: 8 };
const PLATE_H = 12;
const FOOT_H = 5;

const CON = { x: -150, y: -44, w: 74, d: 74, r: 4 };
const CON_H = 16;
const SEL = [-113, -7];
const SEL_R = 27;
const SEL_TOP = CON_H + 5;
const KNOB_R = 8;

const TRAY = { x: -62, y: -46, w: 100, d: 92, r: 3 };
const TRAY_H = 4;
const ROWS = [-28, 0, 28];
const COLS = 13;
const CAN_STEP = 7;
const CAN_X0 = -54;
const CAN_R = 2.6;
const SOCKET_H = 1.6;
const CAN_H = 9;
const LIFT = 3.5;

const SAFE = { x: 76, y: -40, w: 68, d: 64, r: 3 };
const SAFE_H = 46;
const VD = [SAFE.x + 34, SAFE.y + 30];
const VD_R = 17;
const VD_TOP = SAFE_H + 4;

const DOCK = { x: 86, y: 24, w: 26, d: 28, r: 2 };
const CART = { x: 90, y: 27, w: 18, d: 20, r: 1.5 };
const CART_OUT = 22;

const P = k.fitProjection(
  [...k.boxCorners(PLATE, -PLATE_H - FOOT_H, 0), ...k.boxCorners(SAFE, 0, VD_TOP + 7), [PLATE.x + PLATE.w, PLATE.y + PLATE.d + CART_OUT, 0]],
  WIDTH,
  HEIGHT,
  { pad: 30, azimuth: 38 },
);

const at = (point) => k.iso(point, P);
const S = (paths, style) => k.solidSvg(paths, style);
const L = (d, style) => k.lineSvg(d, style);
const D = (points, style) => k.dotsSvg(points, style);
const depth2 = ([x, y]) => k.depthOf([x, y, 0], P);
const byDepth = (points) => [...points].sort((a, b) => depth2(a) - depth2(b));
const screwRing = (points, z, r = 2) => L(points.map(([x, y]) => k.ring(x, y, r, z, P, 16)).join(""), { tone: "lo" }) + D(points.map(([x, y]) => at([x, y, z])), { size: 0.5 });

// ---------------------------------------------------------------- base plate: the Tauri shell
function plate() {
  const out = [`<path class="iso-halo" d="${k.haloOf(PLATE, -PLATE_H - FOOT_H, PLATE_H, P)}"/>`];
  for (const [x, y] of byDepth(k.corners(PLATE, 22))) {
    out.push(S(k.cylinder(x, y, 7, -PLATE_H - FOOT_H, 1.6, P, 28), { tone: "lo" }));
    out.push(S(k.cylinder(x, y, 5.4, -PLATE_H - FOOT_H + 1.6, FOOT_H - 1.6, P, 28), { tone: "mid" }));
  }
  out.push(S(k.slabOf(PLATE, -PLATE_H, PLATE_H, P, 8, 1.6), { tone: "mid", inner: L(k.sideSeam(PLATE, -6, P, 8), { tone: "faint" }) }));
  out.push(L(k.planOutline(k.insetPlan(PLATE, 5), 0, P), { tone: "lo" }));
  out.push(screwRing(k.corners(PLATE, 10), 0, 2.2));
  // ruler strip along the front, under the console and rack
  const strip = { x: -152, y: PLATE.y + PLATE.d - 14, w: 196, d: 7, r: 1 };
  out.push(S(k.slabOf(strip, 0, 0.6, P, 3), { tone: "lo", crease: "none" }));
  const ticks = k.topTicks(strip.x + 4, strip.x + strip.w - 4, 4, 5, strip.y + 0.8, 0.6, [2, 3.6], P);
  out.push(L(ticks.minor, { tone: "lo" }), L(ticks.major, { tone: "mid" }));
  out.push(D([at([strip.x + 2, strip.y + 3.5, 0.6]), at([strip.x + strip.w - 2, strip.y + 3.5, 0.6])], { size: 0.45 }));
  // label plate with the one engraved name
  const label = { x: -150, y: 38, w: 58, d: 16, r: 1.5 };
  out.push(S(k.slabOf(label, 0, 0.8, P, 4), { tone: "lo", crease: "none" }));
  out.push(L(k.planOutline(k.insetPlan(label, 1.6), 0.8, P, 4), { tone: "faint" }));
  out.push(k.faceTextSvg(k.topMatrix([label.x + 6, label.y + 7.2], 0.8, P, "x"), "ADJUVANDUM", { size: 4.2, tone: "mid" }));
  out.push(L(k.lineOnTop([label.x + 6, label.y + 10.5], [label.x + 40, label.y + 10.5], 0.8, P) + k.lineOnTop([label.x + 6, label.y + 12.8], [label.x + 28, label.y + 12.8], 0.8, P), { tone: "lo", free: true }));
  out.push(D([at([label.x + 3, label.y + 8, 0.8]), at([label.x + label.w - 3, label.y + 8, 0.8])], { size: 0.45 }));
  return out.join("");
}

// ---------------------------------------------------------------- selector console: 38 screens
function console_() {
  const out = [`<path class="iso-halo" d="${k.haloOf(k.insetPlan(CON, 2), 0, 0.1, P)}" style="filter:blur(4px)"/>`];
  out.push(S(k.slabOf(CON, 0, 3, P, 6, 0.5), { tone: "lo" }));
  out.push(S(k.slabOf(k.insetPlan(CON, 1.5), 3, CON_H - 3, P, 6, 1), { tone: "mid", inner: L(k.sideSeam(k.insetPlan(CON, 1.5), 9, P, 6), { tone: "faint" }) }));
  out.push(L(k.planOutline(k.insetPlan(CON, 5), CON_H, P, 6), { tone: "faint" }));
  out.push(screwRing(k.corners(CON, 6.5), CON_H, 1.5));
  // vent grid in the near-left corner, power lamp and a toggle in the far-right corner
  out.push(D(k.dotGrid(CON.x + 8, CON.y + CON.d - 14, 6, 2, 3, CON_H, P), { size: 0.45, tone: "lo" }));
  const lamp = [CON.x + CON.w - 11, CON.y + 11];
  out.push(S(k.cylinder(lamp[0], lamp[1], 2.6, CON_H, 1, P, 20), { tone: "mid" }));
  out.push(S(k.cylinder(lamp[0], lamp[1], 1.6, CON_H + 1, 1.2, P, 16), { tone: "hi", crease: "lo" }));
  // selector bezel and face
  const [x, y] = SEL;
  out.push(S(k.cylinder(x, y, SEL_R + 2.5, CON_H, 2, P, 72, 0.6), { tone: "mid" }));
  out.push(S(k.cylinder(x, y, SEL_R, CON_H + 2, 3, P, 72, 0.8), { tone: "hi", crease: "lo" }));
  out.push(L(k.knurl(x, y, SEL_R + 2.5, CON_H, CON_H + 2, 96, P, 0.3), { tone: "lo" }));
  out.push(L(k.ring(x, y, SEL_R - 2, SEL_TOP, P, 72), { tone: "lo" }));
  const ticks = k.radialTicks(x, y, SEL_R - 2.4, SCREENS.length, SCREENS.length, SEL_TOP, [1.4, 3.2], P);
  out.push(L(ticks.minor, { tone: "lo" }), L(ticks.major, { tone: "hi" }));
  // a dot outside the tick ring at every screen the tour visits
  out.push(D(STOPS.map((s) => { const a = (s.at / SCREENS.length) * Math.PI * 2; return at([x + Math.sin(a) * (SEL_R - 6.4), y - Math.cos(a) * (SEL_R - 6.4), SEL_TOP]); }), { size: 0.55, tone: "mid" }));
  // knurled knob
  out.push(S(k.cylinder(x, y, KNOB_R + 1.5, SEL_TOP, 1.2, P, 40), { tone: "mid" }));
  out.push(S(k.cylinder(x, y, KNOB_R, SEL_TOP + 1.2, 6, P, 48, 0.5), { tone: "mid" }));
  out.push(L(k.knurl(x, y, KNOB_R, SEL_TOP + 1.2, SEL_TOP + 7.2, 40, P), { tone: "lo" }));
  out.push(L(k.ring(x, y, 1.4, SEL_TOP + 7.2, P, 16), { tone: "mid" }));
  return out.join("");
}

const pointerAt = (frac) => {
  const a = frac * Math.PI * 2;
  const [x, y] = SEL;
  const s = Math.sin(a), c = Math.cos(a);
  return k.lineOnTop([x + s * (KNOB_R + 1.5), y - c * (KNOB_R + 1.5)], [x + s * (SEL_R - 4), y - c * (SEL_R - 4)], SEL_TOP + 0.1, P) +
    k.lineOnTop([x + s * 1.4, y - c * 1.4], [x + s * (KNOB_R - 1), y - c * (KNOB_R - 1)], SEL_TOP + 7.2, P);
};

// ---------------------------------------------------------------- relay rack: 39 Rust modules
const CANS = MODULES.map((_, i) => [CAN_X0 + (i % COLS) * CAN_STEP, ROWS[Math.floor(i / COLS)], i]);
function canSvg(x, y, lit) {
  return S(k.cylinder(x, y, CAN_R, TRAY_H + 2 + SOCKET_H, CAN_H, P, 24, 0.3), { tone: lit ? "hi" : "mid", crease: lit ? "lo" : "faint", lit, inner: L(k.sideArc(x, y, CAN_R, TRAY_H + 2 + SOCKET_H + 2.2, P, 16), { tone: "faint" }) }) +
    L(k.ring(x, y, 1, TRAY_H + 2 + SOCKET_H + CAN_H, P, 12), { tone: lit ? "mid" : "lo" });
}
function rack() {
  const out = [`<path class="iso-halo" d="${k.haloOf(k.insetPlan(TRAY, 2), 0, 0.1, P)}" style="filter:blur(4px)"/>`];
  out.push(S(k.slabOf(TRAY, 0, TRAY_H, P, 4, 0.6), { tone: "mid" }));
  out.push(screwRing(k.corners(TRAY, 4.5), TRAY_H, 1.4));
  const parts = [];
  for (const row of ROWS) {
    const rail = { x: CAN_X0 - 5, y: row - 4, w: (COLS - 1) * CAN_STEP + 10, d: 8, r: 1 };
    parts.push({ key: depth2([rail.x, row - 4]) - 1e3, svg: S(k.slabOf(rail, TRAY_H, 2, P, 3, 0.4), { tone: "lo", crease: "none" }) + D([at([rail.x + 2, row, TRAY_H + 2]), at([rail.x + rail.w - 2, row, TRAY_H + 2])], { size: 0.4 }) });
  }
  // rails first (they are flat), then each can with its socket, back to front
  out.push(...parts.sort((a, b) => a.key - b.key).map((p) => p.svg));
  for (const [x, y, i] of byDepth(CANS)) {
    out.push(S(k.cylinder(x, y, CAN_R + 0.6, TRAY_H + 2, SOCKET_H, P, 20), { tone: "lo" }));
    out.push(`<g data-can="${i}"><g data-off>${canSvg(x, y, false)}</g><g data-on style="display:none">${canSvg(x, y, true)}</g></g>`);
  }
  return out.join("");
}

// ---------------------------------------------------------------- the vault: SQLCipher database
function vault() {
  const out = [`<path class="iso-halo" d="${k.haloOf(SAFE, 0, 2, P)}"/>`];
  out.push(S(k.slabOf(k.insetPlan(SAFE, -2), 0, 4, P, 4, 0.6), { tone: "lo" }));
  const bands = L(k.sideSeam(SAFE, 12, P, 4), { tone: "faint" }) + L(k.sideSeam(SAFE, SAFE_H - 8, P, 4), { tone: "faint" });
  out.push(S(k.slabOf(SAFE, 4, SAFE_H - 4, P, 4, 1.2), { tone: "mid", inner: bands }));
  // door on the front face (y = far edge + depth): a seam rectangle that runs edge to edge between the bands
  const fy = SAFE.y + SAFE.d;
  const dx0 = SAFE.x + 8, dx1 = SAFE.x + SAFE.w - 8;
  out.push(L(k.segment([dx0, fy, 12], [dx0, fy, SAFE_H - 8], P) + k.segment([dx1, fy, 12], [dx1, fy, SAFE_H - 8], P), { tone: "lo" }));
  // handle: hub boss and bar standing off the door
  const hx = SAFE.x + SAFE.w - 20;
  out.push(S(k.slabOf({ x: hx - 3, y: fy, w: 6, d: 2, r: 0.8 }, 24, 6, P, 2), { tone: "mid" }));
  out.push(S(k.slabOf({ x: hx - 9, y: fy + 2, w: 18, d: 2.4, r: 1 }, 25.6, 2.8, P, 3, 0.3), { tone: "hi", crease: "lo" }));
  // hinge barrels on the door's left edge
  for (const z of [15, 29]) out.push(S(k.cylinder(dx0, fy + 1.4, 1.4, z, 8, P, 16), { tone: "mid", inner: L(k.sideArc(dx0, fy + 1.4, 1.4, z + 4, P, 10), { tone: "faint" }) }));
  // rivets along the top band, front and right
  out.push(D([...Array(8)].map((_, i) => at([SAFE.x + 6 + i * 8, fy, SAFE_H - 5])), { size: 0.4, tone: "lo" }));
  // top: groove, dial and five lockout lamps
  out.push(L(k.planOutline(k.insetPlan(SAFE, 4), SAFE_H, P, 4), { tone: "faint" }));
  out.push(screwRing(k.corners(SAFE, 5), SAFE_H, 1.4));
  const [x, y] = VD;
  out.push(S(k.cylinder(x, y, VD_R + 2, SAFE_H, 1.5, P, 64, 0.5), { tone: "mid" }));
  out.push(S(k.cylinder(x, y, VD_R, SAFE_H + 1.5, 2.5, P, 64, 0.8), { tone: "hi", crease: "lo" }));
  out.push(L(k.knurl(x, y, VD_R, SAFE_H + 1.5, VD_TOP, 72, P, 0.3), { tone: "lo" }));
  const t = k.radialTicks(x, y, VD_R - 1.6, 64, 8, VD_TOP, [1.1, 2.4], P);
  out.push(L(t.minor, { tone: "lo" }), L(t.major, { tone: "mid" }));
  out.push(S(k.cylinder(x, y, 5, VD_TOP, 4, P, 32, 0.4), { tone: "mid" }));
  out.push(L(k.knurl(x, y, 5, VD_TOP, VD_TOP + 4, 28, P), { tone: "lo" }));
  // index mark on the bezel, at the dial's far side
  out.push(S(k.slabOf({ x: x - 0.8, y: y - VD_R - 2, w: 1.6, d: 2, r: 0.4 }, SAFE_H + 1.5, 1.6, P, 2), { tone: "hi", crease: "none" }));
  for (let i = 0; i < 5; i++) {
    const lx = SAFE.x + 14 + i * 7, ly = SAFE.y + SAFE.d - 7;
    out.push(`<g data-lamp="${i}">${S(k.cylinder(lx, ly, 1.8, SAFE_H, 1.4, P, 16), { tone: "lo" })}</g>`);
  }
  return out.join("");
}
const vaultPointerAt = (frac) => {
  const a = frac * Math.PI * 2;
  const [x, y] = VD;
  const s = Math.sin(a), c = Math.cos(a);
  return k.lineOnTop([x + s * 5, y - c * 5], [x + s * (VD_R - 3), y - c * (VD_R - 3)], VD_TOP + 0.1, P);
};

// ---------------------------------------------------------------- dock and backup cartridge
function dock() {
  const out = [];
  out.push(S(k.slabOf(DOCK, 0, 2, P, 3, 0.5), { tone: "lo" }));
  out.push(L(k.planOutline(k.insetPlan(DOCK, 2), 2, P, 3), { tone: "faint" }));
  out.push(S(k.slabOf({ x: DOCK.x + 4, y: DOCK.y - 2, w: DOCK.w - 8, d: 4, r: 1 }, 2, 6, P, 3, 0.4), { tone: "mid" }));
  out.push(S(k.slabOf({ x: CART.x + 5, y: DOCK.y + 1, w: CART.w - 10, d: 2.5, r: 0.6 }, 2, 2, P, 2), { tone: "lo" }));
  out.push(D([at([DOCK.x + 2.5, DOCK.y + DOCK.d - 3, 2]), at([DOCK.x + DOCK.w - 2.5, DOCK.y + DOCK.d - 3, 2])], { size: 0.45 }));
  return out.join("");
}
function cartridge(lit) {
  const out = [];
  out.push(S(k.slabOf({ x: CART.x + 5, y: CART.y - 2, w: CART.w - 10, d: 3, r: 0.6 }, 3, 2, P, 2), { tone: "mid" }));
  out.push(S(k.slabOf(CART, 2, 5, P, 3, 0.6), { tone: "hi", crease: "lo", lit, inner: L(k.sideSeam(CART, 4.5, P, 3), { tone: "faint" }) }));
  const card = { x: CART.x + 3, y: CART.y + 6, w: CART.w - 6, d: 10, r: 0.8 };
  out.push(L(k.planOutline(card, 7, P, 3), { tone: "lo" }));
  out.push(L(k.lineOnTop([card.x + 2, card.y + 3.5], [card.x + card.w - 3, card.y + 3.5], 7, P) + k.lineOnTop([card.x + 2, card.y + 6.5], [card.x + card.w - 6, card.y + 6.5], 7, P), { tone: "faint", free: true }));
  out.push(D([at([CART.x + CART.w - 3, CART.y + 3, 7])], { size: 0.6, tone: lit ? "hi" : "lo" }));
  return out.join("");
}

// ---------------------------------------------------------------- cables between the three
const WIRES = [
  { id: "screen", from: [CON.x + CON.w, -7, 8], via: [[CON.x + CON.w + 4, -7, 0.8], [TRAY.x - 4, -7, 0.8]], to: [TRAY.x, -7, 2.5] },
  { id: "vault", from: [TRAY.x + TRAY.w, 0, 2.5], via: [[TRAY.x + TRAY.w + 4, 0, 0.8], [SAFE.x - 6, 0, 0.8]], to: [SAFE.x - 2, 0, 2] },
];
const wire = (w) => `<g data-wire="${w.id}">${k.wireSvg(at(w.from), at(w.to), { via: w.via.map(at), tone: "mid", size: 1.1 })}</g>`;

// ---------------------------------------------------------------- assemble (back to front)
const startStop = STOPS[0];
const svg = k.figureSvg({
  width: WIDTH,
  height: HEIGHT,
  label:
    "Adjuvandum's structure as a bench instrument. A base plate (the Tauri shell) carries three parts joined by cables: a 38-position selector dial (the 38 Svelte screens), a rack of 39 relays in three rows of 13 (the 39 Rust modules behind 472 commands), and a vault with a combination dial and five lockout lamps (the SQLCipher database, 112 tables, opened by a PIN through Argon2id). A backup cartridge sits in a dock against the vault and slides out when a backup is made.",
  body: [
    plate(),
    console_(),
    `<path data-part="pointer" class="iso-line" data-tone="lit" data-free="start" d="${pointerAt(startStop.at / SCREENS.length)}" style="stroke-width:1.1"/>`,
    wire(WIRES[0]),
    rack(),
    wire(WIRES[1]),
    vault(),
    `<path data-part="vault-pointer" class="iso-line" data-tone="hi" data-free="start" d="${vaultPointerAt(0)}" style="stroke-width:0.9"/>`,
    dock(),
    `<g data-part="cart"><g data-off>${cartridge(false)}</g><g data-on style="display:none">${cartridge(true)}</g></g>`,
  ].join(""),
});

// ---------------------------------------------------------------- live
const live = `
const P = ${JSON.stringify(P)};
const SEL = ${JSON.stringify(SEL)}, SEL_R = ${SEL_R}, SEL_TOP = ${SEL_TOP}, KNOB_R = ${KNOB_R};
const VD = ${JSON.stringify(VD)}, VD_R = ${VD_R}, VD_TOP = ${VD_TOP};
const N = ${SCREENS.length}, LIFT = ${LIFT}, CART_OUT = ${CART_OUT};
const STOPS = ${JSON.stringify(STOPS)};
const pointerAt = ${pointerAt.toString().replaceAll("k.lineOnTop", "lineOnTop")};
const vaultPointerAt = ${vaultPointerAt.toString().replaceAll("k.lineOnTop", "lineOnTop")};
const stage = document.querySelector(".iso-stage");
const svg = stage.querySelector("svg");
const pointer = svg.querySelector('[data-part="pointer"]');
const vpointer = svg.querySelector('[data-part="vault-pointer"]');
const cart = svg.querySelector('[data-part="cart"]');
const cans = [...svg.querySelectorAll("[data-can]")].sort((a, b) => a.dataset.can - b.dataset.can);
const wires = Object.fromEntries([...svg.querySelectorAll("[data-wire]")].map((g) => [g.dataset.wire, g.querySelector(".iso-line")]));
const lamps = [...svg.querySelectorAll("[data-lamp]")];
const readout = document.querySelector("[data-readout]");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const show = (g, on) => { g.querySelector("[data-on]").style.display = on ? "" : "none"; g.querySelector("[data-off]").style.display = on ? "none" : ""; };
const flow = (id, on) => on ? wires[id].setAttribute("data-flow", "") : wires[id].removeAttribute("data-flow");
// one visit: knob turns (0-0.9 s), signal to the rack and its relay lifts (0.9-1.7), on to the vault (1.7-2.6), hold.
// Settings adds the backup: the cartridge slides out (2.6-4.4), is checked, and slides back in (5.2-7).
const SPAN = (s) => (s.backup ? 7.6 : 3.4);
let index = 0, t = 0, angle = STOPS[0].at / N, vAngle = 0, cartAt = 0, lifts = cans.map(() => 0);
let frame = 0, last = 0, touring = true, visible = false, idleTimer = 0, litCan = -1;
const shortest = (from, to) => from + ((((to - from) % 1) + 1.5) % 1) - 0.5;
function say(text) { if (readout.textContent !== text) readout.textContent = text; stage.setAttribute("aria-valuetext", text); }
function tick(now) {
  const dt = last ? Math.min((now - last) / 1000, 1 / 30) : 1 / 60;
  last = now;
  const calm = still.matches;
  const stop = STOPS[index];
  t += dt;
  if (touring && t > SPAN(stop)) { index = (index + 1) % STOPS.length; t = 0; }
  const s = STOPS[index];
  const ease = (sec) => calm ? 1 : 1 - Math.exp(-dt / sec);
  angle += (shortest(angle, s.at / N) - angle) * ease(0.22);
  const toRack = t > 0.9 || calm, toVault = t > 1.7 || calm;
  flow("screen", !calm && t > 0.9 && t < 1.9);
  flow("vault", !calm && t > 1.7 && t < (s.backup ? 7 : 2.8));
  lifts = lifts.map((v, i) => v + (((i === s.can && toRack) ? LIFT : 0) - v) * ease(0.12));
  if (litCan !== (toRack ? s.can : -1)) { if (litCan >= 0) show(cans[litCan], false); litCan = toRack ? s.can : -1; if (litCan >= 0) show(cans[litCan], true); }
  cans.forEach((g, i) => g.setAttribute("transform", lifts[i] > 0.01 ? translateAlong(P, [0, 0, lifts[i]]) : ""));
  const vTarget = toVault ? (s.unlock ? 0.62 : 0.08 * ((index % 5) + 1)) : vAngle;
  vAngle += (vTarget - vAngle) * ease(s.unlock ? 0.5 : 0.2);
  lamps.forEach((g, i) => g.style.opacity = s.unlock && toVault ? (i < 1 ? 1 : 0.5) : 1);
  const out = s.backup && ((t > 2.6 && t < 5.2) || (calm && s.backup));
  cartAt += ((out ? CART_OUT : 0) - cartAt) * ease(0.35);
  show(cart, s.backup && toVault);
  cart.setAttribute("transform", translateAlong(P, [0, cartAt, 0]));
  pointer.setAttribute("d", pointerAt(angle));
  vpointer.setAttribute("d", vaultPointerAt(vAngle));
  let text = s.name + " screen";
  if (toRack) text = s.name + " → " + s.module + (s.commands ? " · " + s.commands + " commands" : "");
  if (s.unlock && toVault) text = "Unlock → " + s.text;
  if (s.backup && t > 2.6) text = t < 5.2 ? "Backup: one .adjbackup, SHA-256" : "Restore: checked, old data kept";
  say(text);
  const settled = !touring && t > SPAN(s);
  frame = visible && !settled ? requestAnimationFrame(tick) : 0;
}
const run = () => { if (!frame && visible) { last = 0; frame = requestAnimationFrame(tick); } };
const pick = (next) => {
  touring = false; index = (next + STOPS.length) % STOPS.length; t = 0;
  clearTimeout(idleTimer); idleTimer = setTimeout(() => { touring = !still.matches; run(); }, 9000); run();
};
new IntersectionObserver((entries) => { visible = entries[entries.length - 1].isIntersecting; if (visible) run(); }, { rootMargin: "120px 0px" }).observe(stage);
if (still.matches) touring = false;
stage.addEventListener("click", () => pick(index + 1));
stage.addEventListener("keydown", (event) => {
  let to = null;
  if (event.key === "ArrowRight" || event.key === "ArrowUp") to = index + 1;
  if (event.key === "ArrowLeft" || event.key === "ArrowDown") to = index - 1;
  if (event.key === "Home") to = 0;
  if (event.key === "End") to = STOPS.length - 1;
  if (to === null) return;
  event.preventDefault();
  pick(to);
});
`;

const body = k.plateHtml({
  fig: "Fig 1",
  title: "Adjuvandum, inside",
  hint: "Click or arrow keys",
  readout: "Unlock screen",
  keys: [
    { mark: "lit", label: "Selector pointer and the relay it wakes: the screen you are on and the Rust module doing its work" },
    { mark: "raised", label: "Vault: the one SQLCipher database file, 112 tables, opened by the PIN" },
    { mark: "flat", label: "Base plate: the Tauri shell that carries everything, offline" },
  ],
  caption:
    "Every screen (38 on the selector) asks the Rust side through one switchboard of 472 commands, spread over 39 modules (the 39 relays). Only Rust touches the vault: one encrypted database file whose 32-byte key is sealed twice, under the PIN and under the printed recovery key, each through Argon2id. Five wrong PINs light the lockout. A backup is that same encrypted file in one .adjbackup cartridge, checked with SHA-256 before any restore.",
  body: `<div class="iso-stage" tabindex="0" role="slider" aria-label="Adjuvandum structure: arrow keys move from screen to screen" aria-valuemin="0" aria-valuemax="${STOPS.length - 1}" aria-valuenow="0">${svg}</div>`,
});

const file = theme === "light" ? "anatomy-light.html" : "anatomy.html";
writeFileSync(join(HERE, file), k.pageHtml({ title: "Adjuvandum, inside", theme, body, script: kitScript() + live }));
console.log("wrote", file);
