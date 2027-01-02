#!/bin/sh
# Installs Lumen Studio and the `lumen` command on macOS and Linux:
#
#   curl -fsSL https://github.com/ghost-language/lumen/raw/HEAD/install.sh | sh
#
# It downloads the latest release from GitHub, checks it against the release's
# checksums, and puts `lumen` in ~/.lumen/bin. The app goes in Applications on a
# Mac, and in ~/.lumen/studio on Linux, with an entry in the menu of the desktop.
# Running it again updates both. Another version can be asked for, another folder,
# and the command without the app:
#
#   curl -fsSL … | LUMEN_VERSION=1.0.0 LUMEN_HOME=/opt/lumen LUMEN_STUDIO=no sh
#
# Betas are only installed for who asks for them, with a flag or with LUMEN_PRERELEASE=yes. That
# takes the newest version of all, which is a release again once there is a newer one:
#
#   curl -fsSL https://github.com/ghost-language/lumen/raw/2.0/install.sh | sh -s -- --prerelease
#
# To uninstall, delete the folder, and the app.
#
# In a terminal it draws what it does, with nothing but `sh`, as Ghost's own does. In
# a file, a pipe or CI it writes plain lines. NO_COLOR=1 leaves out the colors.
set -eu

releases="https://github.com/ghost-language/lumen/releases"

# ---- What is drawn ----

# Whether there is a terminal that can show it.
can_draw() {
	[ -t 1 ] && [ -z "${CI:-}" ] || return 1
	case "${TERM:-dumb}" in dumb | linux) return 1 ;; esac
	# Terminals on a Mac read UTF-8, whatever the language is set to.
	case "$(uname -s)${LC_ALL:-${LC_CTYPE:-${LANG:-}}}" in
		Darwin* | *[Uu][Tt][Ff]8* | *[Uu][Tt][Ff]-8*) ;;
		*) return 1 ;;
	esac
	columns=$(stty size 2>/dev/null </dev/tty | cut -d ' ' -f 2) || columns=
	case "$columns" in '' | 0 | *[!0-9]*) columns=80 ;; esac
	[ "$columns" -ge 48 ]
}

# How many lines are drawn again and again.
height=7
cells=24
job=
drawn=false
cursor=false
keys=

set_up() {
	escape=$(printf '\033')
	tick=0 # Goes up with each picture.
	step=1 # The one that is being done, of four.
	failed=false
	shown=0 # How much of the bar is full, of 1000.
	total=0
	size=0
	rest="${escape}[0m"
	bold="${escape}[1m"
	dim="${escape}[2m"
	green="${escape}[32m"
	red="${escape}[31m"
	if [ -n "${NO_COLOR:-}" ]; then
		colors=none rest='' bold='' dim='' green='' red=''
	else
		case "${COLORTERM:-}${TERM:-}" in
			*truecolor* | *24bit* | *direct*) colors=all ;;
			*256* | *kitty* | *ghostty* | *alacritty*) colors=256 ;;
			*) colors=16 ;;
		esac
	fi
	color 1000
	accent=$paint
	pause=0.07
	sleep 0.01 2>/dev/null || pause=1
	make_sun
	make_bar

	# Keys that are pressed meanwhile would be written into the picture.
	keys=$(stty -g 2>/dev/null </dev/tty) || keys=
	[ -z "$keys" ] || stty -echo 2>/dev/null </dev/tty || true
	cursor=true
	# No cursor, and lines that are too long are cut.
	printf '\n%s' "${escape}[?25l${escape}[?7l"
}

# The color of the bar at a place from 0 to 1000, in `$paint`: from yellow to orange, as a sun that
# rises.
color() {
	case "$colors" in
		all)
			paint="${escape}[38;2;255;$((210 - 78 * $1 / 1000));$((92 - 40 * $1 / 1000))m"
			;;
		256)
			if [ "$1" -lt 250 ]; then
				paint=221
			elif [ "$1" -lt 500 ]; then
				paint=215
			elif [ "$1" -lt 750 ]; then
				paint=214
			else
				paint=208
			fi
			paint="${escape}[38;5;${paint}m"
			;;
		16) paint="${escape}[33m" ;;
		*) paint= ;;
	esac
}

# The full bar, a variable for each cell.
make_bar() {
	cell=0
	while [ "$cell" -lt "$cells" ]; do
		color $((cell * 1000 / (cells - 1)))
		eval "bar_$cell=\$paint"
		cell=$((cell + 1))
	done
}

