#!/bin/sh
# Installs Lumen on macOS and Linux:
#
#   curl -fsSL https://github.com/ghost-language/lumen/raw/HEAD/install.sh | sh
#
# It downloads the latest release from GitHub, checks it against the release's
# checksums and puts `lumen` in ~/.lumen/bin. Running it again updates Lumen.
# Another version can be asked for, and another folder:
#
#   curl -fsSL … | LUMEN_VERSION=0.3.0 LUMEN_HOME=/opt/lumen sh
#
# To uninstall, delete the folder.
set -eu

releases="https://github.com/ghost-language/lumen/releases"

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
		# The latest release sends the browser on to its own page.
		page=$(fetch -o /dev/null -w '%{url_effective}' "$releases/latest") ||
			fail "could not reach $releases"
		version=${page##*/}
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

	archive="lumen_${version}_$platform.tar.gz"
	echo "Downloading Lumen $version"
	fetch -o "$folder/checksums.txt" "$releases/download/v$version/checksums.txt" ||
		fail "could not download version $version; see $releases"
	fetch -o "$folder/$archive" "$releases/download/v$version/$archive" ||
		fail "could not download $archive; see $releases"

	expected=$(awk -v name="$archive" '$2 == name { print $1 }' "$folder/checksums.txt")
	[ -n "$expected" ] || fail "the release has no checksum for $archive"
	actual=$(checksum "$folder/$archive")
	[ "$actual" = "$expected" ] || fail "$archive is damaged: its checksum is wrong"

	tar -xzf "$folder/$archive" -C "$folder" lumen || fail "could not unpack $archive"
	"$folder/lumen" -v >/dev/null || fail "Lumen $version does not run on this computer"
	mv -f "$folder/lumen" "$home/bin/lumen"
	echo "Installed Lumen $version in $home/bin"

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
