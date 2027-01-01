#!/bin/bash
# Tries what package.sh has made for this computer, as somebody who downloaded it would.
set -euo pipefail
cd "$(dirname "$0")"
folder=$(mktemp -d)
image=
leave() {
	[ -z "$image" ] || hdiutil detach -quiet "$image" || true
	rm -rf "$folder"
}
trap leave EXIT
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)

case "$(uname)" in
Darwin)
	image="$folder/image"
	mkdir "$image"
	hdiutil attach -quiet -nobrowse -readonly -mountpoint "$image" dist-archive/Lumen-Studio-"$version"-mac-*.dmg
	[ -L "$image/Applications" ]
	tar -xzf dist-archive/lumen-studio_"$version"_darwin_*.tar.gz -C "$folder"
	# Both have the same app, and its signature has to hold after it was packed.
	for it in "$image/Lumen Studio.app" "$folder/Lumen Studio.app"; do
		codesign --verify --deep --strict "$it"
		plutil -lint "$it/Contents/Info.plist"
	done
	app="$folder/Lumen Studio.app/Contents/MacOS"
	studio="$app/Lumen-Studio"
	;;
Linux)
	tar -xzf dist-archive/lumen-studio_"$version"_linux_*.tar.gz -C "$folder"
	app="$folder/lumen-studio"
	studio="$app/Lumen-Studio"
	;;
*)
	7z x "-o$folder" dist-archive/Lumen-Studio-"$version"-windows.zip >/dev/null
	app="$folder/Lumen Studio"
	studio="$app/Lumen Studio.exe"
	;;
esac

[ "$("$app/lumen" -v | tr -d '\r')" = "lumen $version" ]

# A game that is made with the `lumen` in the app, plays, and has no editor in it.
mkdir "$folder/game"
printf 'import "ghost:console";\nimport "lumen:lumen";\nfunction load() { console.log("it plays"); lumen.quit(); }\n' >"$folder/game/main.gs"
"$app/lumen" build "$folder/game" -o "$folder/made.exe"
LUMEN_HEADLESS=1 "$folder/made.exe" | grep "it plays"
[ "$(wc -c <"$folder/made.exe")" -lt "$(($(wc -c <"$studio") / 2))" ]

# On a Mac it can be an app as well, which has to be signed to start at all.
if [ "$(uname)" = Darwin ]; then
	"$app/lumen" build "$folder/game" -o "$folder/My Game.app"
	codesign --verify --deep --strict "$folder/My Game.app"
	plutil -lint "$folder/My Game.app/Contents/Info.plist"
	LUMEN_HEADLESS=1 "$folder/My Game.app/Contents/MacOS/My Game" | grep "it plays"
	# One app for both kinds of Macs, which has the game in it once.
	if [ -f players/lumen-mac ]; then
		lipo "$folder/My Game.app/Contents/MacOS/My Game" -verify_arch x86_64 arm64
	fi
fi

# The icon that somebody chooses stays when the app is closed: the app has it, and so has the Dock. That
# changes the preferences of whoever runs this, so it is only tried where nobody has any.
if [ "$(uname)" = Darwin ] && [ -n "${CI:-}" ]; then
	plugin="$folder/Lumen Studio.app/Contents/PlugIns/DockTile.docktileplugin"
	plutil -lint "$plugin/Contents/Info.plist"
	lipo "$plugin/Contents/MacOS/DockTile" -verify_arch x86_64 arm64
	clang -fno-objc-arc -Wall -framework AppKit resources/app/dock-tile/test.m -o "$folder/dock"
	keep() { osascript -l JavaScript resources/app/dock-tile/keep.js "$folder/Lumen Studio.app" "$@"; }
	"$folder/dock" "$plugin" none
	keep "$PWD/resources/app/icons/pixel.png"
	"$folder/dock" "$plugin" picture
	[ -f "$folder/Lumen Studio.app/Icon"$'\r' ]
	keep
	"$folder/dock" "$plugin" none
	[ ! -f "$folder/Lumen Studio.app/Icon"$'\r' ]
fi

# What games for other systems are made of. `games` is where those systems try them.
if [ -d players ] && [ "$(uname)" = Darwin ]; then
	mkdir -p games
	for it in windows linux; do
		"$app/lumen" build "$folder/game" --target "$it" -o "games/game-$it.exe"
	done
fi

# The window of the app, drawn into a picture instead of on a screen. The container that a release
# for Linux is built in has nothing to draw with.
if [ "$(uname)" = Linux ] && [[ "$(ldconfig -p)" != *libvulkan.so* ]]; then
	echo "the window was not drawn, as Vulkan is missing here"
else
	"$studio" --snap "$folder/window.png" --settle --size 1200x760 "$folder/game"
	[ "$(wc -c <"$folder/window.png")" -gt 10000 ]
fi

echo "the packages work"
