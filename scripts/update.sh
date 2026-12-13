# Embedded in Hapmon. Arguments are the release URL, SHA-256, version and action.
set -eu
cache="${XDG_CACHE_HOME:-$HOME/.cache}/hapmon"
mkdir -p "$cache"
tmp=$(mktemp -d "$cache/update.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
trap 'exit 1' INT HUP TERM
archive="$cache/update-$2.tar.gz"
check() {
    printf '%s  %s\n' "$2" "$1" | sha256sum --status -c -
}
if [ ! -f "$archive" ] || ! check "$archive" "$2"; then
    curl -qfsSL --proto '=https' --proto-redir '=https' --max-time 180 --retry 2 "$1" -o "$tmp/download"
    check "$tmp/download" "$2" || { echo 'Download checksum failed.' >&2; exit 1; }
    mv -fT "$tmp/download" "$archive"
fi
if [ "$4" = stage ]; then exit 0; fi
# Install the bytes we verified even if another check replaces the cache entry.
cp "$archive" "$tmp/package"
check "$tmp/package" "$2"
tar -xzf "$tmp/package" -C "$tmp"
test "$("$tmp/hapmon-linux-x86_64/hapmon" --version)" = "hapmon $3"
sh "$tmp/hapmon-linux-x86_64/install.sh"
test "$("$HOME/.local/bin/hapmon" --version)" = "hapmon $3"
rm -f -- "$archive"