# The sun of Lumen's logo, dot for dot. This makes a variable for each line of each pose, with two
# rows of dots in a line. While Lumen is installed its rays take turns, `a` and `b`. Then it is
# `lit`, or `out` if something went wrong.
make_sun() {
	eval "$(awk '
		/^[a-z]/ { pose = $1; rows = 0; next }
		{ dots[pose, rows++] = $1 }
		END {
			count = split("a b lit out", poses, " ")
			for (which = 1; which <= count; which++) for (line = 0; line < 7; line++) {
				upper = dots[poses[which], line * 2]
				lower = dots[poses[which], line * 2 + 1]
				text = ""
				for (at = 1; at <= 13; at++) {
					one = substr(upper, at, 1) == "#"
					two = substr(lower, at, 1) == "#"
					text = text (one && two ? "█" : one ? "▀" : two ? "▄" : " ")
				}
				printf "sun_%s_%d=\"%s\"\n", poses[which], line, text
			}
		}
	' <<-'SUN'
		a
		......#......
		......#......
		..#.......#..
		.....###.....
		....#...#....
		...#.....#...
		##.#.....#.##
		...#.....#...
		....#...#....
		.....###.....
		..#.......#..
		......#......
		......#......
		b
		.............
		.#....#....#.
		..#.......#..
		.....###.....
		....#...#....
		...#.....#...
		.#.#.....#.#.
		...#.....#...
		....#...#....
		.....###.....
		..#.......#..
		.#....#....#.
		.............
		lit
		......#......
		.#....#....#.
		..#.......#..
		.....###.....
		....#####....
		...#######...
		##.#######.##
		...#######...
		....#####....
		.....###.....
		..#.......#..
		.#....#....#.
		......#......
		out
		.............
		.............
		.............
		.....###.....
		....#...#....
		...#.....#...
		...#.....#...
		...#.....#...
		....#...#....
		.....###.....
		.............
		.............
		.............
	SUN
	)"
}

# A number of bytes as `2.8`, in megabytes.
megabytes() {
	tenths=$((($1 + 50000) / 100000))
	amount="$((tenths / 10)).$((tenths % 10))"
}

# How far the download has got, in `$bar`. It glides to where it should be.
draw_bar() {
	if [ -f "$folder/archive" ]; then
		size=$(($(wc -c <"$folder/archive")))
	fi
	if [ "$total" = 0 ] && [ -f "$folder/headers" ]; then
		# Each redirect has headers of its own, and only the last ones are about the archive.
		total=$(awk '
			/^HTTP/ { size = 0; is_ok = $2 ~ /^200/ }
			tolower($1) == "content-length:" && is_ok { size = $2 + 0 }
			END { printf "%d", size }
		' "$folder/headers")
	fi
	goal=0
	if [ "$total" -gt 0 ]; then goal=$((size * 1000 / total)); fi
	if [ "$goal" -gt 1000 ]; then goal=1000; fi
	if [ "$goal" -gt "$shown" ]; then shown=$((shown + (goal - shown + 3) / 4)); fi

	bar=
	cell=0
	while [ "$cell" -lt $((shown * cells / 1000)) ]; do
		eval "bar=\$bar\${bar_$cell}━"
		cell=$((cell + 1))
	done
	bar="$bar$rest$dim"
	while [ "$cell" -lt "$cells" ]; do
		bar="${bar}─"
		cell=$((cell + 1))
	done
	percent="  $((shown / 10))"
	bar="$bar$rest ${percent#"${percent%???}"}%"
	if [ "$total" -gt 0 ]; then
		megabytes "$total"
		bar="$bar $dim$amount MB$rest"
	fi
}

# One of the steps, in `$line`: what it is called before, during and after.
draw_step() {
	if [ "$1" -lt "$step" ]; then
		line="${green}✓$rest $4"
	elif [ "$1" -gt "$step" ]; then
		line="$dim  $2$rest"
	elif $failed; then
		line="${red}✗$rest $2"
	else
		case $((tick % 10)) in
			0) line=⠋ ;; 1) line=⠙ ;; 2) line=⠹ ;; 3) line=⠸ ;; 4) line=⠼ ;;
			5) line=⠴ ;; 6) line=⠦ ;; 7) line=⠧ ;; 8) line=⠇ ;; *) line=⠏ ;;
		esac
		line="$accent$line$rest $3"
	fi
}

