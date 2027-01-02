#!/bin/sh
# Makes one file that installs Seized Desktop: packaging/installer.sh <folder> <file>
#
# <folder> holds the program and its licences. The file is a short script with
# that folder packed behind it, so it can be sent to somebody as it is. The
# script only checks that the program can start here: the rest is
# `seized-desktop install`.
set -eu

folder=$1
file=$2

{
	cat <<'SCRIPT'
#!/bin/sh
# Installs Seized Desktop for the user who runs it: sh <this file>
# Everything behind the last line of this script is a packed folder.
set -eu

stop() {
	printf '%s\n' "$*" >&2
	exit 1
}

[ "$(uname -s) $(uname -m)" = "Linux x86_64" ] ||
	stop "This is for Linux on a 64-bit Intel or AMD processor."

# Not in /tmp, as some computers do not start programs from there.
near=${XDG_CACHE_HOME:-$HOME/.cache}
mkdir -p "$near"
folder=$(mktemp -d "$near/seized-desktop.XXXXXX")
trap 'rm -rf "$folder"' EXIT
trap 'exit 1' INT TERM

start=$(awk '/^__PACKED__$/ { print NR + 1; exit }' "$0")
tail -n "+$start" "$0" | tar -xzf - -C "$folder" ||
	stop "This file is damaged. Get it again."

program=$folder/seized-desktop
if ! said=$("$program" --version 2>&1); then
	printf '%s\n' "$said" >&2
	stop "Seized Desktop cannot start here. It needs a Linux from 2024 or later, such as Pop!_OS 24.04 or Fedora 41."
fi
printf '%s\n\n' "$said"
case ${1-} in
"" | --yes) "$program" install "$@" ;;
*) stop "The only option is --yes, which answers every question with yes." ;;
esac
exit
__PACKED__
SCRIPT
	tar -czf - -C "$folder" .
} >"$file"
chmod +x "$file"
