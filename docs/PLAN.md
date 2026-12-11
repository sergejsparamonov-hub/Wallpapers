# Wallpapers — plan v2 (2026-12-11, 64-bit; Phase A done, Phase B 0.1.0 built)

## Context
This is a Windows wallpaper app in Rust. It has weather and calculator widgets, 4 languages, an installer, and self-update from GitHub.
Project: `~/projects/shared/Wallpapers` (shared, sync is set up on work).
v2 includes the user's answers to plan v1:
- 64-bit only (changed 2026-12-11: the user first said 32-bit, then chose 64-bit)
- update details explained
- a picture folder in the user's profile with auto-delete after 20 days
- AI pictures
- the monitors feature can be turned on/off
- hotkeys can be changed
- **first a design prototype to test in the Sandbox, then the full build**
- GitHub Releases for updates, and install for the current user only.

## 1. Platform
- **64-bit Windows exe** (`x86_64-pc-windows-gnu`). The user first said 32-bit and changed it to 64-bit on 2026-12-11.
  It is built in the container `localhost/wallpapers-build:1` (`tools/Containerfile.build`: fedora:44 + `rust-std-static-x86_64-pc-windows-gnu mingw64-gcc mingw32-nsis`).
  The UI uses the Win32 API directly (`windows-sys`): no OpenGL, and the exe is about 530 KB.

## 2. Phases
**Phase A — Design prototype (first, for the Sandbox).** This is a real exe that shows how everything looks, using sample data and no internet:
settings window with all tabs, tray menu, weather widget (5-day and day/night views), calculator widget, transparency sliders,
language switch LV/RU/UA/EN, light/dark style. It saves nothing important (only its own test INI). The user tests it in the Sandbox
and says what to change. Then Phase B starts.

**Phase B — first full build 0.1.0** (in this order): core (tray, INI, languages, single instance, log, autostart) → sources +
picture folder + setting the wallpaper → real settings → weather → calculator → AI pictures → installer → updater → docs/CHANGELOG.
Test in the Sandbox, then on a real PC.

## 3. Features
1. **HD/4K wallpapers** sized to each monitor (fill / fit / stretch / center).
2. **Change interval** 15 min … 7 days, default 1 day; Next/Previous in the tray.
3. **Start with Windows** (HKCU Run key, no admin), switch in the settings.
4. **Categories with % sliders** (Flowers, Landscapes, Cities, Space, Sea, Mountains, Forest, Animals, Abstract, Cars, Minimal, New Year 2027, Fireworks, own words);
   weighted random pick with no repeats.
5. **Languages** LV / RU / UA / EN, change applies immediately; on first start the Windows language is used.
6. **Weather** (Open-Meteo, free, no key): location by country → city search or automatic; °C/°F; 1–5 days or day/night;
   layout like the Android widget; on/off; widget on the desktop or **drawn into the picture**.
7. **Calculator** widget: only the last result is saved; on/off.
8. **Transparency** slider for each widget (20–100%), and **easier reading** (dim area under the widgets).
9. **Settings** in `%APPDATA%\Wallpapers\settings.ini`.
10. **Sources**: Bing (daily), Wallhaven, NASA (space), Unsplash / Pexels (free personal key), own folder, **AI pictures** (point 6).
    Google has no free wallpaper service, so it is not possible.
11. **Tray menu**: Next, Previous, Like ★ (kept forever), Dislike (never again), Pause, About this picture, Settings, Exit.
12. **Offline mode**: no internet → pictures already in the folder are used.
13. **Monitors** (on/off switch, default off): different picture on each monitor, or one wide picture across all. When off, one picture on all monitors.
14. **Hotkeys, all changeable** in Settings → Hotkeys (press the new key combination, conflicts are shown):
    Next wallpaper `Ctrl+Alt+N`, Show/hide calculator `Ctrl+Alt+C`, Show/hide weather `Ctrl+Alt+W`, Like `Ctrl+Alt+L`. Each can be turned off.

### Picture folder + auto-delete (your point 3)
- Folder: `%USERPROFILE%\Pictures\Wallpapers` (visible, you can open it from the tray), changeable in the settings.
  Subfolder `Liked` for ★ pictures.
- **Pictures older than 20 days are deleted** (the number of days can be changed, and 0 = never). The check runs once a day and at start.
- **Never deleted:** Liked pictures and the picture that is on the screen now. An optional size limit (for example 2 GB) deletes the oldest pictures first.
- The folder also supplies offline mode.

### AI-generated pictures (your point 6)
- New source **"AI pictures"** with its own % share like the other sources.
- The prompt is made from the category ("calm sea at sunset, wide landscape, highly detailed") or your own prompt text;
  you can see and edit the prompts in the settings.
