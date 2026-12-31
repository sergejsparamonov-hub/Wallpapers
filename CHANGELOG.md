# Changelog

## 0.1.8 — 2026-12-31 — small improvements
- Small improvements. Please update today.

## 0.1.7 — 2026-12-31 — small improvements
- Small improvements. Please update today.

## 0.1.6 — 2026-12-31 — small fix
- Small fix. Please update today.

## 0.1.5 — 2026-12-19 — small improvements
- Small improvements. Please update before the end of December.

## 0.1.4 — 2026-12-15 — New Year 2027 without old years, Ukrainian theme, news, two places
- The category "New Year 2027" no longer brings pictures of earlier years (2015 … 2026): Wallhaven: only pictures uploaded in the last 120 days (newest first), and pictures whose tags name another year are skipped. Unsplash / Pexels: pictures whose description names another year are skipped (Unsplash also by upload day). Other categories work as before. When there are not enough fresh pictures, the next source is used (e.g. AI pictures).
- New theme "Ukraine" (blue background, yellow accent and a yellow stripe at the bottom of every widget). The theme list is now Dark / Light / Ukraine.
- Pictures from the internet must be at least about Full HD (1900×1000). Smaller ones are skipped and the next one is tried (before, anything from 1000×500 was accepted). Your own folder and AI pictures are not checked.
- Weather widget: animated icons (turning sun, drifting clouds, falling rain and snow, lightning, twinkling stars; can be switched off in Settings → Second place) and a second place (default: Odesa, Ukraine; the first one stays the default, e.g. Riga). The animated >> arrow in the widget switches the place, or it switches automatically every 5 … 60 seconds.
- New news widget (show / hide like the others, also in the tray menu and in Settings → News): the newest 5 headlines of the chosen countries (Latvia, Ukraine, Europe and the world) in English, Latvian or Ukrainian. A click on a headline opens the page. Sources: delfi.lv, lsm.lv, pravda.com.ua, ukrinform, Kyiv Independent, Euronews. There are no Russian pages.

## 0.1.3 — 2026-12-15 — third update key
- A third update key is accepted, so new versions can also be released from another computer.
  An update is still installed only when its signature is valid and the setup's SHA-256 matches.

## 0.1.2 — 2026-12-11 — second update key
- Updates can be signed with a second key, so new versions can be released from another computer.
  An update is still installed only when its signature is valid and the setup's SHA-256 matches.

## 0.1.1 — 2026-12-11 — smaller widgets, resizable
- Widgets are 2 times smaller by default (size 50 %). Old settings files without a size get 50 % too.
- Widgets can be resized: drag the bottom-right corner (small lines show it), Ctrl + mouse wheel over the widget
  (10 % steps), or the new "Size" sliders in Settings → Weather / Calculator (30–200 %). Fonts never get smaller than
  9 px, so the text stays readable.
- "Easier reading" (darkening the picture under the widgets) is smoother now: no dark rings or stripes
  ("moiré") around the widget. It is off by default; turn it on in Settings → Weather.
- Moving or resizing a widget now redraws the wallpaper at once (before, the dark area stayed at the old place).
- After the update from 0.1.0 "easier reading" is off too (new INI key `[Weather] Darken`; the old `DimUnder` is
  ignored). Where the weather and calculator areas overlap, the picture is no longer darkened twice.
- "About this picture" tells what is on the picture and where: **What** (Bing / NASA title, Unsplash / Pexels
  description, Wallhaven tags), **Place** (Bing, Unsplash), **Coordinates** (Unsplash, when the photographer saved them).
  When a place is known, it offers to show it on Google Maps.
- Updates come from GitHub: the update address is now
  `https://github.com/sergejsparamonov-hub/Wallpapers/releases/latest/download` (also when the field was empty).

## 0.1.0 — 2026-12-11 — first full build
- Installer `Wallpapers-Setup-0.1.0.exe` for the current user (no admin): EN/LV/RU/UA, Start Menu group
  (Wallpapers, Wallpapers Settings, Uninstall), "Start with Windows", optional desktop shortcut, entry in Apps & Features.
  Uninstall asks before it deletes the settings and the pictures. `/S` = silent install (used by updates).
- Real wallpapers from Bing, Wallhaven, NASA APOD, Unsplash and Pexels (own key), an own folder, and AI pictures
  (Pollinations.ai free; OpenAI / Stability with an own key). Categories by % and own search words.
  On errors the next source is tried; without internet a saved picture is used (offline mode).
- The wallpaper image is made to fit the monitors: one picture, a different picture on each monitor, or one wide picture.
  Weather can be drawn on the picture; "easier reading" darkens the picture under the widgets.
- Pictures are saved in `Pictures\Wallpapers` with a description file and deleted after 20 days (Liked are kept).
  Previous / Next walk through the history; Dislike deletes the picture and never downloads it again.
- Real weather from Open-Meteo (place search, or approximate place from the internet address), updated every 30 minutes,
  the last forecast is kept for offline use. New icons: fog, thunderstorm.
- New calculator like the Windows "Standard" calculator: buttons, keyboard, Ctrl+C / Ctrl+V, only the last result is saved.
- Updates: the app reads a signed `latest.json` (Ed25519) from the update address, checks SHA-256 of the setup and
  installs it silently. The address is empty until the GitHub release channel is set up.
- New picture groups "New Year 2027" and "Fireworks" (on by default, 10 each; AI pictures get festive extra words).
- License: GNU GPL v3 or later (LICENSE file, also installed with the app; shown on the About page).
- Fix: the calculator stayed a white box until it was clicked (empty text line crashed the drawing).
  A program error is now written to the log file.
- Log file `%LOCALAPPDATA%\Wallpapers\wallpapers.log`; API keys in the INI are encrypted for the Windows user (DPAPI).

## 0.0.1 — 2026-12-11 — Phase A design prototype
- Desktop preview with 5 sample pictures (landscape, sea, space, city, AI flowers), Next/Previous, Like, Dislike, Pause, About this picture.
- Weather widget, Android-like: big temperature, city, high/low, "feels like", 1–5 days or day/night, °C/°F, dark/light style.
  It can be a widget on the desktop or drawn on the wallpaper. It has transparency, "easier reading" (darkens the picture under the widgets) and click-through.
- Calculator widget: type an expression and press Enter. The last result is saved in the INI, and a click copies it.
- Settings window with 9 pages: General, Categories (% sliders), Sources (Bing, Wallhaven, NASA, Unsplash, Pexels,
  own folder, AI), Pictures (folder, delete after 20 days), Weather, Calculator, Hotkeys (can be changed), Updates, About.
- 4 languages: EN / LV / RU / UA. The first start uses the Windows language, and a change applies immediately.
- Tray icon + menu, hotkeys Ctrl+Alt+N / C / W / L, only one copy runs at a time.
- Settings are saved to `%APPDATA%\Wallpapers\settings-demo.ini`.