# Draws everything, over what was there before.
draw() {
	light=
	if $failed; then
		pose=out light=$dim
	elif [ "$step" -gt 4 ]; then
		pose=lit
	elif [ $((tick % 12)) -lt 6 ]; then
		pose=a
	else
		pose=b
	fi
	bar=
	if [ "$step" = 2 ] && ! $failed; then draw_bar; fi

	picture="${escape}[?2026h"
	if $drawn; then picture="$picture${escape}[${height}A"; fi
	at=0
	art=
	while [ "$at" -lt "$height" ]; do
		case $at in
			0) line="$bold$what$rest $accent$version$rest" ;;
			1) line="$dim$about$rest" ;;
			2) line= ;;
			3) draw_step 1 "Find" "Finding the ${wanted}version" "$found $version for $computer" ;;
			4) draw_step 2 "Download" "$bar" "Downloaded $amount MB" ;;
			5) draw_step 3 "Check" "Checking the download" "Checked the download" ;;
			6) draw_step 4 "Install" "Installing" "Installed in $place" ;;
		esac
		eval "art=\$sun_${pose}_$at"
		if [ "$pose" = lit ]; then
			color $((at * 1000 / (height - 1)))
			light=$paint
		fi
		# A narrow terminal has no room for both.
		if [ "$columns" -ge 64 ]; then line="$light$art$rest    $line"; fi
		picture="$picture${escape}[K  $line
"
		at=$((at + 1))
	done
	printf '%s' "$picture${escape}[?2026l"
	drawn=true
	tick=$((tick + 1))
}

# A box with a line for each of what it is given, which has no colors yet: a command, `|` and what
# it does.
draw_box() {
	across=38
	edge=
	at=0
	while [ "$at" -lt "$across" ]; do
		edge="${edge}─"
		at=$((at + 1))
	done
	printf '\n  %s\n' "${accent}╭${edge}╮$rest"
	for line in "$@"; do
		printf '  %s  %s%-16s%s%s%-20s%s%s\n' "${accent}│$rest" \
			"$bold" "${line%%|*}" "$rest" "$dim" "${line#*|}" "$rest" "${accent}│$rest"
	done
	printf '  %s\n' "${accent}╰${edge}╯$rest"
}

# Gives the terminal back as it was.
put_back() {
	if $cursor; then
		cursor=false
		printf '%s' "${escape}[?7h${escape}[?25h"
		[ -z "$keys" ] || stty "$keys" 2>/dev/null </dev/tty || true
	fi
}

# ---- What is done ----

fail() {
	message=$*
	reason=
	if [ -n "${folder:-}" ] && [ -s "$folder/why" ]; then
		reason=$(sed -n 's/^curl: ([0-9]*) //p' "$folder/why" | tail -n 1)
	fi
	if $draws; then
		failed=true
		draw
		put_back
		printf '\n  %serror:%s %s\n' "$red" "$rest" "${message%%; see *}" >&2
		[ -z "$reason" ] || printf '  %s\n' "$dim$reason$rest" >&2
		# An address on a line of its own can be clicked.
		case "$message" in *"; see "*) printf '  See %s\n' "${message##*; see }" >&2 ;; esac
		echo >&2
	else
		printf 'error: %s\n' "$message" >&2
		[ -z "$reason" ] || printf '%s\n' "$reason" >&2
	fi
	exit 1
}

# Runs a command, and draws for as long as it takes. What it says goes into files.
during() {
	if ! $draws; then
		"$@" >"$folder/said" 2>"$folder/why"
		return
	fi
	"$@" >"$folder/said" 2>"$folder/why" &
	job=$!
	while kill -0 "$job" 2>/dev/null; do
		draw
		sleep "$pause"
	done
	done_job=$job
	job=
	wait "$done_job"
}

fetch() {
	# In a process of its own it takes the place of the shell, so that stopping one stops both.
	if $draws; then set -- exec curl "$@"; else set -- curl "$@"; fi
	"$@" --proto '=https' --tlsv1.2 --connect-timeout 30 --retry 3 -fsSL
}

fetch_sums() {
	during fetch -o "$folder/checksums.txt" "$releases/download/v$1/checksums.txt"
}

# The versions in the feed of releases, which was just fetched, from the newest on. GitHub lists them as
# they were made, and a small release can come after the beta of a large one.
versions() {
	sed -n 's|.*href="[^"]*/releases/tag/v\([^"]*\)".*|\1|p' "$folder/said" | awk '
		{
			# A beta comes before its release.
			count = split($0, part, /[.-]/)
			stage = count > 3 ? part[4] : "~"
			printf "%05d%05d%05d%-9s%05d %s\n", part[1], part[2], part[3], stage, part[5], $0
		}
	' | LC_ALL=C sort -r | sed 's/.* //'
}

