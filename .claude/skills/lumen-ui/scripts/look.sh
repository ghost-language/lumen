#!/usr/bin/env bash
# Makes pictures of scenes, always the same five of each: look.sh DIRECTORY SCENE...
# DIRECTORY is a name such as "before", under target/look, or a path.
set -eu
here=$PWD
cd "$(dirname "$0")/../../../.."
[ $# -ge 2 ] || { echo "Which scenes? For example: look.sh after map tiles. All of them are in SCENES in crates/studio/src/app.rs."; exit 2; }
target=${CARGO_TARGET_DIR:-target}
case $1 in /*) out=$1 ;; */*) out=$here/$1 ;; *) out=$target/look/$1 ;; esac
shift
mkdir -p "$out"
cargo build --quiet -p studio
app=$target/debug/Lumen-Studio
# The app keeps its settings and what was open. Each picture begins without any, so it is the same one each time.
homes=$(mktemp -d)
trap 'rm -rf "$homes"' EXIT

picture() { # NAME SCENE, and how
    local name=$1 scene=$2 game=examples/60_rpg said
    local home=$homes/$scene-$name
    mkdir "$home"
    shift 2
    case $scene in map-entit* | resources* | library* | table* | document*) game=examples/18_scenes ;; map*) game=examples/10_maps ;; esac
    case $scene in settings*) set -- "$@" --window settings ;; esac
    if said=$(HOME=$home XDG_CONFIG_HOME=$home "$app" --snap "$out/$scene-$name.png" --settle --scene "$scene" --scale 2 "$@" "$game" 2>&1); then
        echo "$out/$scene-$name.png"
    else
        echo "$scene-$name wasn't made: $said"
    fi
}

for scene in "$@"; do
    large=(--size 1200x760)
    # The settings are a window of their own, with its own size.
    case $scene in settings*) large=() ;; esac
    picture dark "$scene" --theme dark "${large[@]}" &
    picture light "$scene" --theme light "${large[@]}" &
    picture contrast "$scene" --theme dark --prefer increase-contrast "${large[@]}" &
    picture double "$scene" --theme light --text-scale 2 "${large[@]}" &
    wait
    [ ${#large[@]} = 0 ] || picture small "$scene" --theme dark --size 640x420
done
