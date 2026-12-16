# Bundled manuals

`manifest.json` lists the public-domain manuals the Reference Library ships with. Run

    npm run fetch:manuals

to download each one here and check it against the sha256 recorded in `manifest.lock.json` (written on the first download). The PDFs are not committed to git; the installer bundles whatever is in this folder. A manual that is listed but not downloaded shows "not installed" in the app.
