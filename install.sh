#!/bin/sh
# Installs Lumen Studio and the `lumen` command on macOS and Linux:
#
#   curl -fsSL https://github.com/ghost-language/studio/raw/HEAD/install.sh | sh
#
# It downloads the latest release from GitHub, checks it against the release's
# checksums, and puts `lumen` in ~/.lumen/bin. The app goes in Applications on a
# Mac, and in ~/.lumen/studio on Linux, with an entry in the menu of the desktop.
# Running it again updates both. Another version can be asked for, another folder,
# and the command without the app:
#
#   curl -fsSL … | LUMEN_VERSION=1.0.0-beta.2 LUMEN_HOME=/opt/lumen LUMEN_STUDIO=no sh
#
# To uninstall, delete the folder, and the app.
set -eu

releases="https://github.com/ghost-language/studio/releases"

fail() {
	printf 'error: %s\n' "$*" >&2
	exit 1
}

fetch() {
	curl --proto '=https' --tlsv1.2 --connect-timeout 30 --retry 3 -fsSL "$@"
}

# What this computer is called in the names of the archives.
platform() {
	system=$(uname -s)
	machine=$(uname -m)
	case "$system" in
		Darwin)
			system=darwin
			# A shell for Intel can be running on Apple silicon.
			if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
				machine=arm64
			fi
			;;
		Linux) system=linux ;;
		*) fail "there is no installer for $system; download Lumen from $releases" ;;
	esac
	case "$machine" in
		x86_64 | amd64) machine=amd64 ;;
		arm64 | aarch64) machine=arm64 ;;
		*) fail "there is no build of Lumen for $machine" ;;
	esac
	printf '%s_%s\n' "$system" "$machine"
}

checksum() {
	if command -v sha256sum >/dev/null; then
		sha256sum "$1"
	else
		shasum -a 256 "$1"
	fi | cut -d ' ' -f 1
}

# The latest release, or if there has only been a beta so far, that.
latest() {
	# GitHub sends the browser on to its own page, which has the version in its address.
	page=$(fetch -o /dev/null -w '%{url_effective}' "$releases/latest") ||
		fail "could not reach $releases"
	case "$page" in
		*/tag/*) ;;
		*)
			feed=$(fetch "$releases.atom") || fail "could not reach $releases"
			page=$(printf '%s\n' "$feed" | sed -n 's|.*href="[^"]*\(/releases/tag/[^"]*\)".*|\1|p' | head -n 1)
			[ -n "$page" ] || fail "there is no release yet; see $releases"
			;;
	esac
	printf '%s\n' "${page##*/}"
}

# Puts the app where the system looks for apps, in place of the one that is there.
place_app() {
	if [ "$1" = darwin ]; then
		# Whoever may not write there has a folder of their own for apps.
		apps=${LUMEN_APPS:-/Applications}
		[ -n "${LUMEN_APPS:-}" ] || [ -w "$apps" ] || apps="$HOME/Applications"
		mkdir -p "$apps"
		app="$apps/Lumen Studio.app"
		rm -rf "$app"
		mv "$folder/Lumen Studio.app" "$app"
	else
		app="$home/studio"
		rm -rf "$app"
		mv "$folder/lumen-studio" "$app"
		ln -sf "$app/Lumen-Studio" "$home/bin/lumen-studio"
		menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
		mkdir -p "$menu"
		cat >"$menu/lumen-studio.desktop" <<-END
			[Desktop Entry]
			Type=Application
			Name=Lumen Studio
			Comment=Make games with Lumen
			Exec="$app/Lumen-Studio"
			Icon=$app/lumen-studio.png
			Categories=Development;IDE;
			Terminal=false
		END
	fi
}

# Everything is in a function, so that nothing runs if only part of this file
# arrives.
main() {
	command -v curl >/dev/null || fail "curl is needed to download Lumen"
	command -v tar >/dev/null || fail "tar is needed to unpack Lumen"
	command -v sha256sum >/dev/null || command -v shasum >/dev/null ||
		fail "sha256sum or shasum is needed to check the download"
	home=${LUMEN_HOME:-${HOME:?}/.lumen}
	platform=$(platform)

	version=${LUMEN_VERSION:-}
	if [ -z "$version" ]; then
		version=$(latest)
	fi
	version=${version#v}
	case "$version" in
		[0-9]*.[0-9]*) ;;
		*) fail "\`$version\` is not a version of Lumen" ;;
	esac

	mkdir -p "$home/bin"
	# Next to where it goes, so that moving it there happens all at once.
	folder=$(mktemp -d "$home/.install.XXXXXX")
	trap 'rm -rf "$folder"' EXIT
	trap 'exit 130' INT
	trap 'exit 143' TERM

	# The app has the command in it.
	if [ "${LUMEN_STUDIO:-yes}" = no ]; then
		what="Lumen"
		archive="lumen_${version}_$platform.tar.gz"
		inside=lumen
	else
		what="Lumen Studio"
		archive="lumen-studio_${version}_$platform.tar.gz"
		inside=lumen-studio/lumen
		[ "${platform%_*}" = linux ] || inside="Lumen Studio.app/Contents/MacOS/lumen"
	fi
	echo "Downloading $what $version"
	fetch -o "$folder/checksums.txt" "$releases/download/v$version/checksums.txt" ||
		fail "could not download version $version; see $releases"
	# Every package of a release is in there, and some have none for this system.
	expected=$(awk -v name="$archive" '$2 == name { print $1 }' "$folder/checksums.txt")
	[ -n "$expected" ] || fail "there is no package of $what $version for this system ($platform); see $releases"
	fetch -o "$folder/$archive" "$releases/download/v$version/$archive" ||
		fail "could not download $archive; see $releases"

	actual=$(checksum "$folder/$archive")
	[ "$actual" = "$expected" ] || fail "$archive is damaged: its checksum is wrong"

	tar -xzf "$folder/$archive" -C "$folder" || fail "could not unpack $archive"
	"$folder/$inside" -v >/dev/null || fail "Lumen $version does not run on this computer"
	cp "$folder/$inside" "$folder/command"
	mv -f "$folder/command" "$home/bin/lumen"
	# What games for other systems are made of, where `lumen` looks for it.
	players="$(dirname "$folder/$inside")/../Resources/players"
	rm -rf "$home/players"
	[ ! -d "$players" ] || cp -R "$players" "$home/players"
	if [ "$what" = Lumen ]; then
		echo "Installed \`lumen\` $version in $home/bin"
	else
		place_app "${platform%_*}"
		echo "Installed Lumen Studio $version in $app"
		echo "Installed \`lumen\` in $home/bin"
	fi

	found=$(command -v lumen || true)
	if [ -z "$found" ]; then
		printf '\nTo use it, add this line to the profile of your shell:\n\n'
		# shellcheck disable=SC2016 # `$PATH` is for the profile to fill in.
		printf '    export PATH="%s:$PATH"\n' "$home/bin"
	elif [ "$found" != "$home/bin/lumen" ]; then
		printf '\nAnother one comes first in your PATH: %s\n' "$found"
		echo "Remove it, or put $home/bin in front."
	fi
}

main
