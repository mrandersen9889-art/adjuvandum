// Builds the North America data for "Where am I now" (batch W, author 2026-11-24):
//
//   data/reference/na-postal.tsv.gz  postal codes outside the U.S. (Canada's full six-character codes, Mexico,
//                                    Central America and the Caribbean where they exist): country, code, lat, lon,
//                                    place, region
//   data/reference/na-places.tsv     towns of 500+ outside the 50 states and DC (Canada, Mexico, Central America,
//                                    the Caribbean, Greenland, Bermuda, Puerto Rico...): country, region, name, lat,
//                                    lon, population
//   data/reference/na-map.json       the clickable map: states, provinces and countries as SVG paths, projected
//                                    (Albers equal-area conic, as the USGS uses for North America) and simplified
//
//   node tools/na-convert/convert.mjs <geonames zip dir> <cities500.txt> <admin1CodesASCII.txt> <natural earth dir>
//
// Sources (see README.md): GeoNames postal codes and cities500 (CC BY 4.0, www.geonames.org); Natural Earth
// v5.1.2 (public domain, www.naturalearthdata.com). Regions are found by point in polygon here, once, so the app
// needs no code tables to narrow a search to the state or province clicked.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const [zipDir, citiesFile, admin1File, neDir] = process.argv.slice(2);
if (!neDir) throw new Error('usage: node tools/na-convert/convert.mjs <zip dir> <cities500.txt> <admin1CodesASCII.txt> <ne dir>');
const out = path.join(import.meta.dirname, '..', '..', 'data', 'reference');

// North America: the continent and its islands, by ISO code.
const NA = 'AG AI AW BB BL BM BQ BS BZ CA CR CU CW DM DO GD GL GP GT HN HT JM KN KY LC MF MQ MS MX NI PA PM PR SV SX TC TT US VC VG VI'.split(' ');
const NA_SET = new Set(NA);
// The U.S. states and DC come from the Census lists already bundled; these GeoNames rows add the rest.
const ADMIN1_SPLIT = new Set(['US', 'CA', 'MX']);

// ---------------------------------------------------------------- projection
// Albers equal-area conic, standard parallels 20 and 60 N, center 40 N 96 W (the USGS North America Albers).
const R = 6371; // km; the map is drawn to scale, then fitted to the view box.
const rad = Math.PI / 180;
const [p1, p2, lat0, lon0] = [20 * rad, 60 * rad, 40 * rad, -96 * rad];
const n = (Math.sin(p1) + Math.sin(p2)) / 2;
const C = Math.cos(p1) ** 2 + 2 * n * Math.sin(p1);
const rho0 = (R * Math.sqrt(C - 2 * n * Math.sin(lat0))) / n;
function project(lon, lat) {
  const rho = (R * Math.sqrt(C - 2 * n * Math.sin(lat * rad))) / n;
  const th = n * (lon * rad - lon0);
  return [rho * Math.sin(th), rho0 - rho * Math.cos(th)];
}

// ---------------------------------------------------------------- the map
const read = (f) => JSON.parse(fs.readFileSync(path.join(neDir, f), 'utf8'));
const admin1 = read('ne_10m_admin_1_states_provinces.geojson').features;
const admin0 = read('ne_10m_admin_0_countries.geojson').features;
const regions = [];
for (const f of admin1) {
  const c = f.properties.iso_a2;
  if (!ADMIN1_SPLIT.has(c)) continue;
  const code = (f.properties.iso_3166_2 || '').replace(/^[A-Z]{2}-/, '');
  // Unnamed fragments are dropped; Mexico City has been its name since 2016 (Natural Earth 5.1.2 keeps Distrito Federal).
  if (!f.properties.name || code.includes('~')) continue;
  if (code === 'DIF') f.properties.name = 'Mexico City';
  regions.push({ id: `${c}-${code}`, name: f.properties.name, country: c, kind: c === 'CA' ? 'province' : 'state', geom: f.geometry, lat: f.properties.latitude, lon: f.properties.longitude });
}
for (const f of admin0) {
  const c = f.properties.ISO_A2_EH && f.properties.ISO_A2_EH !== '-99' ? f.properties.ISO_A2_EH : f.properties.ISO_A2;
  if (!NA_SET.has(c) || ADMIN1_SPLIT.has(c)) continue;
  regions.push({ id: c, name: f.properties.NAME_EN || f.properties.NAME, country: c, kind: 'country', geom: f.geometry, lat: f.properties.LABEL_Y, lon: f.properties.LABEL_X });
}
const polysOf = (g) => (g.type === 'Polygon' ? [g.coordinates] : g.type === 'MultiPolygon' ? g.coordinates : []);
// Keep Alaska's Aleutians on the near side of the date line.
const fixLon = (lon) => (lon > 100 ? lon - 360 : lon);

