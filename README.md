<div align="center">

<p align="center">
  <img src="https://capsule-render.vercel.app/api?type=transparent&height=120&color=gradient&text=KHOAI%20FISH&fontSize=60&fontAlignY=55" alt="KHOAI FISH" />
</p>

<p><strong>An ultra-lightweight desktop aquarium overlay and folder ecosystem for Linux and Windows.</strong></p>

<p>
  <a href="https://github.com/khoai-tay-lab/khoai-fish/releases"><img alt="Latest Release" src="https://img.shields.io/github/v/release/khoai-tay-lab/khoai-fish?label=version&style=flat-square&color=blue"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
  <img alt="Language: Rust" src="https://img.shields.io/badge/language-Rust-blue?style=flat-square">
  <img alt="Platform: Linux X11 | Windows" src="https://img.shields.io/badge/platform-Linux%20X11%20%7C%20Windows-blue?style=flat-square">
</p>

<p>
  <a href="#features">Features</a> &middot;
  <a href="#installation">Installation</a> &middot;
  <a href="#configuration--ui">Configuration &amp; UI</a> &middot;
  <a href="#cli--build-from-source">CLI &amp; Build from Source</a> &middot;
  <a href="#architecture--behavior">Architecture &amp; Behavior</a>
</p>

</div>

![Fish swimming across a transparent desktop aquarium above the taskbar](assets/picture/desktop.png)

> **Platform status:** The aquarium daemon supports Linux X11 and Windows. The settings UI and `--update` command install newer releases.

## Features

| Area | What it does |
| --- | --- |
| Desktop aquarium | Windows fish stay inside the selected monitors’ work areas and Linux fish swim above the bottom dock. |
| Feeding | Click to release radial food bursts; fish detect nearby pellets and pursue them with accelerating, curved motion. |
| Folder and app migration | Fish move among the Desktop, folders, and allowed app windows using a normalized posterior model and species active hours. |
| Species | Ships 24 species with five archetypes, local-hour schedules, Unicode sprites, directional heads, and per-part RGBA colors. |
| Configuration | Shares one JSON file between the GUI and daemon modes of `khoai-fish`. Both platforms hot-reload saved changes. |
| Configuration app | Provides a live ASCII preview, species controls, active hours, persistence actions, and instant English/Vietnamese switching. |

### Reef fish

In **Aquarium & Species → Reef fish** (**Bể Cá & Loài → Cá biển**), pick a species or add all missing reef species, then save. Existing tanks retain their settings. New entries start at one fish, or zero if the tank already has 1,000 fish. Selecting an existing entry preserves its count.

The reef collection includes Ocellaris Clownfish, Blue Tang, Yellow Boxfish, Volitans Lionfish, Mandarin Dragonet, Royal Gramma, Yellow Tang, Emperor Angelfish, Copperband Butterflyfish and Banggai Cardinalfish. Two more species live near the floor. The Golden Seahorse hovers upright above it and the Scarlet Hermit Crab walks along it. Drop food near their level to feed them. The settings previews and Windows overlay use original generated artwork. The Linux overlay uses glyphs. Swimming parameters are animation settings.

Defaults: 75 fish at 30 FPS. Supported ranges: 1–1,000 fish and 1–120 FPS.

## Installation

### Prebuilt release files

