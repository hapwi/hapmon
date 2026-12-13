#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! test -x "$HOME/.local/lib/hapmon/bawk" && ! command -v bawk >/dev/null; then
    echo "Install bawk first (see README)." >&2
    exit 1
fi
if [ -f Cargo.toml ]; then
    cargo build --release --locked
    binary="${CARGO_TARGET_DIR:-target}/release/hapmon"
else
    binary=./hapmon
fi
"$binary" --version
install -Dm755 "$binary" "$HOME/.local/bin/hapmon"
install -Dm644 hapmon.svg "$HOME/.local/share/icons/hicolor/scalable/apps/hapmon.svg"
install -Dm644 hapmon.desktop "$HOME/.local/share/applications/hapmon.desktop"
echo "Installed Hapmon. Run $HOME/.local/bin/hapmon or open it from the app launcher."
