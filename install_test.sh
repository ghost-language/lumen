#!/bin/sh
# Tests install.sh without a network, by standing in for `curl`, `uname` and
# `sysctl`.
set -eu
cd "$(dirname "$0")"
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT
mkdir "$folder/fake" "$folder/files" "$folder/made"

# A release for every platform. Its program says which one it is for.
for name in linux_amd64 linux_arm64 darwin_amd64 darwin_arm64; do
	printf '#!/bin/sh\necho "%s"\n' "$name" >"$folder/made/lumen"
	chmod +x "$folder/made/lumen"
	tar -czf "$folder/files/lumen_1.2.3_$name.tar.gz" -C "$folder/made" lumen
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
	*/releases/latest) printf 'https://github.com/ghost-language/lumen/releases/tag/v1.2.3' ;;
	*/download/v1.2.3/*) cp "$FILES/${url##*/}" "$to" 2>/dev/null || exit 22 ;;
	*) exit 22 ;;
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
install() {
	number=$((number + 1))
	home="$folder/home $number"
	status=0
	said=$(env FILES="$folder/files" PATH="$folder/fake:$PATH" HOME="$home" SYSTEM=Linux MACHINE=x86_64 "$@" \
		sh <install.sh 2>&1) || status=$?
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

refuses "no installer for MINGW64_NT" SYSTEM=MINGW64_NT
refuses "no build of Lumen for riscv64" MACHINE=riscv64
refuses "no build of Lumen for armv7l" MACHINE=armv7l
refuses "could not download version 9.9.9" LUMEN_VERSION=9.9.9
refuses "is not a version" LUMEN_VERSION=newest

# An archive that is not the one the checksum is for, or has none.
echo more >>"$folder/files/lumen_1.2.3_linux_amd64.tar.gz"
refuses "its checksum is wrong"
sums
grep -v linux_amd64 "$folder/files/checksums.txt" >"$folder/some"
mv "$folder/some" "$folder/files/checksums.txt"
refuses "no checksum for lumen_1.2.3_linux_amd64.tar.gz"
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

# Half of the script does nothing at all.
lines=$(($(wc -l <install.sh) - 1))
said=$(head -n "$lines" install.sh | HOME="$folder/half" sh 2>&1) || true
[ -z "$said" ] && [ ! -e "$folder/half" ] || wrong "half of the script"

echo "install.sh does what it should"