Download the installer for your platform from [GitHub Releases](https://github.com/khoai-tay-lab/khoai-fish/releases).

| Platform | Installer |
| --- | --- |
| Debian/Ubuntu x86-64 | `khoai-fish_<version>_amd64.deb` |
| Windows x86-64 | [`khoai-fish-setup.exe`](https://github.com/khoai-tay-lab/khoai-fish/releases/latest/download/khoai-fish-setup.exe) |

### Linux X11

Install the downloaded `.deb` with:

```sh
sudo apt-get install ./khoai-fish_*_amd64.deb
```

Launch `khoai-fish-ui` from the application menu or terminal. **Start with session** is enabled by default for new configurations. Confirm **Save & Apply (Reset)** to write `~/.config/autostart/khoai-fish.desktop` and start the aquarium. For a foreground daemon run, use `khoai-fish --daemon`.

A **full X11/Xorg session** is required, with X11 SHAPE, XInput2, an EWMH window manager, an existing Desktop directory, and a compositor for ARGB transparency. Wayland and XWayland sessions are rejected: X11 cannot enumerate native Wayland windows to clip the overlay safely. Changing `DISPLAY` or running only this app through XWayland does not solve that limit.

The Desktop path comes from `xdg-user-dir DESKTOP` when available, with `~/Desktop` as the fallback. The configured path must exist.

In the settings UI, **Check for updates** shows the latest release and enables **Update Now** when a newer version is available. System `.deb` installations update through `pkexec apt-get`; portable Linux installations extract both binaries from the release package and swap them in place. Both paths restart the daemon and UI.

### Windows

Run `khoai-fish-setup.exe` to install both binaries under `%LOCALAPPDATA%\khoai-fish` without an administrator prompt. Setup creates Start Menu and Desktop shortcuts and launches the aquarium and settings UI. On a fresh install you can opt into automatic startup at sign-in. To change it later, open **System & Updates**, toggle **Start aquarium with Windows**, and click **Save Config**. This updates the current user's Windows Run entry and removes older Startup scripts without resetting your aquarium.

**Choosing monitors on Windows.** Open **System & Updates** and choose **All monitors** (the default) or check individual displays by name and resolution. Click **Save Config** to apply changes without resetting the population. The primary display is labeled. With All monitors enabled, newly connected displays join automatically.

Fish can cross touching work areas where there is room for their bodies. Gaps, excluded displays, and taskbars block movement. Food stays on selected displays. An application tank spanning monitors uses its largest intersection with a selected work area. Disconnecting a display moves desktop fish to the remaining selected displays. If none are available, the aquarium waits until one reconnects or you change the selection. The Windows overlay supports a bounding rectangle of up to 64 million pixels including gaps.

Left-click the Windows tray icon to open settings. Right-click for **Settings**, **Pause** or **Resume**, and **Exit**. Exit saves the aquarium and stops it for this session. The icon stays available while paused.

**Update Now** downloads and runs the latest installer silently, then restarts the aquarium and UI. Windows daemon mode tracks visible Explorer windows and desktop icons when accessible, and watches the Desktop and configuration file for changes.

## Configuration & UI

### Visual configuration

`khoai-fish-ui` opens the bilingual `EN` / `VI` settings UI; `khoai-fish --daemon` runs the aquarium. `khoai-fish` without arguments also opens the UI for compatibility. The preview updates as you edit species.

![Bilingual khoai-fish settings window with live ASCII preview and species controls](assets/picture/app.png)

| Tab | Controls |
| --- | --- |
| Aquarium & Species | Live ASCII preview; name, count, size, speed, archetype, global `food_smell_radius` and per-species override, active hours, head/body/tail glyphs, and RGBA colors. |
| Apps & Folders | Visible application windows with process and title labels, custom window classes, `FullWindow` or `TitlebarOnly` mode, priority folders, and recent-visit weighting. |
| Effects | FPS, idle delay, feeding, bubbles, resize ejection, cursor radius, and dive probability. |
| System & Updates | Desktop path, session autostart, live Running/Paused/Stopped status, Save Config, Pause/Resume, Start/Stop Aquarium, current/latest versions, and Update Now. |

The update view shows a progress bar and checking, download, installation, and restart stages in English or Vietnamese.

**EN / VI** switches languages immediately. **Save Config** writes JSON and hot-reloads the daemon while preserving fish state; **Pause/Resume** persists the paused setting; **Stop/Start Aquarium** preserves state across daemon restarts. **Save & Apply (Reset)** asks for confirmation before clearing saved fish state and spawning a new population. Direct JSON edits also hot-reload. Changing the Desktop path requires restarting the daemon. The UI saves to the default config path even if the daemon uses `--config`.

### Direct JSON editing

The file is created with 24 default species and settings on first launch:

| Platform | Path |
| --- | --- |
| Linux | `~/.config/khoai-fish/config.json` |
| Windows | `%APPDATA%\khoai-fish\config.json` |

Edit and save this file directly to hot-reload a running aquarium. A corrupt or incompatible file is backed up before defaults are loaded. Top-level fields include `config_version`, `language` (`vi` or `en`), `fps`, `idle_sleep_secs`, `paused` (default `false`), `enable_feeding`, `enable_bubbles`, `enable_resize_ejection`, `species`, `allowed_app_classes`, `priority_folders`, `prioritize_frequent_targets` (default `true`), `autostart`, `desktop_path`, `cursor_flee_radius`, `food_smell_radius` (default `260.0` screen pixels), and `base_dive_probability`. Legacy `priority_keywords` and `ignored_keywords` remain readable but do not affect migration weights.

`config_version` is currently `1`. Older files are migrated with missing fields filled from defaults; existing species, colors, glyphs, app classes, and priority folders are retained. If a file cannot be parsed or migrated, the app copies it to `config.json.bak` (or a numbered backup if one already exists), writes a default config, and shows a bilingual notice in the GUI.

Each species sets `name`, `count`, `archetype`, `scale`, `speed`, `active_hours`, head/body/tail glyphs and RGBA colors, and an optional `food_smell_radius` override. Active hours use local time: start inclusive, end exclusive, equal hours active all day, and overnight ranges supported. Scale is 0.5–2.0; speed is multiplied by 25 for screen pixels per second. The combined sprite is limited to 12 characters. Optional `extra_rows` and `flare_sprite` preserve legacy sprite detail. At least one species must use an archetype other than `PatrolPredator`. `allowed_app_classes` selects `FullWindow` or `TitlebarOnly` by class; `priority_folders` adds destinations beside detected bookmarks and starred folders.

Focused app windows and opened or modified folders update recency information in `state.json`. Folder symlinks and directory shortcuts share a canonical identity with file-manager windows when the path can be resolved. Migration ranks recent visits and accounts for proximity and container capacity. `prioritize_frequent_targets` controls visit-based weighting.

### Behavior archetypes

| Archetype | Motion profile |
| --- | --- |
| `Schooling` | Strong cohesion and alignment, quick turns, strong cursor response. |
| `GracefulCruiser` | Gentle turns and light flocking; favors preferred folders. |
| `Territorial` | Holds a personal zone, avoids flocking, briefly flares near intruders. |
| `BottomDweller` | Stays near the bottom with modest flocking. |
| `PatrolPredator` | Patrols, picks a smaller fish to pursue, then rests between chases. |

Select **Full tank** in the live preview to see interactions between species. Mini-Sharks, Arowanas and Volitans Lionfish use **Patrol predator** by default. Changing this behavior in the species editor controls which species hunt. A large koi stays peaceful and a territorial betta can flare without hunting.

A predator picks a fish of another species within 250 pixels in the same tank. It must be at least 25% larger, including growth from meals. The target darts away and nearby schoolmates of its species scatter. Predators give up at close range, when the target gets away, or after about 2.4 seconds. They rest for 6–12 seconds before trying again. Food and click reactions interrupt chases. No fish are eaten, and golden seahorses and scarlet hermit crabs are left alone on the bottom.

Glyphs stay upright while their positions tilt and undulate. The renderer selects left/right and pitched head glyphs from the fish's heading and mirrors directional tail glyphs, including Braille patterns. The UI preview uses the same heading and wave calculations.

## CLI & Build from Source

### Launch modes and daemon options

```text
khoai-fish
khoai-fish-ui
khoai-fish --update
khoai-fish-ui --update
khoai-fish --daemon [--config PATH] [--species PATH] [--debug-windows]
```

| Option | Behavior |
| --- | --- |
| No arguments or `khoai-fish-ui` | Open the bilingual configuration GUI. |
| `--daemon` | Run the aquarium without opening the GUI. |
| `--update` | Check GitHub Releases and install a newer version using the platform installer. |
| `--config PATH` | Load and watch an alternate shared config file on Linux. |
| `--species PATH` | Load a legacy species JSON asset for this session; it does not overwrite the shared config. |
| `--debug-windows` | Log changing X11 window diagnostics to stderr. |
| `--help` | Show usage. |

Example:

```sh
khoai-fish --daemon --debug-windows 2> /tmp/khoai-fish-windows.log
```

The diagnostic log includes window and frame IDs, stacking order, escaped `WM_CLASS` and titles, bounds, classification, visibility, hidden state, and workspace. It prints an initial snapshot and subsequent changes. `Desktop`, `AllowedFileManager`, and `Occluder` identify roles; `included=false` explains omissions. The overlay's own window ID is excluded. Titles are logged only with this flag. Stop a foreground aquarium with Ctrl-C or `SIGTERM`.

### Build on Linux

Install Rust and the X11/GTK development packages. On Debian or Ubuntu:

```sh
sudo apt-get update
sudo apt-get install -y libx11-dev libxrender-dev libxfixes-dev libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
cargo test
cargo build --release
```

The outputs are `target/release/khoai-fish` and `target/release/khoai-fish-ui`. Run `cargo deb` to create the Debian package. Regular unit tests do not open an overlay.

Release `.deb` files are built on Ubuntu 22.04 with a glibc 2.35 symbol ceiling and smoke-tested on Debian 12. This covers Ubuntu 22.04 and newer and Debian 12 and newer at the glibc level; other shared-library dependencies must also be available. Debian 11 has glibc 2.31 and needs an older build baseline.

Build the Windows binaries natively with the MSVC Rust toolchain and Visual Studio C++ Build Tools:

```powershell
cargo test
cargo build --release
```

The outputs are `target\release\khoai-fish.exe` and `target\release\khoai-fish-ui.exe`. Inno Setup compiles `packaging/windows/khoai-fish.iss` into `dist\khoai-fish-setup.exe`. Version tags (`v*`) trigger the release workflow to publish both installers.

The ignored pixel-clearing tests require a composited X11 session:

```sh
cargo test platform::linux::tests -- --ignored --test-threads=1
```

## Architecture & Behavior

### Components and rendering

| Component | Responsibility |
| --- | --- |
| `src/core` | Species, circadian rules, flocking, food, folder ownership, shared configuration. |
| `src/platform` | Renderer, window tracker, and watcher traits with Linux X11 and Win32 implementations. |
| `src/ui.rs` | `eframe`/`egui` GUI with `rfd` folder selection. |
| `src/main.rs` | GUI/daemon dispatch, platform event loops, file watching, config reload, simulation steps, and state saves. |

The overlay spans the full screen on X11 and the selected work areas on Windows. Linux X11 uses an ARGB window with an empty input shape for click-through behavior; the Desktop swim floor uses the work area bottom and dock or panel geometry while retaining full screen width. Windows uses each monitor’s `rcWork` for swim boundaries, per-monitor DPI awareness, and transparent hit testing. On Windows, desktop fish swim over application windows by default. Clear **Show desktop fish over windows** in **System & Updates** and save to restrict them to exposed desktop areas. Feeding still requires exposed background. Linux keeps desktop clipping.

Linux XRender caches glyph masks and repaints dirty sprite rectangles. Servers without an ARGB visual use a one-bit XShape fallback.

The tracker samples EWMH stacking and geometry, including frame extents, and resolves listed clients through their parent chain even if the frame has its own `WM_CLASS`. Root-tree children supply stacking when EWMH lists are empty and add unlisted panels or popups. Client and frame coordinates are translated to the root. Hidden, minimized, and other-workspace windows are excluded; an unset window type counts as `NORMAL`. Occlusion clips partially covered glyphs and food.

Folder pools use normal windows from Thunar, Nautilus (`org.gnome.Nautilus` included), Dolphin, Nemo, PCManFM, or Caja; class matching is case-insensitive. Eligible titles resolve to unambiguous directories under the configured Desktop; an ambiguous basename is ignored, while a `Desktop` title resolves to the root. Other applications occlude the Desktop unless explicitly allowed by class. Folder panes start 36 pixels below the client top edge, a fixed estimate rather than widget-level inspection. The overlay stays above clients but is transparent over occluding regions and uses the X11 root rectangle as its screen boundary.

### Folder and app migration

![Fish entering and emerging from desktop folders and app windows](assets/picture/folder.png)

- The Desktop is depth zero. Files and directories are tracked through depth four below it and inside visible Home entries. Symlink directories are not traversed. Inventory is capped at 10,000 nodes; changes are coalesced for one second.
- Top-level portals use `metadata::desktop-icon-position`, `metadata::nautilus-icon-position`, or `metadata::nemo-icon-position` if GIO provides coordinates. A background thread batches `gio info -a "metadata::*"` every two seconds. Otherwise portals use an 84-by-84 hitbox and a grid at `(48, 48 + index * 100)`. Open panes use a separate synthetic grid that tracks pane bounds and child lists.
- Migration samples a normalized posterior `P(H_k | E)` over free Desktop (`H_0`), folders, and allowed open app containers (`H_1..H_N`). Evidence combines visit recency rank, visit score, proximity, and capacity; full containers receive zero weight. During a species' `active_hours`, the Desktop receives about 90% of the habitat probability when other destinations are available; outside those hours it receives about 10%. Local sub-folder exploration has its own posterior.
- During the first 60 seconds after startup, fish reassess habitat on a 12-second cadence. Steady reassessment runs every five minutes, and active-hour boundaries trigger another decision. Decisions are staggered to avoid moving every fish at once.
- A fish seeking a child steers toward a visible portal. Contact retries use `base_dive_probability * max(0.85^depth, 0.45)` per second, doubled outside active hours and capped at one. Open folders have top and left exit portals to their immediate parent. Transitions have a two-second cooldown.
- Fish in closed files or folders become dormant. Opening a folder wakes residents inside its pane; closing or minimizing makes them dormant unless another visible window shows the same folder. Closed-folder residents ascend one level at a time and reappear at a parent portal.
- A file-open notification evacuates residents of that file exactly one level with a burst velocity. Focusing a window or the Desktop does not evacuate folder or application residents. If the parent is closed, residents stay dormant. Fish never modify the files they inhabit.
- Overlapping open tanks transfer fish to the closest containing window center. Dragging moves residents, and ownership persists when tanks split. Flocking and food seeking span connected window chains; the Desktop does not connect otherwise separate windows.
- Population IDs, container membership, positions, and visit history are saved automatically to `~/.local/state/khoai-fish/state.json` on Linux or `%LOCALAPPDATA%\khoai-fish\state.json` on Windows. Positions are not written each frame. Changed state is saved during a session and flushed on graceful shutdown; Windows also captures state when the session ends or the overlay closes. Saved positions are restored when they still fit current bounds.

`notify` watches directories through depth three and detects children through depth four; registrations follow new and renamed directories. A separate nonblocking inotify subscription detects `IN_OPEN` because `notify` 6 does not subscribe to it. Indexers and other processes can trigger evacuation; the event does not prove a human opened the file.

### Feeding and foraging

![Click-to-feed radial pellet burst with fish foraging on the desktop](assets/picture/feet.png)

Fish alternate between steady cruising, slower glides, and faster bursts on individual schedules. They steer away from walls and slow down near pellets. Automatic desktop trips skip icons within 64 pixels of the work area edges.

A left-click within 120 pixels startles nearby fish for 0.32 seconds, even when feeding is disabled. In Windows overlay mode, clicks over apps can startle fish without dropping food. Seahorses and hermit crabs flee along the floor.

Each left-click on exposed aquarium background drops food. The first or a slow click drops one pellet; clicks within 350 ms increase the burst by one per click, up to five. Desktop-icon and non-aquarium app clicks reset the burst. Clicks pass through the overlay. Hit tests exclude known file-manager item hitboxes, but their synthetic grid may differ from actual GTK icon positions. Windows uses the mouse event position for feeding, with frame polling as a fallback. Desktop clicks work even when another app retains keyboard focus. Only windows above the Explorer desktop can obscure the wallpaper.

**Hunger** ranges from 0 (full) to 100 (very hungry). Fish start with different appetites. Each pellet lowers the eater’s hunger by 50 points, and hunger rises by one point every two seconds of simulation. Below 30, fish ignore food even on contact. From 30 to 75, they notice food farther away and swim faster toward it. At 75 and above they use their full detection range and sprint speed. Hunger survives restarts and settings reloads. Hover over a fish in the live preview to see that preview fish’s hunger.

**Bottom feeding.** A pellet that brings hunger below 30 can produce one small brown dropping 5–17 seconds later if the fish is still full. Droppings sink like pellets. Only species with the Bottom dweller behavior can eat them, including the seahorse and hermit crab. They satisfy hunger and contribute to growth. Eating a dropping never generates another.

**Growth.** Each pellet a fish eats adds 5% of its configured size over two seconds of simulation time. Extra meals queue up to a total increase of 50%. Growth belongs to the individual fish and survives a desktop aquarium restart. The live preview has its own temporary population. Use **Save Config** to keep your fish. **Save & Apply (Reset)** starts a new population at base size.

Pellets burst radially in 2D with random speed, then sink at 24 pixels per second and settle on the floor of the clicked desktop or folder. Golden seahorses and scarlet hermit crabs move along the bottom to collect pellets beneath them, including food in corners. Fish detect reachable pellets within `food_smell_radius` (or their species override), then accelerate and turn toward the predicted pellet position. After the initial flinch, a fish following food ignores the cursor until the chase ends. You can leave your pointer over the feeding spot. Pellets disappear when eaten, when their window closes, or after two minutes. At most 100 pellets remain active; new food evicts the oldest first.

### Tests

`cargo test` covers schedules, migration posteriors, persistence, feeding, folder transitions, and platform behavior. Live appearance and pixel-clearing checks require a composited X11 session.
