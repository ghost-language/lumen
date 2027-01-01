#!/bin/bash
# Makes what somebody downloads to have Lumen Studio, of what was built for this computer:
#
#   cargo build --release -p lumen
#   cargo build --release -p studio
#   ./package.sh linux_amd64
#
# What it makes goes in `dist-archive`: a file to open for whoever downloads it with a browser, and
# where there is an installer, an archive for `install.sh`.
# The app has the small `lumen` beside it, which is what a game that is given to others is made
# of. So no game carries the editor. The ones for other systems come from the folder `players`, if
# there is one: `lumen-windows.exe` and `lumen-linux`, and for a Mac `lumen-mac`, which has the
# programs for both kinds of Macs in it and takes the place of the `lumen` built here.
set -euo pipefail
cd "$(dirname "$0")"

# Or a Mac adds files of its own to an archive.
export COPYFILE_DISABLE=1
platform=${1:?"say what this computer is called, such as linux_amd64"}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
archive="dist-archive/lumen-studio_${version}_$platform.tar.gz"
built=${CARGO_TARGET_DIR:-target}/release
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist-archive

# The fonts and icons in the app ask for their licences to be there too.
notices() {
	cat resources/*/LICENSE.txt resources/*/*-LICENSE.txt crates/lumen/resources/*-LICENSE.txt
}

# What a Mac wants to know of an app. The names are the ones that the program has in it already.
information() {
	# It is a number there, so a beta has the one of the version it is for.
	local number=${version%%-*}
	sed '/<\/dict>/,$d' resources/app/Info.plist
	while read -r key value; do
		printf '  <key>%s</key>\n  <string>%s</string>\n' "$key" "$value"
	done <<-END
		CFBundleExecutable Lumen-Studio
		CFBundleIconFile lumen
		CFBundleIdentifier org.ghostlang.lumen-studio
		CFBundleInfoDictionaryVersion 6.0
		CFBundlePackageType APPL
		CFBundleShortVersionString $number
		CFBundleVersion $number
		LSApplicationCategoryType public.app-category.developer-tools
		LSMinimumSystemVersion 13.0
		NSDockTilePlugIn DockTile.docktileplugin
	END
	documents
	printf '  <key>NSHighResolutionCapable</key>\n  <true/>\n'
	printf '  <key>NSSupportsAutomaticGraphicsSwitching</key>\n  <true/>\n</dict>\n</plist>\n'
}

# The Lumens for Windows and Linux, which games for those are made of.
other_players() {
	local it
	for it in lumen-windows.exe lumen-linux; do
		[ -f "players/$it" ] || continue
		mkdir -p "$1"
		cp "players/$it" "$1"
		chmod +x "$1/$it"
	done
}

# What a double-click on a `.lumen` file opens, and what such a file is.
documents() {
	cat <<-END
		  <key>CFBundleDocumentTypes</key>
		  <array>
		    <dict>
		      <key>CFBundleTypeName</key>
		      <string>Lumen Package</string>
		      <key>CFBundleTypeRole</key>
		      <string>Editor</string>
		      <key>LSHandlerRank</key>
		      <string>Owner</string>
		      <key>LSItemContentTypes</key>
		      <array>
		        <string>org.ghostlang.lumen-package</string>
		      </array>
		    </dict>
		  </array>
		  <key>UTExportedTypeDeclarations</key>
		  <array>
		    <dict>
		      <key>UTTypeIdentifier</key>
		      <string>org.ghostlang.lumen-package</string>
		      <key>UTTypeDescription</key>
		      <string>Lumen Package</string>
		      <key>UTTypeConformsTo</key>
		      <array>
		        <string>public.data</string>
		        <string>public.archive</string>
		      </array>
		      <key>UTTypeTagSpecification</key>
		      <dict>
		        <key>public.filename-extension</key>
		        <array>
		          <string>lumen</string>
		        </array>
		      </dict>
		    </dict>
		  </array>
	END
}

# What shows a chosen icon in the Dock while the app isn't running. It is for both kinds of Macs.
dock_tile() {
	local inside="$1/DockTile.docktileplugin/Contents"
	mkdir -p "$inside/MacOS"
	clang -bundle -fno-objc-arc -O2 -Wall -Werror -arch arm64 -arch x86_64 -mmacosx-version-min=13.0 \
		-framework AppKit resources/app/dock-tile/DockTile.m -o "$inside/MacOS/DockTile"
	cat >"$inside/Info.plist" <<-END
		<?xml version="1.0" encoding="UTF-8"?>
		<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
		<plist version="1.0">
		<dict>
		  <key>CFBundleExecutable</key>
		  <string>DockTile</string>
		  <key>CFBundleIdentifier</key>
		  <string>org.ghostlang.lumen-studio.dock-tile</string>
		  <key>CFBundleInfoDictionaryVersion</key>
		  <string>6.0</string>
		  <key>CFBundleName</key>
		  <string>Lumen Studio</string>
		  <key>CFBundlePackageType</key>
		  <string>BNDL</string>
		  <key>CFBundleShortVersionString</key>
		  <string>${version%%-*}</string>
		  <key>CFBundleVersion</key>
		  <string>${version%%-*}</string>
		  <key>NSPrincipalClass</key>
		  <string>LumenDockTile</string>
		</dict>
		</plist>
	END
}

mac_app() {
	local inside="$1/Contents"
	mkdir -p "$inside/MacOS" "$inside/Resources"
	cp "$built/Lumen-Studio" "$built/lumen" "$inside/MacOS"
	[ ! -f players/lumen-mac ] || cp players/lumen-mac "$inside/MacOS/lumen"
	other_players "$inside/Resources/players"
	cp resources/app/lumen.icns LICENSE "$inside/Resources"
	notices >"$inside/Resources/NOTICES.txt"
	information >"$inside/Info.plist"
	# Only a Mac can compile it.
	[ "$(uname)" != Darwin ] || dock_tile "$inside/PlugIns"
	printf 'APPL????' >"$inside/PkgInfo"
}

# Without an identity of an Apple developer, an app is signed as one that nobody vouches for. A
# Mac runs it, once whoever downloaded it has allowed that in its settings.
sign() {
	local identity=${APPLE_SIGN_IDENTITY:--} options=()
	[ "$identity" = - ] || options=(--options runtime --timestamp)
	# What is inside comes first, as the signature of the app is also one for that.
	for it in "$1/Contents/MacOS/lumen" "$1/Contents/PlugIns/DockTile.docktileplugin" "$1"; do
		codesign --force ${options[@]+"${options[@]}"} --sign "$identity" "$it"
	done
	codesign --verify --deep --strict "$1"
}

# macOS looks through a new app for malware, and for as long as it does, `hdiutil` may fail with
# "Resource busy". So it gets a few tries, and says what went wrong in each.
disk_image() {
	local try
	for try in 1 2 3 4 5; do
		! hdiutil create -ov -volname "Lumen Studio" -srcfolder "$stage" -format UDZO "$1" || return 0
		echo "can't make the disk image, in try $try of 5" >&2
		[ "$try" = 5 ] || sleep "$((try * 5))"
	done
	return 1
}

case "$platform" in
darwin_*)
	mac_app "$stage/Lumen Studio.app"
	# Elsewhere it can be put together, but only to look at.
	[ "$(uname)" != Darwin ] || sign "$stage/Lumen Studio.app"
	tar -czf "$archive" -C "$stage" "Lumen Studio.app"
	if [ "$(uname)" = Darwin ]; then
		case "$platform" in
		*_arm64) image="dist-archive/Lumen-Studio-$version-mac-apple-silicon.dmg" ;;
		*) image="dist-archive/Lumen-Studio-$version-mac-intel.dmg" ;;
		esac
		# To be dragged onto, in the window that opens.
		ln -s /Applications "$stage/Applications"
		disk_image "$image"
	fi
	;;
windows_*)
	mkdir "$stage/Lumen Studio"
	cp "$built/Lumen-Studio.exe" "$stage/Lumen Studio/Lumen Studio.exe"
	cp "$built/lumen.exe" LICENSE "$stage/Lumen Studio"
	notices >"$stage/Lumen Studio/NOTICES.txt"
	(cd "$stage" && 7z a -tzip archive.zip "Lumen Studio" >/dev/null)
	mv "$stage/archive.zip" "dist-archive/Lumen-Studio-$version-windows.zip"
	;;
linux_*)
	mkdir "$stage/lumen-studio"
	cp "$built/Lumen-Studio" "$built/lumen" LICENSE "$stage/lumen-studio"
	cp resources/app/window.png "$stage/lumen-studio/lumen-studio.png"
	notices >"$stage/lumen-studio/NOTICES.txt"
	tar -czf "$archive" -C "$stage" lumen-studio
	;;
*)
	echo "a platform begins with darwin_, windows_ or linux_, and not as \`$platform\` does" >&2
	exit 1
	;;
esac
ls -l dist-archive
