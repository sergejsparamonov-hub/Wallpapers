# Wallpapers 0.1.5 — user guide

## Install
1. Run `Wallpapers-Setup-0.1.5.exe`. No admin rights are needed; it installs only for you.
   The setup is not signed, so Windows SmartScreen may say "unknown publisher". Choose **More info → Run anyway**.
2. Choose the language, then the folder (default `%LOCALAPPDATA%\Programs\Wallpapers`).
3. Choose the options: **Start with Windows** (on) and **Desktop shortcut** (off).
4. At the end, leave **Run Wallpapers** on.

On the first start the Settings window opens and the first picture is downloaded within a few seconds.
Start Menu → **Wallpapers** has: Wallpapers, Wallpapers Settings, Uninstall Wallpapers.

## Use
- **Tray icon** (next to the clock): right-click for the menu, double-click for Settings.
  Menu items: Next / Previous wallpaper, Like (kept forever), Dislike (deleted, never shown again), Pause changing,
  About this picture (what and where, coordinates when known, "show on the map"), Open picture folder, Desktop preview, Show weather / calculator, Check for updates, Settings, Exit.
- **Hotkeys** (can be changed in Settings → Hotkeys): Ctrl+Alt+N next picture, Ctrl+Alt+C calculator,
  Ctrl+Alt+W weather on/off, Ctrl+Alt+L like.
- **Weather widget**: drag it anywhere. Right-click to hide it; double-click to open Settings.
- **Widget size**: both widgets start at 50 %. Drag the bottom-right corner (small lines), or hold Ctrl and turn the
  mouse wheel over the widget, or use Settings → Weather / Calculator → Size (30–200 %).
- **Calculator**: works like the Windows calculator. Click the buttons or type (0–9 + − * / % Enter, Backspace,
  Esc = C, Delete = CE). Ctrl+C copies the value, Ctrl+V pastes an expression such as `(1250*1.21)/3`.
  Clicking the big value copies it. Only the last result is kept. Drag it by the title row.
- Command line: `wallpapers.exe --settings`, `--next`, `--preview`, `--quit`.

## Settings (all saved in `%APPDATA%\Wallpapers\settings.ini`)
| Page | What |
|---|---|
| General | language, dark/light widgets, change interval (default 1 day), picture fit, start with Windows, offline mode, monitors |
| Categories | which categories and how often (%), own search words |
| Sources | Bing, Wallhaven, NASA, Unsplash / Pexels (free personal key), own folder, AI pictures |
| Pictures | folder (default `Pictures\Wallpapers`), delete after N days, size limit |
| Weather | on/off, place (automatic or search), °C/°F, days or day/night, widget or drawn on the picture, transparency, easier reading (off by default), size |
| Calculator | on/off, transparency, size |
| Hotkeys | change or turn off each hotkey |
| Updates | ask / automatic / off, update address, Check now |

**Save** writes the file and closes the window. **Close** throws the changes away.
API keys are stored encrypted for your Windows user.

## Files
- Pictures: `%USERPROFILE%\Pictures\Wallpapers\` (Liked ones in `Liked\`). A `.json` file next to each picture describes it.
- Settings, history, disliked list: `%APPDATA%\Wallpapers\`
- Current wallpaper image, weather cache, log (`wallpapers.log`), downloaded updates: `%LOCALAPPDATA%\Wallpapers\`

## Updates
The app checks the newest GitHub release once a day (and on **Check now**). Update address (Settings → Updates):
`https://github.com/sergejsparamonov-hub/Wallpapers/releases/latest/download` (an empty field means this address).
It accepts an update only when the signature of `latest.json` is valid and the setup file's SHA-256 matches. Then it runs the setup
silently and starts again. Settings and pictures are kept.

## Uninstall
Settings → Apps → Installed apps → **Wallpapers → Uninstall** (or Start Menu → Uninstall Wallpapers).
It removes the program, shortcuts and the autostart entry, and asks before it deletes the settings and the pictures (default: keep).

## Testing in the Windows Sandbox
- Turn the network **on**. Pictures, weather and place search need the internet.
- Windows Sandbox has a desktop, so the wallpaper changes for real. Use **Desktop preview** from the tray menu
  to see the made image with the weather drawn on it.
- Under Wine the preview window opens by itself, because Wine shows no wallpaper.

## Known limits of 0.1.5
- Automatic location uses the internet address (approximate, city level). The Windows location service is not used yet.
- OpenAI and Stability AI pictures need your own key and were not tested without one.
- The setup is not code-signed.
