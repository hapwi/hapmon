#!/bin/sh
set -eu
dest=$1
archive=bawk-0.1.1-linux-x86_64-baseline.tar.gz
mkdir -p "$dest"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "https://blood-lang.org/releases/bawk/v0.1.1/$archive" -o "$tmp/$archive"
(cd "$tmp" && echo "d811d127d51830664fe3a366c9a8943dde49625a77b6d51809f9168343b9a0a4  $archive" | sha256sum -c -)
tar -xzf "$tmp/$archive" -C "$dest" bawk LICENSE UNICODE-LICENSE.txt
"$dest/bawk" --version
