#!/bin/sh
# Tests install.sh without a network, by standing in for `curl`, `uname` and
# `sysctl`.
set -eu
cd "$(dirname "$0")"
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT
mkdir "$folder/fake" "$folder/files" "$folder/made"

# A release for every platform, with the app and without. Its program says which one it is for.
for name in linux_amd64 linux_arm64 darwin_amd64 darwin_arm64; do
	printf '#!/bin/sh\necho "%s"\n' "$name" >"$folder/made/lumen"
	chmod +x "$folder/made/lumen"
	tar -czf "$folder/files/lumen_1.2.3_$name.tar.gz" -C "$folder/made" lumen
	app="lumen-studio"
	inside="$app"
	case "$name" in darwin_*) app="Lumen Studio.app" inside="$app/Contents/MacOS" ;; esac
	mkdir -p "$folder/made/$inside"
	cp "$folder/made/lumen" "$folder/made/$inside/lumen"
	cp "$folder/made/lumen" "$folder/made/$inside/Lumen-Studio"
	tar -czf "$folder/files/lumen-studio_1.2.3_$name.tar.gz" -C "$folder/made" "$app"
	rm -r "${folder:?}/made/$app"
done
sums() {
	(cd "$folder/files" && if command -v sha256sum >/dev/null; then sha256sum ./*.gz; else shasum -a 256 ./*.gz; fi) |
		sed 's|\./||' >"$folder/files/checksums.txt"
}
sums

cat >"$folder/fake/curl" <<'FAKE'
#!/bin/sh
while [ $# -gt 0 ]; do
	case "$1" in
		-o) to=$2; shift ;;
		https://*) url=$1 ;;
	esac
	shift
done
case "$url" in
	*/releases/latest) printf 'https://github.com/ghost-language/lumen/releases%s' "${LATEST-/tag/v1.2.3}" ;;
	*/releases.atom) printf '%b' "${FEED:-}" ;;
	*/download/v1.2.3/*) cp "$FILES/${url##*/}" "$to" 2>/dev/null || exit 22 ;;
	*) echo "curl: (22) The requested URL returned error: ${ERROR:-404}" >&2; exit 22 ;;
