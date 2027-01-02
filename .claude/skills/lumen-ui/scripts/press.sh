#!/usr/bin/env bash
# Uses a scene and takes a picture of what came of it: press.sh DIRECTORY/NAME.png SCENE STEP...
# A step is press:KEY, menu:KEY (the other button), point:KEY, type:WORDS or key:NAME, such as key:Tab, key:Space or key:shift+cmd+g.
# KEY is what the element has as `.key()`: press.sh SCENE lists them. A last point: shows the tooltip. Beside the picture is a .json
# with all elements. THEME=light is the other theme, and SETTINGS='code-tab-size 8' is what is in
# the app's file of settings, as `Settings::text` writes it.
set -eu
[ $# = 1 ] || [ $# -ge 3 ] || { sed -n 2,6p "$0" | cut -c3-; exit 2; }
here=$PWD root=$(cd "$(dirname "$0")/../../../.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
is_list=
[ $# = 1 ] && is_list=yes && set -- "keys-of-$1.png" "$1"
case $1 in /*) out=$1 ;; */*) out=$here/$1 ;; *) out=$target/look/$1 ;; esac
scene=$2
shift 2
mkdir -p "$(dirname "$out")"
words() { sed 's/\\/\\\\/g; s/"/\\"/g' <<<"$1"; }

# The steps have as much time between them as a person needs, and what moves is over at the end.
at=4 steps=
step() { steps+="{\"t\":$((at / 10)).$((at % 10)),$1},"; at=$((at + 4)); }
for it in "$@"; do
    what=${it%%:*} to=$(words "${it#*:}")
    case $what in
        press) step "\"type\":\"tap\",\"key\":\"$to\"" ;;
        menu) step "\"type\":\"secondary-click\",\"key\":\"$to\"" ;;
        point) step "\"type\":\"move\",\"key\":\"$to\"" ;;
        # Each letter takes a moment.
        type) step "\"type\":\"type\",\"text\":\"$to\"" && at=$((at + ${#to} / 2)) ;;
        key)
            held=
            [[ $to != Space ]] || { step '"type":"type","text":" "' && continue; }
            while [[ $to == ?*+?* ]]; do held+=",\"${to%%+*}\":true"; to=${to#*+}; done
            step "\"type\":\"key\",\"name\":\"$to\"$held"
            ;;
        *) echo "There is no step \"$what\". There are press, menu, point, type and key."; exit 2 ;;
    esac
done
at=$((at + 12))
step '"type":"mark","name":"end"'
script=$(mktemp) home=$(mktemp -d)
trap 'rm -rf "$script" "$home"' EXIT
echo "[${steps%,}]" >"$script"

cd "$root"
cargo build --quiet -p studio
game=examples/60_rpg how=(--size 1200x760)
case $scene in map-entit* | resources* | library* | table* | document*) game=examples/18_scenes ;; map*) game=examples/10_maps ;; settings*) how=(--window settings) ;; esac
# The app keeps its settings, and those of whoever runs this stay as they are.
export HOME=$home XDG_CONFIG_HOME=$home
[ -z "${SETTINGS:-}" ] || { mkdir "$home/Lumen Studio" && echo "$SETTINGS" >"$home/Lumen Studio/settings"; }
said=$("$target/debug/Lumen-Studio" --snap "$out" --at mark:end --script "$script" --theme "${THEME:-dark}" --scale 2 \
    --scene "$scene" --tree "${out%.png}.json" "${how[@]}" "$game" 2>&1) || { grep -v "^rune: " <<<"$said"; exit 1; }
if [ -n "$is_list" ]; then
    # What can be reached with the keys, and how VoiceOver calls it.
    awk -F'": "?' '/^    \{/ { key = label = ""; can = 0 }
        /^      "focusable": true/ { can = 1 }
        /^      "key"/ { key = $2 } /^      "label"/ { label = $2 }
        /^    \}/ && can && key { gsub(/",?$/, "", key); gsub(/",?$/, "", label); print key "\t" label }' "${out%.png}.json" | awk '!seen[$0]++'
else
    echo "$out"
fi