# A release is there for some minutes before its downloads are, and the checksums are the last of
# them. Until then the one before it is installed, and `$coming` is the one that isn't ready.
find_ready() {
	fetch_sums "$version" && return
	grep -q 'error: 404' "$folder/why" || return
	during fetch "$releases.atom" || return
	older=$(versions | awk -v newest="$version" -v betas="$betas" '
		found && (betas == "yes" || !/-/) { print }
		$0 == newest { found = 1 }
	' | head -n 3)
	for one in $older; do
		if fetch_sums "$one"; then
			coming=$version version=$one
			return
		fi
	done
	return 1
}

clean_up() {
	# A command that runs beside a script doesn't hear Ctrl-C.
	[ -z "$job" ] || kill "$job" 2>/dev/null || true
	put_back
	[ -z "${folder:-}" ] || rm -rf "$folder"
}

# What this computer is called in the names of the archives, in `$platform`, and by people, in
# `$computer`.
find_platform() {
	system=$(uname -s)
	machine=$(uname -m)
	case "$system" in
		Darwin)
			system=darwin computer=macOS
			# A shell for Intel can be running on Apple silicon.
			if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
				machine=arm64
			fi
			;;
		Linux) system=linux computer=Linux ;;
		*) fail "there is no installer for $system; download Lumen from $releases" ;;
	esac
	case "$machine" in
		x86_64 | amd64) machine=amd64 kind=x86-64 ;;
		arm64 | aarch64) machine=arm64 kind=ARM64 ;;
		*) fail "there is no build of Lumen for $machine" ;;
	esac
	platform="${system}_$machine"
	computer="$computer on $kind"
}

checksum() {
	if command -v sha256sum >/dev/null; then
		sha256sum "$1"
	else
		shasum -a 256 "$1"
	fi | cut -d ' ' -f 1
}

# Puts the app in `$app`, where the system looks for apps, in place of the one that is there.
place_app() {
	mkdir -p "$(dirname "$app")" && rm -rf "$app" || return 1
	if [ "$system" = darwin ]; then
		mv "$folder/Lumen Studio.app" "$app"
		return
	fi
	menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
	mv "$folder/lumen-studio" "$app" &&
		ln -sf "$app/Lumen-Studio" "$home/bin/lumen-studio" &&
		mkdir -p "$menu" || return 1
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
}

# Puts everything that was unpacked where it goes. It runs beside what is drawn, so each part says
# itself whether the next one may follow.
place_all() {
	cp "$folder/$inside" "$folder/command" &&
		mv -f "$folder/command" "$home/bin/lumen" &&
		rm -rf "$home/players" || return 1
	# What games for other systems are made of, where `lumen` looks for it.
	players="$(dirname "$folder/$inside")/../Resources/players"
	if [ -d "$players" ]; then cp -R "$players" "$home/players" || return 1; fi
	if [ -n "$app" ]; then place_app; fi
}

