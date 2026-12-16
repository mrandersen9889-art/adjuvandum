# na-convert

Builds the North America data for "Where am I now" (batch W): `data/reference/na-places.tsv`,
`na-postal.tsv.gz` and `na-map.json`. Inputs, downloaded 2026-11-24:

- GeoNames postal codes, one file per country (CC BY 4.0, credit www.geonames.org):
  https://download.geonames.org/export/zip/ — `CA_full.csv.zip` (Canada's full six-character codes), `MX`, `PR`, `VI`,
  `GT`, `HN`, `CR`, `PA`, `DO`, `HT`, `GL`, `BM`, `TC`, `GP`, `MQ`, `PM`, `AI`. Unzip them into one folder.
- GeoNames `cities500.zip` and `admin1CodesASCII.txt` (CC BY 4.0): https://download.geonames.org/export/dump/
- Natural Earth v5.1.2 (public domain), GeoJSON from https://github.com/nvkelso/natural-earth-vector/tree/v5.1.2/geojson:
  `ne_10m_admin_1_states_provinces.geojson`, `ne_10m_admin_0_countries.geojson`.

Run:

    node --max-old-space-size=4096 tools/na-convert/convert.mjs <postal folder> <cities500.txt> <admin1CodesASCII.txt> <natural earth folder>

The map is projected Albers equal-area conic (20 and 60 N, center 40 N 96 W, as the USGS uses for North America) and
simplified; each town and postal code is placed in its state, province or country by point in polygon. The U.S.
states and DC keep the Census lists (tools/towns-convert); GeoNames adds everything else, including Puerto Rico.
Mexico's postal place names are neighborhoods (colonias), so only Canada's are added as small towns.
