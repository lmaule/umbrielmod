# UmbrielMod: config spec (step 1)

A GTK4 + libadwaita settings app, written in Rust, that edits the Umbriel
config file directly. Checked against Umbriel 0.1.0 (`noctalia-dev/umbriel`,
main branch, 2026-12-04).

## 1. What we're editing

- **File:** `$XDG_CONFIG_HOME/umbriel/config.toml` (falls back to
  `$XDG_CONFIG_DIRS`, then the packaged default). `umbriel -c <path>` can point
  elsewhere. Umbriel never writes the file itself.
- **Format:** TOML. `[include] files = [...]` and `[include.optional]` pull in
  other files, relative to the including file, with `~` and `$VAR` expanded.
- **Live reload:** Umbriel watches the file and its includes and applies valid
  changes on save. If a save is invalid, it keeps the last good config. Some
  keys only take effect after a restart (for example `general.autostart`,
  `xwayland`, all of `[drm]` and `[environment]`).
- **Size:** about 360 options across roughly 20 sections.

## 2. Tools Umbriel gives us (no running compositor needed for the first two)

| Command | What we use it for |
|---|---|
| `umbriel config schema --json` | Every key's path, type, min and max, allowed values, format, and default, plus the binary's version. **This drives the UI**, so the app keeps up with new Umbriel versions without a code change. |
| `umbriel config validate --json` | `valid` plus `diagnostics[]` with severity, message, file, line, column. Runs before every save. |
| `umbriel config get/set/unset` | In-memory overrides that are lost on restart. Used for optional live preview only, never for saving. |
| `umbriel outputs --json` | Connected monitors, their modes, and their positions, for the monitor page. |
| `umbriel keyboard-layouts --json` | Layout list for the keyboard page. |

Schema type names seen in the source: `bool`, `int`, `float`, `string`,
`string_array`, `color`, `int_array`, `int_or_string`, `int_or_string_array`,
plus grouping types `table`, `map`, `array_of_tables`. Paths use `name[]` for
arrays of tables (`window_rule[].match.app_id`) and `<name>` for user-named
keys (`output.<name>.scale`).

## 3. Sections and how each gets a page

**Auto-built from the schema** (a form row per key: switch, spin button,
dropdown, entry, colour button):

| Page | Sections |
|---|---|
| General | `[general]`, `[events]`, `[screencast]` |
| Appearance | `[appearance]` (borders, corners, title bars, blur, shadow), `[colors]` |
| Animation | `[animation]` (with a curve preview later) |
| Effects | `[effects]` |
| Layout | `[layout]` and its `scrolling`, `dwindle`, `master`, `stacking` tables |
| Overview and hot corners | `[overview]`, `[hot_corners]` |
| Input | `[input]`, `[input.keyboard]`, `touchpad`, `mouse`, `tablet`, `touch` |

**Custom pages** (need more than a plain form):

| Page | Sections | Why custom |
|---|---|---|
| Keybinds | `[keybinds]` | Search, key capture, conflict detection, action picker (about 200 actions). A bind is either a string or an inline table (`action`, `repeat`, `allow_when_locked`, `allow_when_inhibited`). **Defining `[keybinds]` replaces all built-in binds**, so the first edit must copy the defaults in. |
| Displays | `[output.<name>]` | Drag-to-arrange layout from `umbriel outputs --json`; mode, scale, transform, VRR, HDR, bit depth, workspaces. |
| Window and layer rules | `[[window_rule]]`, `[[layer_rule]]` | Ordered lists with a match block plus settings; add, remove, reorder. |
| Workspaces | `[[workspace]]`, `[workspaces]` | Ordered list with per-workspace layout overrides. |
| Scratchpads | `[[scratchpad]]` | Named list. Adding the first one removes the implicit `default`. |
| Startup and environment | `general.autostart`, `[environment]` | Editable lists; block the reserved variable names. |
| Advanced | `[drm]`, `[include]`, `[global_shortcuts]`, `[[security_context_rule]]`, `[[input.device]]` | Rarely used; list editors with clear warnings. `[drm]` must also be declared in the main file if an include sets it. |
| Raw editor | whole file | Fallback for anything above, with validation. |

## 4. Saving rules (your requirements plus safety)

1. **Edit the files directly**, using `toml_edit` so comments, ordering, and
   formatting survive. Umbriel merges includes first (required, then
   optional, in order) and the including file last, so the including file
   wins; arrays of tables (`[[window_rule]]` etc.) accumulate instead, and
   other arrays replace. A setting is changed in the file whose value is the
   one in effect; new settings go in the main file.
2. **Back up first.** Before the first write in a session, copy each file
   being changed to `~/.local/state/umbrielmod/backups/<timestamp>/`, keeping
   its path. Keep the last 20 by default, with a Restore button.
3. **Validate before writing.** Write the new text to a temp file beside the
   original (so relative includes still resolve), run `umbriel config validate
   -c <temp> --json`, and refuse to save if there are errors, showing
   them inline.
