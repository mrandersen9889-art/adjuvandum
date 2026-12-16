# ZIP elevations (data/reference/zcta-elevation.tsv)

Built once, by hand, on 2026-12-08 (author: "is it possible to use the Zip Code to figure for the relative altitude
you are in? Might need an import of data for that, but its okay to do so"). The app never runs these: it reads the
finished file, offline.

1. `node fetch.mjs ../../data/reference/zcta.tsv meters.tsv`: reads each Census ZIP area center from zcta.tsv and
   asks Open Topo Data (api.opentopodata.org) for its elevation, 100 points a request, about one request a second (its
   public limit). Dataset `srtm90m,aster30m`: NASA SRTM 90 m, and ASTER 30 m where SRTM has no data (north of 60° N).
   Resumes where it left off if stopped.
2. `node tofeet.mjs meters.tsv ../../data/reference/zcta-elevation.tsv`: meters to whole feet.

Result: 33,791 ZIP areas, none missing. Checked: Des Moines 50309, 801 ft; Omaha 68102, 1,004 ft; Denver 80202,
5,220 ft. A ZIP area's center can sit well above or below its town in the mountains (Santa Fe 87501 reads 8,839 ft;
the city is near 7,000), so Stoves and fuel lets a household enter its own elevation.