esac
FAKE
cat >"$folder/fake/uname" <<'FAKE'
#!/bin/sh
case "$1" in -s) echo "$SYSTEM" ;; -m) echo "$MACHINE" ;; esac
FAKE
cat >"$folder/fake/sysctl" <<'FAKE'
#!/bin/sh
echo "${TRANSLATED:-0}"
FAKE
chmod +x "$folder"/fake/*

# Runs the installer as it is used, from its standard input. What it says goes
# in `$said`, and its status in `$status`.
number=0
flag=
install() {
	number=$((number + 1))
	home="$folder/home $number"
	status=0
	said=$(env -u XDG_DATA_HOME FILES="$folder/files" PATH="$folder/fake:$PATH" HOME="$home" SYSTEM=Linux MACHINE=x86_64 \
		LUMEN_APPS="$home/Apps" LUMEN_STUDIO=no "$@" \
		sh -s -- ${flag:+"$flag"} <install.sh 2>&1) || status=$?
}
wrong() {
	printf 'FAILED %s\nstatus %s\n%s\n' "$1" "$status" "$said" >&2
	exit 1
}
installs() {
	what=$1
	shift
	install "$@"
	[ "$status" = 0 ] || wrong "$what"
	[ "$("$home/.lumen/bin/lumen")" = "$what" ] || wrong "$what"
	[ "$(ls -A "$home/.lumen")" = bin ] || wrong "$what leaves something behind"
}
refuses() {
	why=$1
	shift
	install "$@"
	case "$said" in *"error: "*"$why"*) ;; *) wrong "$why" ;; esac
	[ "$status" = 1 ] || wrong "$why"
	[ ! -e "$home/.lumen/bin/lumen" ] || wrong "$why, but installed it"
	set -- "$home"/.lumen/.install.*
	[ ! -e "$1" ] || wrong "$why leaves something behind"
}

installs linux_amd64
installs linux_arm64 MACHINE=aarch64
installs darwin_amd64 SYSTEM=Darwin
installs darwin_arm64 SYSTEM=Darwin MACHINE=arm64
installs darwin_arm64 SYSTEM=Darwin TRANSLATED=1
installs linux_amd64 LUMEN_VERSION=v1.2.3
installs linux_amd64 LUMEN_VERSION=1.2.3

install LUMEN_HOME="$folder/else where"
[ "$("$folder/else where/bin/lumen")" = linux_amd64 ] || wrong "another folder"

# With the app, twice, as the second time replaces it.
installs_app() {
	what=$1
	app=$2
	shift 2
	install LUMEN_STUDIO=yes "$@"
	[ "$status" = 0 ] || wrong "the app for $what"
	[ "$("$home/.lumen/bin/lumen")" = "$what" ] || wrong "the command of $what"
	[ "$("$home/$app/Lumen-Studio")" = "$what" ] || wrong "the app for $what"
	set -- "$home"/.lumen/.install.*
	[ ! -e "$1" ] || wrong "the app for $what leaves something behind"
}
installs_app linux_amd64 .lumen/studio
[ "$("$home/.lumen/bin/lumen-studio")" = linux_amd64 ] || wrong "the command of the app"
grep -q "^Exec=\"$home/.lumen/studio/Lumen-Studio\"$" "$home/.local/share/applications/lumen-studio.desktop" ||
	wrong "the menu of the desktop"
touch "$home/.lumen/studio/old"
install LUMEN_STUDIO=yes HOME="$home"
[ "$status" = 0 ] && [ ! -e "$folder/home $((number - 1))/.lumen/studio/old" ] || wrong "an update"
installs_app darwin_arm64 "Apps/Lumen Studio.app/Contents/MacOS" SYSTEM=Darwin MACHINE=arm64
installs_app darwin_amd64 "Apps/Lumen Studio.app/Contents/MacOS" SYSTEM=Darwin

# Until there is a latest release, the newest beta is taken.
feed='<link rel="self" href="https://github.com/ghost-language/lumen/releases.atom"/>\n'
one='<link rel="alternate" type="text/html" href="https://github.com/ghost-language/lumen/releases/tag/v%s"/>\n'
# shellcheck disable=SC2059 # `$one` is a format.
installs linux_amd64 LATEST= FEED="$feed$(printf "$one$one" 1.2.3 1.0.0-beta.1)"
refuses "no release yet" LATEST= FEED="$feed"

# The downloads of a release come some minutes after it. Until then it is the one before, but not a beta.
# shellcheck disable=SC2059 # `$one` is a format.
feed="$feed$(printf "$one$one$one$one" 1.4.0-beta.1 1.3.0 1.3.0-beta.1 1.2.3)"
installs linux_amd64 LATEST=/tag/v1.3.0 FEED="$feed"
case "$said" in *"Installed \`lumen\` 1.2.3"*"Lumen 1.3.0 is on its way"*) ;; *) wrong "saying what is on its way" ;; esac
refuses "could not download version 1.3.0" LATEST=/tag/v1.3.0
refuses "could not download version 1.3.0" LATEST=/tag/v1.3.0 FEED="$feed" ERROR=503
refuses "could not download version 1.3.0" LUMEN_VERSION=1.3.0 FEED="$feed"
installs linux_amd64
case "$said" in *"on its way"*) wrong "nothing is on its way" ;; esac

# Betas are only for who asks for them. Then it is the newest version, whenever that was made.
# shellcheck disable=SC2059 # `$one` is a format.
betas="$(printf "$one$one$one$one" 1.2.2 1.2.3 1.2.3-beta.10 1.2.3-beta.2)"
installs linux_amd64 LUMEN_PRERELEASE=yes FEED="$betas"
flag=--prerelease
installs linux_amd64 LATEST=/tag/v1.0.0 FEED="$betas"
# shellcheck disable=SC2059 # `$one` is a format.
beta="$(printf "$one$one$one" 1.1.9 2.0.0-beta.9 2.0.0-beta.10)"
refuses "could not download version 2.0.0-beta.10" FEED="$beta"
# One that has no downloads yet is on its way, also if it is a beta.
installs linux_amd64 FEED="$beta\n$betas"
case "$said" in *"Lumen 2.0.0-beta.10 is on its way"*) ;; *) wrong "saying which beta is on its way" ;; esac
refuses "no release yet" FEED=
installs linux_amd64 LUMEN_VERSION=1.2.3
flag=--beta
refuses "no option \`--beta\`"
flag=
installs linux_amd64 LATEST=/tag/v1.2.3 FEED="$beta"

refuses "no installer for MINGW64_NT" SYSTEM=MINGW64_NT
refuses "no build of Lumen for riscv64" MACHINE=riscv64
refuses "no build of Lumen for armv7l" MACHINE=armv7l
refuses "could not download version 9.9.9" LUMEN_VERSION=9.9.9
refuses "is not a version" LUMEN_VERSION=newest

# An archive that is not the one the checksum is for, or a release without one for the system.
echo more >>"$folder/files/lumen_1.2.3_linux_amd64.tar.gz"
refuses "its checksum is wrong"
sums
grep -v linux_amd64 "$folder/files/checksums.txt" >"$folder/some"
mv "$folder/some" "$folder/files/checksums.txt"
refuses "no package of Lumen 1.2.3 for Linux on x86-64"
sums
rm "$folder/files/lumen_1.2.3_linux_amd64.tar.gz"
refuses "could not download lumen_1.2.3_linux_amd64.tar.gz"

# A program that does not start must not replace one that does.
install MACHINE=aarch64
printf '#!/bin/sh\nexit 1\n' >"$folder/made/lumen"
tar -czf "$folder/files/lumen_1.2.3_linux_arm64.tar.gz" -C "$folder/made" lumen
sums
before=$home
install MACHINE=aarch64 LUMEN_HOME="$before/.lumen"
case "$said" in *"does not run on this computer"*) ;; *) wrong "a program that does not run" ;; esac
[ "$("$before/.lumen/bin/lumen")" = linux_arm64 ] || wrong "keeping the one that runs"

# In a terminal it draws, and gives the terminal back however it ends.
cat >"$folder/terminal.py" <<'TERMINAL'
import os, pty, sys
program, screen = pty.fork()
if program == 0:
    os.execvp("sh", ["sh", "-c", 'exec "$SHELL_TO_TRY" <install.sh'])
while True:
    try:
        said = os.read(screen, 4096)
    except OSError:  # Linux says so when the program has gone.
        break
    if not said:
        break
    sys.stdout.buffer.write(said)
sys.exit(os.waitstatus_to_exitcode(os.waitpid(program, 0)[1]))
TERMINAL
draws() {
	what=$1
	shift
	number=$((number + 1))
	home="$folder/home $number"
	status=0
	said=$(env -u CI -u NO_COLOR -u XDG_DATA_HOME FILES="$folder/files" PATH="$folder/fake:$PATH" HOME="$home" \
		SYSTEM=Linux MACHINE=x86_64 LUMEN_APPS="$home/Apps" LUMEN_STUDIO=no TERM=xterm-256color \
		LC_ALL=en_US.UTF-8 "$@" python3 "$folder/terminal.py" 2>&1) || status=$?
	case "$said" in *"$what"*) ;; *) wrong "drawing $what" ;; esac
	case "$said" in *"[?25l"*"[?25h"*) ;; *) wrong "giving back the cursor after $what" ;; esac
	set -- "$home"/.lumen/.install.*
	[ ! -e "$1" ] || wrong "drawing $what leaves something behind"
}
echo 'echo "linux_amd64"' >"$folder/made/lumen"
tar -czf "$folder/files/lumen_1.2.3_linux_amd64.tar.gz" -C "$folder/made" lumen
sums
for shell in sh bash; do
	draws "Installed in ~/.lumen/bin" SHELL_TO_TRY=$shell
	[ "$status" = 0 ] || wrong "drawing with $shell"
	[ "$("$home/.lumen/bin/lumen")" = linux_amd64 ] || wrong "installing while it draws with $shell"
	case "$said" in *"▄▀   ▀▄"*"100%"*"▄█████▄"*"run a game"*) ;; *) wrong "all of the picture with $shell" ;; esac
done
draws "Installed in ~/.lumen/studio" SHELL_TO_TRY=sh LUMEN_STUDIO=yes
[ "$status" = 0 ] && [ "$("$home/.lumen/bin/lumen-studio")" = linux_amd64 ] || wrong "the app while it draws"
draws "Installed in ~/Apps" SHELL_TO_TRY=sh LUMEN_STUDIO=yes SYSTEM=Darwin
[ "$status" = 0 ] && [ -x "$home/Apps/Lumen Studio.app/Contents/MacOS/lumen" ] || wrong "the app on a Mac while it draws"
draws "Lumen 1.3.0 is on its way" SHELL_TO_TRY=sh LATEST=/tag/v1.3.0 FEED="$feed"
[ "$status" = 0 ] || wrong "drawing what is on its way"
[ "$("$home/.lumen/bin/lumen")" = linux_amd64 ] || wrong "installing the one before while it draws"
draws "could not download version 9.9.9" SHELL_TO_TRY=sh LUMEN_VERSION=9.9.9
[ "$status" = 1 ] || wrong "drawing a failure"
echo more >>"$folder/files/lumen_1.2.3_linux_amd64.tar.gz"
draws "its checksum is wrong" SHELL_TO_TRY=sh
[ "$status" = 1 ] || wrong "drawing a damaged archive"

# Half of the script does nothing at all.
lines=$(($(wc -l <install.sh) - 1))
said=$(head -n "$lines" install.sh | HOME="$folder/half" sh 2>&1) || true
[ -z "$said" ] && [ ! -e "$folder/half" ] || wrong "half of the script"

echo "install.sh does what it should"
