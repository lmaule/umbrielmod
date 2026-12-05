#!/usr/bin/env bash
# Take screenshots of UmbrielMod in Xvfb with the sample Noctalia palette and
# the stand-in umbriel CLI. Usage: packaging/screenshots.sh <binary> <out-dir> [page...]
set -euo pipefail
bin="$(realpath "$1")"; out="$(realpath -m "$2")"; shift 2
pages=("${@:-appearance input keybinds}")
repo="$(cd "$(dirname "$0")/.." && pwd)"
home="$(mktemp -d)"
mkdir -p "$home/.config/umbriel" "$home/.config/gtk-4.0" "$out"
cp "$repo/data/dev/sample-config.toml" "$home/.config/umbriel/config.toml"
cp "$repo/data/dev/noctalia-sample.css" "$home/.config/gtk-4.0/noctalia.css"
for page in ${pages[@]}; do
    HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_STATE_HOME="$home/.local/state" \
    UMBRIELMOD_UMBRIEL="$repo/data/dev/fake-umbriel" UMBRIELMOD_PAGE="$page" \
    ADW_DEBUG_COLOR_SCHEME=prefer-dark GSK_RENDERER=cairo \
        xvfb-run -a -s "-screen 0 1080x920x24" bash -c "
            '$bin' & pid=\$!
            sleep 5
            xdotool mousemove 1079 919
            import -window root '$out/$page.png'
            kill \$pid" >/dev/null 2>&1
    echo "$out/$page.png"
done
