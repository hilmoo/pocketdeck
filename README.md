# PocketDeck

Use an Android phone on your Wi-Fi as a touch deck for a Windows PC: configurable buttons (hotkeys, launch, commands) and a live mirror of the Metrolist miniplayer.

- `server/` – Rust server (tray app). Embeds the phone UI from `web/`.
- `web/` – phone UI, plain HTML/CSS/JS, no build step.
- `android/` – tiny WebView shell that finds the server over mDNS.
- `config/example.toml` – annotated starting point.

Prebuilt server (agent included) and APK are on the Releases page. The APK is debug-signed, which is fine for sideloading.

PocketDeck is an independent project and is not affiliated with or endorsed by Metrolist or Elgato. Names are used only to describe compatibility.

## Run

With [Task](https://taskfile.dev) installed: `task run` (debug), `task release`, `task test`, `task --list` for the rest. Or by hand:

```
cd server
cargo build --release
target\release\pocketdeck-server.exe ..\pocketdeck.toml
```

The server runs in the system tray (no console). Left-click the icon (or choose **Open settings**) to edit the deck in your browser; the right-click menu also opens the config file and logs folder, toggles **Start with Windows**, and quits. Logs are in `%LOCALAPPDATA%\PocketDeck\logs` (last 7 days).

Started without arguments, the server uses `%LOCALAPPDATA%\PocketDeck\pocketdeck.toml` and creates it from `config/example.toml` if it is missing. Pass a path to use another file; that file must exist, so copy `config/example.toml` first (your own `pocketdeck.toml` is git-ignored).

Install the phone app with `cd android && ./gradlew installDebug`, then open it. It finds the PC automatically; the PC and phone must be on the same Wi-Fi. You can also open `https://<pc-ip>:8787` in any phone browser; it will warn about the self-signed certificate.

The first time a phone connects it asks for a pairing code. Right-click the tray icon, choose **Pair a phone…**, and type the 6-digit code it shows. Each phone pairs once; see [Security](#security).

Saving the config reloads it on the phone within a second. An invalid config keeps the last good one and shows an error toast. `bind` and `port` apply on restart.

## Settings editor

**Open settings** in the tray menu opens a page in your PC browser where you can add, reorder and edit pages, buttons and actions, with a live phone preview, a Lucide icon picker, a **Test** button that runs a button's actions on this PC, and undo/redo (`Ctrl+Z`, `Ctrl+Y`). `Ctrl+S` saves.

Saving regenerates `pocketdeck.toml` in a fixed format (comments are not kept) and keeps the previous file as `pocketdeck.toml.bak`. The running server then reloads it like any other edit, so phones update at once. If the file changed on disk after you opened the editor, saving asks whether to reload or overwrite. Changes to `bind` and `port` still need a restart.

## Config

```toml
[server]
bind = "0.0.0.0"
port = 8787

[[page]]
id = "main"            # unique
title = "Main"
columns = 4            # landscape; rows are derived unless `rows` is set
portrait_columns = 3   # optional
show_back = true       # optional; set false to drop the Back button on a page reached from a folder

[[page.button]]
id = "mute"            # unique across all pages
label = "Mute"
icon = "volume-x"      # optional; any Lucide icon name, see lucide.dev/icons
color = "#2d4a6b"      # optional
state = "system_mute"  # optional: "system_mute" follows Windows, "latch" is an on/off switch
action = { type = "hotkey", keys = "volume_mute" }
```

`icon` is a bare [Lucide](https://lucide.dev/icons) name (about 1,700 are built in, so the phone needs no internet). Emoji and image files are not supported; an unknown name is rejected with a suggestion. A button with no `icon` shows only its label.

### Clock and date widgets

A `[[page.button]]` with a `widget` shows information instead of running anything. It takes the same `id`, `label`, `color` and (on free-form pages) `rect` as a button, but no action, `open_page`, `state` or `icon`.

```toml
[[page.button]]
id = "clock"
widget = "clock"       # "clock" or "date"; omit for a normal button
format = "24h"         # clock: 24h (default), 12h, 24h_seconds, 12h_seconds; date: long (default), short, numeric
font_scale = 150       # text size in percent of the automatic size (25 to 400, default 100)
```

They show the phone's own time, date and language, so nothing is sent from the PC. In the settings editor, pick **Clock** or **Date** under Type on any button.

A button has exactly one of `action`, `actions = [...]` (run in order, stops at the first failure) or `open_page = "<page id>"` (a folder; pages with `hidden = true` only appear that way).

| Action | Parameters |
|---|---|
| `hotkey` | `keys`, e.g. `ctrl+shift+m`, `win+d`, `f5`, `media_next`, `volume_up` |
| `launch` | `target` (exe, file or URL), optional `args`, `cwd` |
| `command` | `command` (run with `cmd /C`), optional `cwd`, `hidden = true` |
| `delay` | `ms` (max 10000) |

### Miniplayer mirror

```toml
[[page]]
id = "player"
hidden = true
mirror = { preset = "metrolist", hide_on_pc = true, fps = 15, quality = 92, render_scale = 3.0 }
```

The first page is the home page, so a mirror page placed first opens straight into the player. The Back button only appears on pages reached from a folder button, never on home, and `show_back = false` removes it from any page.

A mirror page shows a live copy of the window. While a phone is watching, the real window is moved off-screen (`hide_on_pc`), and it returns when the phone leaves or the server quits. If the server is killed, the window is restored on the next start.

Tapping previous, play/pause, next or the progress bar sends the matching Windows media command. The expand and close buttons are not forwarded: no input method tried can click the window without moving your mouse cursor (see `docs/MILESTONE0_FINDINGS.md`).

### Sharper miniplayer (`render_scale`)

Metrolist draws the miniplayer at 420x240 pixels, so the mirror is soft on a phone. With `render_scale = 3.0` on the mirror, PocketDeck loads a small Java agent into the running Metrolist when you open the Player page: the miniplayer (only) renders at 3x, so 1260x720 pixels instead of 420x240, with the cover art decoded at full size, and its window grows to match. When you leave the page, PocketDeck switches the agent off and the miniplayer returns to its normal size before it is put back on your screen. Metrolist's code, settings and launcher are not modified, and its main window is never affected.

```
mirror = { preset = "metrolist", render_scale = 2.0 }   # 1.0 to 4.0; omit for no scaling
```

The agent jar is bundled inside `pocketdeck-server.exe` and unpacked to `%LOCALAPPDATA%\PocketDeck\agent` when needed, so there is nothing to download. A **JDK** (not just a JRE) must be on `PATH` or in `JAVA_HOME`, because attaching uses its `jdk.attach` module. A running Metrolist keeps the agent version it first loaded, so after updating PocketDeck, restart Metrolist once. If the agent cannot be attached, the mirror still works at normal sharpness and the reason is written to the log.

Building the server yourself: run `cd agent && ./gradlew jar` first, because a release build embeds `agent/build/libs/pocketdeck-agent.jar` and fails without it.

The agent hooks `Settings.getDensityScaleFactor`, `DesktopDensityProvider` and the window titled "Miniplayer"; if those names change it does nothing and Metrolist runs as usual. Its log is `%TEMP%\pocketdeck-agent.log`. If PocketDeck is killed while mirroring, the miniplayer stays large until the next time you open and leave the Player page. To load the agent permanently instead, set `JAVA_TOOL_OPTIONS=-javaagent:<jar>=scale=2.0` in Metrolist's launcher.

## Security

The settings editor is served only on `127.0.0.1` on a random port and is never reachable from the network. Each launch uses a fresh secret token that the tray puts in the page address; API calls without it, or with an unexpected `Host` header, are refused, so other websites open in your browser cannot reach it.

Phones must pair before they can see or press anything. The tray's **Pair a phone…** shows a random 6-digit code that works once, expires after two minutes and is burned after five wrong guesses. Entering it on the phone trades it for a long random session token, kept in an `HttpOnly`, `SameSite=Strict` cookie. The server stores only a hash of each token in `%LOCALAPPDATA%\PocketDeck\paired-devices.json`. Without a valid cookie the deck WebSocket answers 401, and requests whose `Origin` differs from the `Host` are refused, so other websites cannot drive it from a phone browser. **Forget all paired phones** in the tray revokes every session at once and disconnects them within a second.

The connection is HTTPS with a self-signed certificate that the server creates once in `%LOCALAPPDATA%\PocketDeck`. The Android app does not rely on certificate authorities: the first time it sees a PC it shows the certificate fingerprint and asks you to trust it. Compare it with the fingerprint in the **Pair a phone…** dialog, since that comparison is what rules out someone impersonating your PC on the Wi-Fi. The app then pins that certificate and warns if it ever changes. Deleting `tls-cert.pem` and `tls-key.pem` makes the server create a new certificate that phones must trust again. The phone only ever sends a button id, never a command, so the config stays the single source of truth.

## Extending

**New action type.** Add `server/src/deck/actions/<name>.rs` implementing the `Action` trait (`kind`, `label`, `params`, `validate`, `run`) and register it in `ActionRegistry::builtin` in `actions/mod.rs`. Use the helpers in `params.rs` to read parameters. `params` lists the fields the settings editor shows (name, label, help, kind, required), so a new action appears there with no editor change; a test checks that every action's declared params are accepted by its `validate`.

**Mirror another app.** In `server/src/mirror/config.rs` add a `Preset` variant and fill in its `window()` (title, class, process file), `media_app_id()` (the app's Windows media session id), `aspect_ratio()` and tap regions. Then use `mirror = { preset = "<name>" }` on a page. Find the window facts by enumerating top-level windows; find the media id by listing sessions from `GlobalSystemMediaTransportControlsSessionManager`.

**New phone widget.** Add `web/widgets/<type>.js` exporting `{ type, render(element, config, api) }` and register it in `web/app.js`. Draw icons with `icon(name)` from `web/design-system/icon.js`; styles use the shared tokens in `web/design-system/`. `render` may return a cleanup function. Unknown widget types show a placeholder.

## Development

```
cd server && cargo test
node --test "web/editor/*.test.js"   # editor history and store logic
cd android && ./gradlew assembleDebug
cd agent && ./gradlew test jar
```


## License

[MIT](LICENSE).

## Third-party assets

Icons: [Lucide](https://lucide.dev) (ISC, `server/src/icon_library/lucide/LICENSE`). Run `server/src/icon_library/update-lucide.ps1 <version>` to update them; it lists config icons the new version no longer has. Fonts: [Geist and Geist Mono](https://vercel.com/font) (SIL OFL 1.1, `web/design-system/fonts/LICENSE.txt`).
