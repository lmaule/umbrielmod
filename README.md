# UmbrielMod

A settings app for the [Umbriel](https://docs.noctalia.dev/umbriel/) Wayland
compositor, built with Rust, GTK 4 and libadwaita. It edits your
`~/.config/umbriel/config.toml` directly and can follow the
[Noctalia](https://docs.noctalia.dev/noctalia/) colour scheme.

![UmbrielMod's Appearance page, coloured by Noctalia](docs/screenshot.png)

> Early development. The settings pages built from Umbriel's own list of
> options work, with save, undo and reset. Keybinds, displays, window rules,
> workspaces, scratchpads and a raw editor are next.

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
