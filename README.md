# Wallpapers

A Windows app (Rust, 64-bit) that sets HD/4K wallpapers from the internet by category, with a weather widget and a
Windows-like calculator on the desktop. 4 languages: English, Latvian, Russian, Ukrainian.

How to use: [docs/USER-GUIDE.md](docs/USER-GUIDE.md) · Plan and design: [docs/PLAN.md](docs/PLAN.md) · Changes: [CHANGELOG.md](CHANGELOG.md)

## Download
**[Wallpapers-Setup-0.1.5.exe](download/Wallpapers-Setup-0.1.5.exe)**: Windows 10/11, 64-bit. It installs for the current
user and needs no admin rights. The SHA-256 is in [download/SHA256SUMS.txt](download/SHA256SUMS.txt).
The setup is not code-signed, so SmartScreen may say "unknown publisher". Click **More info → Run anyway**.

The installer:
- adds a Start Menu group (Wallpapers, Wallpapers Settings, Uninstall);
- can start the app with Windows;
- can add a desktop shortcut;
- adds an entry in *Apps & Features*.

Uninstall asks before it deletes your settings and pictures.

## Features
**Wallpapers**
- HD/4K wallpapers from Bing, Wallhaven, NASA APOD, Unsplash, Pexels (own API key), your own folder, and AI pictures
  (Pollinations.ai free; OpenAI / Stability with your own key).
- Categories with % sliders: Flowers, Landscapes, Cities, Space, Sea, Mountains, Forest, Animals, Abstract, Cars,
  Minimal, New Year 2027, Fireworks, plus your own search words.
- Change interval (default 1 day), Previous / Next, Like (kept forever) / Dislike (never shown again), Pause.
- Pictures are deleted after 20 days. Without internet, a saved picture is shown (offline mode).
- Multi-monitor: the same picture on all monitors, a different picture on each, or one wide picture.

**Weather**
- Weather from Open-Meteo, as an Android-like widget or drawn on the wallpaper. Widgets can be resized (corner, Ctrl + wheel).
- Place search or automatic place, °C/°F, 1–5 days or day/night, transparency.

**Calculator**
- Small calculator like Windows "Standard": buttons, keyboard, copy/paste. Only the last result is saved.

**App**
- Tray menu, hotkeys you can change, all settings in `%APPDATA%\Wallpapers\settings.ini`. API keys are encrypted for the Windows user.
- Signed updates: `latest.json` is checked with Ed25519, the setup with SHA-256.

## Build (on Linux, inside a container; nothing is installed on the host)
```
./build.sh          # unit tests + 64-bit exe + installer -> dist/wallpapers.exe, dist/Wallpapers-Setup-<version>.exe
./build.sh test     # only the unit tests
tools/release.sh <download-base-url>   # signed latest.json for the in-app updater (needs the private release key)
python3 tools/make_icon.py res/app.ico # redraw the app icon
```
- The build runs in the podman container `localhost/wallpapers-build:1` (Rust, mingw-w64 and NSIS). It is made from
  `tools/Containerfile.build` on the first run.
- The cargo cache and target dir are in `~/.cache/wallpapers-build/`.
- The version is set only in `Cargo.toml`; the exe version info and the installer take it from there.
- The release signing key is never stored in this repository. Its public half is built into the app (`src/updater.rs`).

## Code
| File | What |
|---|---|
| `src/main.rs` | start, command line (`--settings`, `--next`, `--preview`, `--quit`), single instance, tray, hotkeys, timer, history |
| `src/worker.rs` | background thread: picks category + source, downloads, offline fallback, weather, place search, updates, clean-up |
| `src/net.rs` | HTTPS via WinHTTP (Windows proxy + certificate store) |
| `src/sources.rs` | Bing, Wallhaven, NASA APOD, Unsplash, Pexels, Pollinations / OpenAI / Stability |
| `src/library.rs` | picture folder: description files, Liked, disliked list, clean-up |
| `src/compose.rs` | builds the wallpaper image: fit modes, monitors, dimmed area, weather panel |
| `src/wallpaper.rs` | monitors, widget places, sets the Windows wallpaper, autostart |
| `src/weather.rs` | Open-Meteo forecast + geocoding, ipapi.co location, weather codes → icons |
| `src/updater.rs` | `latest.json` + Ed25519 signature + SHA-256 |
| `src/settings.rs` | settings window (9 pages) |
| `src/widgets.rs` | weather widget, also painted onto the wallpaper |
| `src/calc_widget.rs`, `src/calc_model.rs` | calculator with buttons |
| `src/preview.rs` | "desktop preview" window with the made wallpaper |
| `src/config.rs`, `src/secret.rs` | settings, INI read/write, DPAPI for API keys |
| `src/i18n.rs` | all texts in EN/LV/RU/UA |
| `src/menu.rs`, `src/ui.rs`, `src/log.rs`, `src/util.rs` | menu, Win32/GDI helpers, log file, small helpers |
| `installer/wallpapers.nsi` | NSIS installer (4 languages, Start Menu, autostart, uninstall) |
| `res/` | icon and manifest; the version info is made by `build.rs` |

## Testing
- `./build.sh` runs 36 unit tests.
- The installer, widgets and settings are also checked under Wine. HTTPS does not work there, so downloads, weather
  and place search are checked on real Windows or in Windows Sandbox.

## Credits
Pictures belong to their authors and services (see *About this picture* in the tray menu).
Weather data: [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0).

## License
Copyright (C) 2026 the Wallpapers authors.

This program is free software: you can redistribute it and/or modify it under the terms of the
**GNU General Public License** as published by the Free Software Foundation, either **version 3** of the License, or
(at your option) any later version. It is distributed WITHOUT ANY WARRANTY. See [LICENSE](LICENSE) for the full text.

## Picture credits
Included photo: by Jan Fidler, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/), [Wikimedia Commons](https://commons.wikimedia.org/w/index.php?curid=46100832), cropped.
