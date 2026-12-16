# System requirements

Measured on 2026-12-08 with the release build, on a test household of five people (a grandmother who needs
care, two adults, two children) with about 25 products, a written plan, two contacts and a finished emergency.

## The computer it was built and tested on

| | |
| --- | --- |
| Computer | HP Laptop 17t-cn300 |
| Processor | Intel Core i5-1334U (13th generation): 10 cores, 12 threads, up to 4.6 GHz |
| Memory | 32 GB |
| Disk | 2 TB NVMe solid-state drive |
| Graphics | Intel Iris Xe (built in), screen 1600 × 900 |
| Windows | Windows 11 Pro, 64-bit |

## What the app uses there

| What | Measured |
| --- | --- |
| Opening it (PIN check, opening the encrypted database, the dashboard) | 0.3 to 0.5 seconds |
| Readiness | 0.6 seconds |
| Hunker-Down Test, a 2-week winter storm | 1.2 to 1.9 seconds |
| Village simulation (2,000 Monte Carlo runs) | 1.0 second |
| A one-page report (Readiness dashboard) | 0.4 seconds |
| Searching the 8,200 USDA foods | 0.25 seconds |
| Memory at rest, after unlocking | about 470 MB in all (about 235 MB its own; the rest is shared Windows code) |
| Memory after the heaviest screens | about 600 MB in all (about 340 MB its own) |
| Processor at rest | under 1% of one core (about 0.4 seconds of work a minute; nothing runs in the background) |
| Memory for the PIN check | 64 MB for about half a second (on purpose: it makes guessing a PIN slow) |
| The program | 38 MB |
| The installer | about 350 MB (the app, its photos, and Microsoft's WebView2 so no internet is needed) |
| The Library's books (six downloads) | about 6.7 GB |
| A household's own records | a few MB (the author's household: 6 MB, 48 MB with its backups) |

The same steps were timed again with the app held to 4 of the 12 processor threads, then to 2. The times did
not change: the app does its work on one core at a time. **The number of cores barely matters; the speed of one
core does.**

## The least it needs

| | Minimum | Recommended |
| --- | --- | --- |
| Windows | Windows 10 or 11, 64-bit (Intel or AMD) | Windows 11, 64-bit |
| Processor | Any 64-bit dual-core from about 2015 on | Any laptop processor from the last 6 to 8 years |
| Memory | 4 GB | 8 GB or more |
| Disk | 1 GB free without the Library; 8 GB with it | A solid-state drive, 10 GB free |
| Screen | 1280 × 720 (the window can shrink to 720 × 520) | 1366 × 768 or larger |

Not supported: Windows 7 and 8 (Microsoft's WebView2 no longer runs on them), 32-bit Windows, macOS and Linux
(the app is built for Windows only). Windows on ARM computers should run it through Windows' own x64 emulation,
but this has not been tested.

## On half or a quarter of this laptop

- **Half** (for example an older Core i3 or i5 with 8 to 16 GB): no difference anyone would notice. Nothing in
  the app needs more than one core, and memory use stays under 1 GB.
- **A quarter** (for example a budget laptop with a Celeron or Pentium N-series processor, 4 to 8 GB, and a slow
  eMMC or spinning disk): it works. One of those processors does roughly a quarter to a third of this laptop's
  work per core, so the heavy steps take 2 to 4 times as long: opening the app 1 to 2 seconds, Readiness
  1.5 to 2.5 seconds, a 2-week Hunker-Down Test 4 to 8 seconds, the village simulation 3 to 4 seconds. Typing,
  menus and ordinary screens stay quick. With 4 GB, close other programs while using it; large Library books are
  the heaviest thing it opens.

These are estimates from the measurements above, not tests on such a machine.

## What it runs on (supporting software)

| | |
| --- | --- |
| Microsoft Edge WebView2 Runtime | Draws the app's screens and shows the Library's PDF books. **Included in the installer** and installed without the internet if it is missing (it comes with Windows 11 already). |
| Windows' own C runtime (Universal CRT) | Part of Windows 10 and 11. Nothing to install. |
| Nothing else | No .NET, no Java, no Visual C++ redistributable, no PDF reader, no account, no internet. |

Helpful, not required: a USB stick (backups, the Library, sharing); Wi-Fi or Bluetooth (trading with a household
met in person, with no internet); a printer (the recovery key, one-page plans, the binder); a camera (QR codes);
and a way to charge the computer when the grid is down.

## PDFs: no Adobe Acrobat or other reader

The Library's books open inside Adjuvandum. Microsoft's WebView2, which the installer carries, includes the same PDF
viewer as the Edge browser, and the app shows each book in its own window with it (`components/GuideView.svelte`).
No Adobe Acrobat, no other PDF reader and no internet are needed. Reports are made as PDFs by the app itself.

## Mac and Linux (not built, not tested: an estimate)

The app is built with Tauri, which also makes Mac and Linux programs from the same code. What would carry over:

| | Mac (macOS 11 or later) | Linux (Ubuntu 22.04 or similar) |
| --- | --- | --- |
| Screens, database, encryption, every calculation | Carry over unchanged | Carry over unchanged |
| What draws the screens | Apple's WebKit, built into macOS: nothing to install | WebKitGTK: a system package (libwebkit2gtk-4.1) the installer would require |
| Library PDFs | Shown by macOS's own PDF support | Older WebKitGTK versions do not show PDFs and newer ones vary: to be safe, a PDF viewer (pdf.js, free) would be added to the app |
| Bluetooth trading and the system-lock check | Windows-only code today: would need rewriting for macOS | Windows-only code today: would need rewriting for Linux (BlueZ) |
| Speed | The heavy steps depend on one core's speed: Apple M-series Macs are faster per core than the test laptop, so a little faster | About the same as Windows on the same computer |
| Memory | About the same or a little less (WebKit is lighter than WebView2) | About the same or a little less |
| Disk | About the same | About the same |
| Installing | Needs an Apple developer account ($99 a year) to sign it, or macOS warns that it cannot check it | No signing needed; packages for .deb and AppImage |

In short: the figures in this document would hold within about 20% on a Mac or Linux computer of the same speed. The
work to get there is in the Bluetooth, system-lock and (on Linux) PDF parts, plus building and testing on each system.