- Providers:
  - **Pollinations.ai**: free, no key. Pictures are about 2K, so the app upscales them to the monitor size; quality is OK, not true 4K.
    Before building I check that it is still free and works.
  - **OpenAI images / Stability AI**: better quality, but they need your own paid API key (stored encrypted with Windows DPAPI in the INI,
    never in plain text). Optional.
- Each AI picture is marked "AI" in "About this picture"; the prompt is saved next to the picture.

## 4. Updates — how they work (your point 2)
**Where they come from:** a public GitHub repo `Wallpapers`. Each version is a GitHub *Release* with 3 files:
`Wallpapers-Setup-x.y.z.exe`, `latest.json` (version, download link, SHA-256, short "what's new" text in 4 languages), `latest.json.sig`.
The app always reads one fixed address:
`https://github.com/<owner>/Wallpapers/releases/latest/download/latest.json`. GitHub sends the newest release, so no API key is needed and there is no request limit.

**In the app:**
1. The app checks 2 minutes after start and then once every 24 h (Settings → Updates: *Ask me* (default) / *Install automatically* / *Off*,
   plus a **Check now** button, the current version and the last check time).
2. Newer version found → tray message "Wallpapers 0.1.1 is available — what's new … [Install] [Later]".
3. Install → downloads the setup into `%LOCALAPPDATA%\Wallpapers\updates`. The app checks the **SHA-256** and the **signature**
   (Ed25519; the public key is built into the exe, so a fake file from someone else is refused).
4. The app starts `Setup.exe /S /UPDATE` and closes itself. The installer replaces the program files (it **keeps settings, pictures
   and Liked**), then starts the new version. If something fails, the old exe is restored from a backup copy.
5. The Windows proxy settings are used, so it also works on the work network.

**On my side (making a release):** `release.sh 0.1.1` builds the exe and setup, writes `latest.json` from the CHANGELOG, and signs it.
The private signing key is kept only by the maintainer (never in the repository or any shared storage), with an offline backup.
Upload: `gh` is not installed here. Either install `gh` and log in once, or upload the 3 files by hand on the GitHub release page (2 minutes).
I need from you: the GitHub account/owner name, and you create the public repo `Wallpapers` (or I do it after `gh` login).

## 5. Installer (NSIS, current user only, no admin)
- **Install folder:** `%LOCALAPPDATA%\Programs\Wallpapers`.
- **Installer pages:** in EN/LV/RU/UA, with checkboxes "Start with Windows" and "Desktop shortcut".
- **Start Menu group "Wallpapers":** Wallpapers, Settings, Uninstall.
- **Apps & Features entry:** with version and icon.
- **Uninstall:**
  - stops the app and removes the files, shortcuts and Run key;
  - then asks "Delete settings?" and "Delete picture folder?" (both default No).
- **SmartScreen:** Windows shows "unknown publisher" the first time, because the exe is not signed with a paid certificate.

## 6. Project layout
```
Cargo.toml  build.rs (icon, version info, manifest: DPI-aware, common controls v6)
src/main.rs app.rs config.rs i18n.rs  lang/{en,lv,ru,uk}.toml
src/sources/{bing,wallhaven,nasa,unsplash,pexels,local,ai}.rs  picker.rs  library.rs (picture folder, 20-day clean-up, Liked)
src/wallpaper.rs (monitors, resize, set)  weather.rs geo.rs  hotkeys.rs  updater.rs  autostart.rs
src/ui/{tray,settings,widget_weather,widget_calc,draw}.rs   src/demo.rs (Phase A sample data)
assets/  installer/wallpapers.nsi  build.sh  release.sh  CHANGELOG.md  docs/ (guide in 4 languages)  docs/PLAN.md
```
Work cycle: `sync-shared.sh Wallpapers` → `project.sh lock Wallpapers` → work → `sync-shared.sh Wallpapers` → `project.sh unlock Wallpapers`.
A local git repo in the project; pushed to GitHub when the first release is made.

## 7. Verification
- `cargo test` on Linux: picker weights, INI read/write, 20-day clean-up (Liked kept), calculator, hotkey parsing, every language has all texts,
  version compare + signature check (good/bad file).
- Container build: 0 warnings, 64-bit exe (`file` shows PE32+ x86-64).
- **Phase A in the Sandbox:** the exe is tested in Windows Sandbox. Check that all tabs open, the 4 languages work, the widgets drag and are transparent, and the tray menu works.
  User feedback → changes.
- **Phase B in the Sandbox:** install with `/S`, then a script copies the file list, `.lnk` files and the registry export to `C:\out`; pictures download
  (network on), weather for Riga, AI picture, INI written, uninstall cleans everything.
  Not testable in Wine: the real desktop wallpaper, the Start Menu and a reboot. Those are tested on the real PC.
- **Real PC 0.1.0:** install, Start Menu, 4K picture on the big monitor, reboot → autostart, widgets, hotkeys, update 0.1.0 → 0.1.1, uninstall.
