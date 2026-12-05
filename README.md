# UmbrielMod

A settings app for the [Umbriel](https://docs.noctalia.dev/umbriel/) Wayland
compositor, built with Rust, GTK 4 and libadwaita. It edits your
`~/.config/umbriel/config.toml` directly and can follow the
[Noctalia](https://docs.noctalia.dev/noctalia/) colour scheme.

![UmbrielMod's Appearance page, coloured by Noctalia](docs/screenshot.png)

The layout follows Noctalia's own settings window: search at the top left,
**Advanced** and **Overridden** switches with **Reset Page** at the top right,
an icon sidebar, pill tabs and collapsible cards. Settings your config changes
carry an **Override** badge with a **Reset** button; Overridden hides the rest.
Advanced shows expert settings (such as `[drm]` and raw TOML values) and the
Advanced page.

> Early development. Every page works; see below for what's still rough.

| Page | What it does |
|---|---|
| General, Appearance, Animation, Effects, Layout, Workspaces, Input | Forms built from Umbriel's own list of settings (`umbriel config schema`), so new Umbriel options show up without an app update |
| Keybinds | Search, add, edit and remove shortcuts, record keys by pressing them, action suggestions, and warnings when two binds are the same keys written differently. The first edit copies Umbriel's built-in binds into your config, since a `[keybinds]` table replaces them |
| Window rules, Workspaces, Scratchpads | Lists of `[[window_rule]]`, `[[layer_rule]]`, `[[workspace]]` and `[[scratchpad]]` entries; add, reorder, remove, and edit each one as TOML |
| Displays | Every connected or configured monitor with all its `[output.<name>]` settings |
| Startup and environment | Autostart commands and environment variables |
| Advanced | Each config file, with a text editor for anything without its own page |

Still to come: dragging monitors to arrange them, form editors for rules
instead of TOML, and descriptions under each setting.

![The Keybinds page](docs/keybinds.png)

## Noctalia colours

With **Follow Noctalia colours** on (main menu, on by default), the app
loads the palette Noctalia's GTK 4 template writes to
`~/.config/gtk-4.0/noctalia.css` and reloads it whenever Noctalia changes
it, so a new palette or wallpaper recolours the app without a restart.
Turn on the GTK 4 template in Noctalia's settings for this.

## How saving works

Your config stays yours. UmbrielMod:

- edits the file in place and keeps your comments, ordering and formatting
- changes a setting in whichever file it comes from when you split your
  config with `[include]`, and never edits Noctalia's generated
  `noctalia.toml` (an edit overrides it in `config.toml` instead)
- checks the new config with `umbriel config validate` before saving, and
  saves nothing if Umbriel reports an error
- backs up every file it is about to change to
  `~/.local/state/umbrielmod/backups/`, keeping the last 20 saves plus the
  first copy it ever took of each file
- replaces each file in one step, so Umbriel never sees a half-written file,
  and writes through symlinks to your dotfiles
- refuses to save over a file that changed on disk since it was opened

## Layout

| Path | What |
|---|---|
| `crates/umbriel-config` | The config engine: loading, includes, editing, validation, backups, saving. No GTK. |
| `crates/umbrielmod` | The GTK 4 / libadwaita app. |
| `data/dev` | A sample schema and a stand-in `umbriel` for developing without Umbriel installed. |

## Installing

Download a package from the
[releases page](https://github.com/lmaule/umbrielmod/releases), or from the
artifacts of the latest **Packages** workflow run for an unreleased build.

| Package | For | Install |
|---|---|---|
| `umbrielmod_*_amd64.deb` | Ubuntu 24.04+, Debian 13+ | `sudo apt install ./umbrielmod_*_amd64.deb` |
| `umbrielmod-*.x86_64.rpm` | Fedora 40+, openSUSE Tumbleweed | `sudo dnf install ./umbrielmod-*.x86_64.rpm` |
| `UmbrielMod-*-x86_64.AppImage` | Any x86_64 distribution (GTK and libadwaita bundled) | `chmod +x UmbrielMod-*.AppImage && ./UmbrielMod-*.AppImage` |

The .deb and .rpm need GTK 4.14+ and libadwaita 1.5+ from your
distribution. All three expect `umbriel` on your `PATH`.

To publish a release, push a tag: `git tag v0.1.0 && git push origin v0.1.0`.

## Building

Needs Rust, GTK 4.14+ and libadwaita 1.5+ (on Arch:
`pacman -S gtk4 libadwaita`; on Debian/Ubuntu:
`apt install libgtk-4-dev libadwaita-1-dev`).

```sh
cargo run --release
cargo test
```

To try it without Umbriel installed, point it at the stand-in:

```sh
UMBRIELMOD_UMBRIEL=data/dev/fake-umbriel cargo run
```

`UMBRIELMOD_CONFIG=<path>` edits another config file instead of
`~/.config/umbriel/config.toml`.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