# A folder as people write it, in `$short`.
shorten() {
	short=$1
	# shellcheck disable=SC2088 # This is only for people.
	case "$short" in "${HOME:-/}"/*) short="~/${short#"$HOME"/}" ;; esac
}

# Everything is in a function, so that nothing runs if only part of this file
# arrives.
main() {
	draws=false
	betas=${LUMEN_PRERELEASE:-no}
	for option in "$@"; do
		case "$option" in
			--prerelease) betas=yes ;;
			*) fail "there is no option \`$option\`; there is \`--prerelease\`, which installs betas too" ;;
		esac
	done
	command -v curl >/dev/null || fail "curl is needed to download Lumen"
	command -v tar >/dev/null || fail "tar is needed to unpack Lumen"
	command -v sha256sum >/dev/null || command -v shasum >/dev/null ||
		fail "sha256sum or shasum is needed to check the download"
	home=${LUMEN_HOME:-${HOME:?}/.lumen}
	find_platform

	# The app has the command in it.
	app=
	if [ "${LUMEN_STUDIO:-yes}" = no ]; then
		what=Lumen package=lumen inside=lumen
		about="A 2D game engine for Ghost"
		shorten "$home/bin"
	else
		what="Lumen Studio" package=lumen-studio
		about="Make 2D games with Ghost"
		if [ "$system" = darwin ]; then
			# Whoever may not write there has a folder of their own for apps.
			apps=${LUMEN_APPS:-/Applications}
			[ -n "${LUMEN_APPS:-}" ] || [ -w "$apps" ] || apps="$HOME/Applications"
			app="$apps/Lumen Studio.app"
			inside="Lumen Studio.app/Contents/MacOS/lumen"
			shorten "$apps"
		else
			app="$home/studio"
			inside=lumen-studio/lumen
			shorten "$app"
		fi
	fi
	place=$short

	version=${LUMEN_VERSION:-}
	version=${version#v}
	wanted=
	found=Using
	amount=
	coming=
	if [ -z "$version" ]; then wanted="latest " found=Found; fi
	mkdir -p "$home/bin"
	# Next to where it goes, so that moving it there happens all at once.
	folder=$(mktemp -d "$home/.install.XXXXXX")
	trap clean_up EXIT
	trap 'exit 129' HUP
	trap 'exit 130' INT
	trap 'exit 143' TERM
	if can_draw; then
		draws=true
		set_up
	fi

	if [ -z "$version" ] && [ "$betas" = yes ]; then
		during fetch "$releases.atom" || fail "could not reach $releases"
		version=$(versions | head -n 1)
		[ -n "$version" ] || fail "there is no release yet; see $releases"
	elif [ -z "$version" ]; then
		# The latest release sends the browser on to its own page, which has the version in its
		# address.
		during fetch -o /dev/null -w '%{url_effective}' "$releases/latest" ||
			fail "could not reach $releases"
		page=$(cat "$folder/said")
		case "$page" in
			*/tag/*) ;;
			*)
				# There has only been a beta so far.
				during fetch "$releases.atom" || fail "could not reach $releases"
				page=$(sed -n 's|.*href="[^"]*\(/releases/tag/[^"]*\)".*|\1|p' "$folder/said" | head -n 1)
				[ -n "$page" ] || fail "there is no release yet; see $releases"
				;;
		esac
		version=${page##*/}
		version=${version#v}
	fi
	case "$version" in
		[0-9]*.[0-9]*) ;;
		*)
			unknown=$version version=
			fail "\`$unknown\` is not a version of Lumen"
			;;
	esac

	if [ -n "$wanted" ]; then
		find_ready || fail "could not download version $version; see $releases"
	fi

	step=2
	archive="${package}_${version}_$platform.tar.gz"
	$draws || echo "Downloading $what $version"
	if [ -z "$wanted" ]; then
		fetch_sums "$version" || fail "could not download version $version; see $releases"
	fi
	# Every package of a release is in there, and some have none for this system.
	expected=$(awk -v name="$archive" '$2 == name { print $1 }' "$folder/checksums.txt")
	[ -n "$expected" ] || fail "there is no package of $what $version for $computer; see $releases"
	during fetch -D "$folder/headers" -o "$folder/archive" "$releases/download/v$version/$archive" ||
		fail "could not download $archive; see $releases"
	if $draws; then
		# The bar gets to its end, however fast that was.
		size=$(($(wc -c <"$folder/archive")))
		total=$size
		while [ "$shown" -lt 1000 ]; do
			draw
			sleep "$pause"
		done
		megabytes "$size"
	fi

	step=3
	during checksum "$folder/archive" || fail "could not check $archive"
	[ "$(cat "$folder/said")" = "$expected" ] || fail "$archive is damaged: its checksum is wrong"

	step=4
	during tar -xzf "$folder/archive" -C "$folder" || fail "could not unpack $archive"
	during "$folder/$inside" -v || fail "Lumen $version does not run on this computer"
	during place_all || fail "could not put $what in $place"
	step=5

	margin=
	if $draws; then
		draw
		put_back
		margin="  "
	else
		if [ -n "$app" ]; then echo "Installed Lumen Studio $version in $app"; fi
		echo "Installed \`lumen\` $version in $home/bin"
		accent='' rest=''
	fi

	if [ -n "$coming" ]; then
		printf '\n%sLumen %s is on its way. Run this again in a few minutes to get it.\n' "$margin" "$coming"
	fi

	first=$(command -v lumen || true)
	if [ -z "$first" ]; then
		printf '\n%sTo use lumen, add this line to the profile of your shell:\n\n' "$margin"
		# shellcheck disable=SC2016 # `$PATH` is for the profile to fill in.
		printf '    %sexport PATH="%s:$PATH"%s\n' "$accent" "$home/bin" "$rest"
	elif [ "$first" != "$home/bin/lumen" ]; then
		printf '\n%sAnother one comes first in your PATH: %s\n' "$margin" "$first"
		echo "${margin}Remove it, or put $home/bin in front."
	fi
	if $draws; then
		if [ -z "$app" ]; then
			draw_box "lumen mygame|run a game" "lumen build|build one to share" "lumen --help|see the rest"
		elif [ "$system" = darwin ]; then
			draw_box "Lumen Studio|open the editor" "lumen mygame|run a game" "lumen --help|see the rest"
		else
			draw_box "lumen-studio|open the editor" "lumen mygame|run a game" "lumen --help|see the rest"
		fi
		echo
	fi
}

main "$@"
