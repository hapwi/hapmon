#!/bin/sh
set -eu
cd "$(dirname "$0")"
collector=
if [ -f Cargo.toml ]; then
    cargo build --release --locked
    binary="${CARGO_TARGET_DIR:-target}/release/hapmon"
    if [ ! -x "$HOME/.local/lib/hapmon/bawk" ] && ! command -v bawk >/dev/null; then
        if [ "$(uname -m)" != x86_64 ]; then
            echo "Install bawk for your architecture first." >&2
            exit 1
        fi
        sh scripts/bundle-bawk.sh target/collector
        collector=target/collector
    fi
else
    binary=./hapmon
    collector=collector
fi
"$binary" --version
prefix="$HOME/.local"
licenses="$prefix/share/licenses/hapmon"
mkdir -p "$prefix/bin" "$prefix/lib/hapmon" "$prefix/share/applications" "$licenses"
# Rename staged binaries so an update cannot truncate a running app.
replace_binary() (
    stage=$(mktemp "$2.XXXXXX")
    trap 'rm -f -- "$stage"' EXIT
    install -m755 "$1" "$stage"
    mv -fT "$stage" "$2"
)
if [ -n "${collector:-}" ]; then
    "$collector/bawk" --version
    install -m644 "$collector/LICENSE" "$licenses/bawk-LICENSE"
    install -m644 "$collector/UNICODE-LICENSE.txt" "$licenses/bawk-UNICODE-LICENSE.txt"
    replace_binary "$collector/bawk" "$prefix/lib/hapmon/bawk"
fi
install -m644 LICENSE "$licenses/LICENSE"
install -m644 fonts/OFL.txt "$licenses/OpenMono-OFL.txt"
install -Dm644 hapmon.svg "$prefix/share/icons/hicolor/scalable/apps/hapmon.svg"
replace_binary "$binary" "$prefix/bin/hapmon"
{
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s/bin/hapmon"\n' "$prefix" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done
} < hapmon.desktop > "$prefix/share/applications/hapmon.desktop"
echo "Installed Hapmon. Open it from your app launcher or run $prefix/bin/hapmon"
