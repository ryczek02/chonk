# Changelog

Version numbers follow [Semantic Versioning](https://semver.org). The newest version is at the top.

## Unreleased

- New macOS icon for Liquid Glass (macOS 26 and newer), with light, dark, clear and tinted looks.
- `scripts/install-macos.sh` builds `chonk.app` and installs it in Applications.
- Click "folders could not be read" in the status bar to see which folders are missing. On macOS chonk points to the Full Disk Access setting when the missing folders are in your home folder.
- While a scan runs, the status bar shows how many folders were read and which folder was read last.
- Drop a folder on the window to scan it.
- Back and forward through the folders you opened: `<` and `>` buttons, mouse back and forward buttons, Cmd+[ and Cmd+] on macOS, Alt+Left and Alt+Right on Windows and Linux. The mouse back button used to go up one folder.

## 0.1.1 - 2026-12-07

- First version with downloads. The 0.1.0 tag has none because its macOS build did not run.
- No changes to the app since 0.1.0.

## 0.1.0 - 2026-12-07

- First release.
- Live treemap of any disk or folder. The map updates while the scan runs.
- Click a block to open a folder. Backspace, Esc or the mouse back button go up.
- Side list with the biggest items in the current folder.
- Right click to show an item in Finder or Explorer, or to copy its path.
- Builds for Windows (x64), Linux (x64) and macOS (Apple chip).
