# Embedded in Hapmon. Arguments are the pinned release URL, digest and version.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
trap 'exit 1' INT HUP TERM
cd "$tmp"
curl -qfsSL --proto '=https' --proto-redir '=https' --max-time 180 --retry 2 "$1" -o hapmon.tar.gz
printf '%s  hapmon.tar.gz\n' "$2" | sha256sum -c -
tar -xzf hapmon.tar.gz
test "$(./hapmon-linux-x86_64/hapmon --version)" = "hapmon $3"
sh hapmon-linux-x86_64/install.sh
test "$("$HOME/.local/bin/hapmon" --version)" = "hapmon $3"
