#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || exit 1
version=$(awk -F '"' '/^version = / { print $2; exit }' Cargo.toml)
out="$PWD/target/package/v$version"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
name=hapmon-linux-x86_64
pkg="$work/$name"
mkdir -p "$pkg/fonts" "$work/libs"
# Link against the Ubuntu 24.04 math ABI even on a newer build host.
podman run --rm --network=none docker.io/library/ubuntu:24.04 cat /usr/lib/x86_64-linux-gnu/libm.so.6 > "$work/libs/libm.so"
cargo rustc --release --locked -- -Lnative="$work/libs"
install -m755 "${CARGO_TARGET_DIR:-target}/release/hapmon" "$pkg/hapmon"
cp LICENSE install.sh hapmon.desktop hapmon.svg "$pkg/"
cp fonts/OFL.txt "$pkg/fonts/"
sh scripts/bundle-bawk.sh "$pkg/collector"
podman run --rm --network=none -v "$pkg:/pkg:ro" docker.io/library/ubuntu:24.04 sh -ec '
    HOME=/tmp/test-home; export HOME
    sh /pkg/install.sh </dev/null
    desktop="$HOME/.local/share/applications/hapmon.desktop"
    grep -Fxq "[Desktop Entry]" "$desktop"
    grep -Fxq "Exec=\"$HOME/.local/bin/hapmon\"" "$desktop"
    "$HOME/.local/bin/hapmon" --json >/dev/null
'
tar -C "$work" -czf "$out/$name.tar.gz" "$name"
cd "$out"
sha=$(sha256sum "$name.tar.gz" | cut -d' ' -f1)
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$sha/g" "$OLDPWD/scripts/install-release.sh.in" >install.sh
sha256sum "$name.tar.gz" install.sh >SHA256SUMS
echo "Release files ready in $out"
