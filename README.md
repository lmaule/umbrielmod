# UmbrielMod

A settings app for the [Umbriel](https://docs.noctalia.dev/umbriel/) Wayland
compositor, built with Rust, GTK 4 and libadwaita. It edits your
`~/.config/umbriel/config.toml` directly and can follow the
[Noctalia](https://docs.noctalia.dev/noctalia/) colour scheme.

> Early development. The config engine is in place; the GUI is next.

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

## Building

```sh
cargo test
```

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