4. **Write atomically:** temp file, fsync, rename over the original. Follow
   symlinks to the real file first (dotfiles and Home Manager setups).
5. **Flag restart-only keys** so the user knows a change needs a re-login.
6. Changes are held as pending until the user presses Save, with undo and a
   review list, like HyprMod.

## 5. Stack

- Rust, `gtk4` + `libadwaita` crates. The look follows Noctalia's settings
  window (mockup option 6, approved 2026-12-05): search and Advanced /
  Overridden / Reset Page under the header, icon sidebar with a pill
  selection, accent page titles, pill tabs per config table, collapsible
  cards (`card.rs`), segmented buttons for short choice lists and steppers
  for numbers. Styling is `style.css`, using libadwaita named colours so the
  Noctalia palette recolours it.
- `toml_edit` for editing, `serde_json` for schema and validate output.
- Licence to decide: MIT matches Umbriel and NiriMod.

## 6. Open questions to check during step 2

- Whether the Arch package installs `umbriel` with the CLI on `PATH` for
  Flatpak sandboxes (Flatpak would need `flatpak-spawn --host`).

## 7. Reference docs (https://docs.noctalia.dev/umbriel/)

The docs site has the same pages as `docs/user/` in the Umbriel repo, which
this spec was checked against. Each app page links to its doc page from a help
button.

| App page | Docs |
|---|---|
| General | [configuration](https://docs.noctalia.dev/umbriel/configuration/) |
| Appearance | [appearance](https://docs.noctalia.dev/umbriel/appearance/), [title-bars](https://docs.noctalia.dev/umbriel/title-bars/) |
| Animation | [animation](https://docs.noctalia.dev/umbriel/animation/) |
| Effects | [effects](https://docs.noctalia.dev/umbriel/effects/) |
| Layout | [layout](https://docs.noctalia.dev/umbriel/layout/) plus scrolling, dwindle, master, stacking pages |
| Input | [input](https://docs.noctalia.dev/umbriel/input/), [pointer-and-focus](https://docs.noctalia.dev/umbriel/pointer-and-focus/) |
| Keybinds | [keybinds](https://docs.noctalia.dev/umbriel/keybinds/), [actions](https://docs.noctalia.dev/umbriel/actions/) |
| Displays | [outputs](https://docs.noctalia.dev/umbriel/outputs/), [display-features](https://docs.noctalia.dev/umbriel/display-features/) |
| Window and layer rules | [window-rules](https://docs.noctalia.dev/umbriel/window-rules/) plus placement, appearance, behavior; [layer-rules](https://docs.noctalia.dev/umbriel/layer-rules/) |
| Workspaces | [workspaces](https://docs.noctalia.dev/umbriel/workspaces/), [workspaces-overview](https://docs.noctalia.dev/umbriel/workspaces-overview/) |
| Scratchpads | [scratchpads](https://docs.noctalia.dev/umbriel/scratchpads/) |
| Advanced | [security](https://docs.noctalia.dev/umbriel/security/), [ipc](https://docs.noctalia.dev/umbriel/ipc/) |

## 8. Following the Noctalia colour scheme

**How Noctalia themes things** (checked in `noctalia-dev/noctalia`, main):
- Its built-in **GTK 4 template** writes `~/.config/gtk-4.0/noctalia.css` with
  libadwaita named colours (`@define-color accent_bg_color ...`,
  `window_bg_color`, `card_bg_color` and so on) and imports it into
  `gtk.css`. GTK only reads `gtk.css` at startup, so open apps don't update.
- It syncs dark or light mode to `org.gnome.desktop.interface color-scheme`,
  which libadwaita follows live through the settings portal.
- Its **Umbriel template** writes `~/.config/umbriel/noctalia.toml` (the
  `[colors]` tables) and adds it to `config.toml` under `[include.optional]`.

**What the app does:**
1. Dark and light follow the system automatically (`AdwStyleManager`).
2. A "Follow Noctalia colours" setting, on by default when
   `~/.config/gtk-4.0/noctalia.css` exists. The app loads that file as its own
   CSS provider and watches it, so a palette or wallpaper change recolours the
   app live without a restart, even if Noctalia's GTK 4 template isn't wired
   into `gtk.css`.
3. Fallback when that file is missing but Umbriel is running: subscribe to
   Umbriel's `theme` IPC event (which carries Noctalia's colours via
   `noctalia.toml`) and set the accent colour from `accent_primary`.
4. Otherwise, stock Adwaita.

**Effect on config editing:**
- Keys set in `noctalia.toml` are shown as "Managed by Noctalia" on the
  Colours page. The app never writes to that file, because Noctalia
  regenerates it. The user can choose "Override in my config", which writes
  the key to `config.toml`. This works because the including file always
  wins over its includes (checked in Umbriel's `config_merge.cpp`). The
  flip side: a `[colors]` key already in `config.toml` blocks Noctalia's
  colour for it, so the page flags those too.
- Noctalia's `apply.sh` rewrites `config.toml` itself, so the engine watches
  every loaded file and reloads (or warns, if there are unsaved changes)
  when one changes on disk.