// Douglas-Peucker on projected rings.
function simplify(pts, tol) {
  if (pts.length < 4) return pts;
  const keep = new Uint8Array(pts.length);
  keep[0] = keep[pts.length - 1] = 1;
  const stack = [[0, pts.length - 1]];
  while (stack.length) {
    const [a, b] = stack.pop();
    let best = -1, bi = -1;
    const [ax, ay] = pts[a], [bx, by] = pts[b];
    const dx = bx - ax, dy = by - ay, len = Math.hypot(dx, dy) || 1e-9;
    for (let i = a + 1; i < b; i++) {
      const d = Math.abs(dy * pts[i][0] - dx * pts[i][1] + bx * ay - by * ax) / len;
      if (d > best) [best, bi] = [d, i];
    }
    if (best > tol) {
      keep[bi] = 1;
      stack.push([a, bi], [bi, b]);
    }
  }
  return pts.filter((_, i) => keep[i]);
}
// A closed ring starts and ends on the same point, so a line from first to last has no length:
// simplify it as two halves, split at the point farthest from the start.
function simplifyRing(ring, tol) {
  if (ring.length < 5) return ring;
  let far = 1, fd = -1;
  for (let i = 1; i < ring.length - 1; i++) {
    const d = (ring[i][0] - ring[0][0]) ** 2 + (ring[i][1] - ring[0][1]) ** 2;
    if (d > fd) [far, fd] = [i, d];
  }
  const a = simplify(ring.slice(0, far + 1), tol);
  const b = simplify(ring.slice(far), tol);
  return [...a, ...b.slice(1)];
}
const area = (ring) => Math.abs(ring.reduce((s, [x, y], i) => { const [x2, y2] = ring[(i + 1) % ring.length]; return s + x * y2 - x2 * y; }, 0) / 2);

// Project every ring; find the bounds; fit to a 1000-wide view box.
for (const r of regions) r.rings = polysOf(r.geom).map((poly) => poly.map((ring) => ring.map(([lon, lat]) => project(fixLon(lon), lat))));
let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
for (const r of regions) for (const poly of r.rings) for (const [x, y] of poly[0]) [minX, minY, maxX, maxY] = [Math.min(minX, x), Math.min(minY, y), Math.max(maxX, x), Math.max(maxY, y)];
const W = 1000;
const scale = W / (maxX - minX);
const H = Math.round((maxY - minY) * scale);
const toView = ([x, y]) => [(x - minX) * scale, (maxY - y) * scale];
const TOL = 0.15; // view units: fine enough to zoom in about 8 times (batch W, author 2026-11-24)
const MIN_AREA = 0.05; // square view units: drop specks, but every region keeps its largest piece
const mapRegions = regions.map((r) => {
  const polys = r.rings.map((poly) => poly.map((ring) => simplifyRing(ring.map(toView), TOL)));
  const big = polys.filter((p) => p[0].length >= 4 && area(p[0]) >= MIN_AREA);
  const kept = big.length ? big : [polys.sort((a, b) => area(b[0]) - area(a[0]))[0]];
  const d = kept.map((p) => p.map((ring) => 'M' + ring.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join('L') + 'Z').join('')).join('');
  const [cx, cy] = toView(project(fixLon(r.lon), r.lat));
  return { id: r.id, name: r.name, country: r.country, kind: r.kind, d, cx: +cx.toFixed(1), cy: +cy.toFixed(1), polys: kept };
});

