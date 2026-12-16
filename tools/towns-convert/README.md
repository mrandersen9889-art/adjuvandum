# towns-convert

Builds `data/reference/towns.tsv` and `data/reference/zcta.tsv` for "Towns in reach" on Kits › Vehicles (src-tauri/src/bugout/towns.rs). All three inputs are U.S. Census Bureau files (public domain), downloaded 2026-11-21:

- https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_place_national.zip
- https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_zcta_national.zip
- https://www2.census.gov/programs-surveys/popest/datasets/2020-2024/cities/totals/sub-est2024.csv
- https://www2.census.gov/programs-surveys/metro-micro/geographies/reference-files/2023/delineation-files/list1_2023.xlsx (metro areas by county)
- https://www2.census.gov/programs-surveys/metro-micro/geographies/reference-files/2023/delineation-files/list2_2023.xlsx (principal cities)
- https://www2.census.gov/programs-surveys/popest/datasets/2020-2024/metro/totals/cbsa-est2024-alldata.csv (metro populations)

Unzip the two Gazetteer files into a folder of their own, then run:

    node tools/towns-convert/convert.mjs <2024_Gaz_place_national.txt> <2024_Gaz_zcta_national.txt> <sub-est2024.csv> <list1_2023.xlsx> <list2_2023.xlsx> <cbsa-est2024-alldata.csv>

towns.tsv keeps incorporated places of 2,500 people or more in the 50 states and DC (6,891 rows); zcta.tsv keeps every ZIP code tabulation area's internal point (33,791 rows). Together about 1 MB, embedded in the app.

Road miles are straight-line miles × 1.25 (Ballou, Rahardja and Sakai 2002, "Selected country circuity factors for road travel distance estimation", Transportation Research Part A 36(9): 843-848: about 1.20 for U.S. roads, estimates up to 1.25; the higher is used so reach is never overstated).

The metro column marks a **suburb**: a town whose main county lies in a metropolitan area of 500,000+ people and that is not one of that area's OMB principal cities (3,324 of the 6,891 towns). `xlsx.mjs` reads the delineation spreadsheets without any library.

Size scale: small town 2,500 to 9,999; town 10,000 to 49,999 (OMB micropolitan core); city 50,000 to 249,999 (OMB metropolitan core); large city 250,000+ (our choice).

`places.mjs` builds `data/reference/places.tsv` from the same place Gazetteer: every Census place of any size
(incorporated places and CDPs) in the 50 states and DC, its internal point and land area (31,830 rows, about 1 MB),
for finding a ZIP from a town and state (src-tauri/src/location):

    node tools/towns-convert/places.mjs <2024_Gaz_place_national.txt>
