# Hyrule Tracker 3.0.0 beta 2

Windows x64, portable. Download `Hyrule-Tracker.exe` and run it. Nothing to install.

This is the Rust rewrite, and it is early.

What it does:

- Opens a window titled `Hyrule Tracker` with the 2.0.7 shell: the sidebar and its three nav groups, the page header, the bottom tab bar, and the More panel once the window is 640 px or narrower.
- Tab and Shift+Tab move a focus ring across every nav row, Enter and Space act on it, and the ring wraps at both ends.
- Uses the 2.0.7 palette, type scale and icon set, drawn in Bahnschrift and Segoe UI.
- The Overview page draws: the progress card with the big percent, the bar and the place box, the five metric cells, the Threads of Time+ chapter list and the Recent activity list. Until a save can be loaded it shows the empty save prompt.
- The Overview actions route: Open checklist, View adventure and Open log switch to their pages.

What it does not do yet:

- No save is read, so the Overview shows the empty prompt and no counters move. The other page bodies are still empty.
- Does not talk to an emulator, has no map, checklist, journal or overlay.
- The five metric icons are line glyphs for now, not the item artwork.
- No settings, no locale switch, no tray icon, no updater, no installer.

The exe is unsigned, so Windows SmartScreen warns. Choose More info, then Run anyway.

Check the download against `Hyrule-Tracker.exe.sha256`.

The Electron app for macOS, Linux, the phone and Decky is unchanged and still ships as 2.0.8.