// Point in polygon (view coordinates), for placing every town and code in its region.
function inRing([x, y], ring) {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i], [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
const inPoly = (pt, poly) => inRing(pt, poly[0]) && !poly.slice(1).some((h) => inRing(pt, h));
function regionOf(country, lat, lon) {
  const pt = toView(project(fixLon(lon), lat));
  const cands = mapRegions.filter((r) => r.country === country);
  const hit = cands.find((r) => r.polys.some((p) => inPoly(pt, p)));
  if (hit) return hit.id;
  // On a coast the simplified outline may miss it: the region with the nearest border point.
  let best = null, bd = Infinity;
  for (const r of cands) for (const p of r.polys) for (const [x, y] of p[0]) { const d = (x - pt[0]) ** 2 + (y - pt[1]) ** 2; if (d < bd) [best, bd] = [r.id, d]; }
  return best ?? country;
}

// ---------------------------------------------------------------- towns
const places = [];
for (const line of fs.readFileSync(citiesFile, 'utf8').split('\n')) {
  const c = line.split('\t');
  if (c.length < 15) continue;
  const [name, lat, lon, cls, cc, pop] = [c[1], +c[4], +c[5], c[6], c[8], +c[14]];
  if (!NA_SET.has(cc) || cls !== 'P') continue;
  // The 50 states and DC have every Census place already; keep the territories.
  if (cc === 'US') continue;
  places.push([cc, regionOf(cc, lat, lon), name, lat.toFixed(5), lon.toFixed(5), pop]);
}
places.sort((a, b) => a[0].localeCompare(b[0]) || a[2].localeCompare(b[2]));
fs.writeFileSync(path.join(out, 'na-places.tsv'), ['country\tregion\tname\tlat\tlon\tpopulation', ...places.map((p) => p.join('\t'))].join('\n') + '\n');

// ---------------------------------------------------------------- postal codes
const postal = [];
for (const f of fs.readdirSync(zipDir).filter((f) => f.endsWith('.txt') && f !== 'readme.txt')) {
  for (const line of fs.readFileSync(path.join(zipDir, f), 'utf8').split('\n')) {
    const c = line.split('\t');
    if (c.length < 11 || !NA_SET.has(c[0]) || c[0] === 'US') continue;
    const [cc, code, place, lat, lon] = [c[0], c[1].trim(), c[2].trim(), +c[9], +c[10]];
    if (!code || !Number.isFinite(lat) || !Number.isFinite(lon) || (lat === 0 && lon === 0)) continue;
    postal.push([cc, code.replace(/\s+/g, ' '), lat.toFixed(4), lon.toFixed(4), place, regionOf(cc, lat, lon)]);
  }
}
postal.sort((a, b) => a[0].localeCompare(b[0]) || a[1].localeCompare(b[1]));
// Small places with a postal code but under 500 people (a prairie hamlet, an outport): add them to the
// town list at the average point of their codes, population unknown (0), so the town finder still finds them.
{
  const known = new Set(places.map((p) => `${p[0]}|${p[1]}|${p[2].toLowerCase()}`));
  const acc = new Map();
  // Canada only: its postal place names are communities; Mexico's are city neighborhoods (colonias).
  for (const [cc, , lat, lon, place, region] of postal) {
    if (!place || cc !== 'CA') continue;
    const k = `${cc}|${region}|${place.toLowerCase()}`;
    if (known.has(k)) continue;
    const a = acc.get(k) ?? { cc, region, place, lat: 0, lon: 0, n: 0 };
    a.lat += +lat;
    a.lon += +lon;
    a.n++;
    acc.set(k, a);
  }
  for (const a of acc.values()) places.push([a.cc, a.region, a.place, (a.lat / a.n).toFixed(5), (a.lon / a.n).toFixed(5), 0]);
  places.sort((a, b) => a[0].localeCompare(b[0]) || a[2].localeCompare(b[2]));
  fs.writeFileSync(path.join(out, 'na-places.tsv'), ['country\tregion\tname\tlat\tlon\tpopulation', ...places.map((p) => p.join('\t'))].join('\n') + '\n');
}
const tsv = ['country\tcode\tlat\tlon\tplace\tregion', ...postal.map((p) => p.join('\t'))].join('\n') + '\n';
fs.writeFileSync(path.join(out, 'na-postal.tsv.gz'), zlib.gzipSync(tsv, { level: 9 }));

// ---------------------------------------------------------------- the map file
const map = {
  about: 'North America for "Where am I now": Natural Earth v5.1.2 (public domain), projected Albers equal-area conic (standard parallels 20 and 60 N, center 40 N 96 W) and simplified. Built by tools/na-convert.',
  projection: { kind: 'albers', p1: 20, p2: 60, lat0: 40, lon0: -96, radiusKm: R, minX, maxY, scale },
  width: W,
  height: H,
  regions: mapRegions.map(({ polys, ...r }) => r),
};
fs.writeFileSync(path.join(out, 'na-map.json'), JSON.stringify(map));
const kb = (f) => (fs.statSync(path.join(out, f)).size / 1024).toFixed(0) + ' KB';
console.log(`${places.length} towns (${kb('na-places.tsv')}); ${postal.length} postal codes (${kb('na-postal.tsv.gz')}); ${mapRegions.length} map regions (${kb('na-map.json')})`);
