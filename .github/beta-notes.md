# Hyrule Tracker 3.0.0 beta 3

Windows x64, portable. Download `Hyrule-Tracker.exe` and run it. Nothing to install, and no other
file is needed next to it.

This is the Rust rewrite, and it is early.

What it does:

- Opens a window titled `Hyrule Tracker` with the 2.0.7 shell: the sidebar and its three nav groups, the page header, the bottom tab bar, and the More panel once the window is 640 px or narrower.
- Tab and Shift+Tab move a focus ring across every nav row, Enter and Space act on it, and the ring wraps at both ends.
- Uses the 2.0.7 palette, type scale and icon set, drawn in Bahnschrift and Segoe UI.
- Reads a save folder. On the start screen, type or paste the folder that holds the `slot_*` directories and press **Open folder**, or press **Browse** and pick it with the Windows folder picker. **Search saves** scans the usual installation folders again. A `slot_*` folder, the profile above it or the game folder all work.
- The Overview fills from that save: the progress card with the big percent, the bar and the objective count, plus the Hearts and Gold Skulltulas cells.
- The Checklist page draws its toolbar: search, Hide collected, Collapse all and Expand all, the Quest progress and Extras toggles, the three part headings, and cards with a head, a bar and tiles.

What it does not do yet:

- The Checklist categories are not filled from the save yet, so that page shows its empty line.
- The place box, the other three metric cells, the chapter list and the activity list wait.
- Does not talk to an emulator, has no map, journal or overlay.
- The metric icons are line glyphs for now, not the item artwork.
- No settings screen, no locale switch, no tray icon, no updater, no installer.

The exe is unsigned, so Windows SmartScreen warns. Choose More info, then Run anyway.

Check the download against `Hyrule-Tracker.exe.sha256`.

The Electron app for macOS, Linux, the phone and Decky is unchanged and still ships as 2.0.8.
