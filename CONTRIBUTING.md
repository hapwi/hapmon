# Developing Hapmon

For everyday use, follow the [one-command installation](README.md#install). This guide is for people who want to compile or package Hapmon.

## Build from source

Use a recent stable Rust toolchain, Cargo, Git, a C/C++ toolchain, pkg-config and Linux desktop development libraries. On x86-64, the source installer downloads bawk if missing. On other architectures, install [bawk](https://github.com/anomalyco/blood) first. On Arch or Omarchy, install the build tools with

```sh
sudo pacman -S --needed base-devel curl git rustup wayland libxkbcommon libx11 vulkan-icd-loader
rustup default stable
```

Skip Rust setup if you already have a current toolchain. The first build compiles Rune and may take several minutes.

```sh
git clone https://github.com/hapwi/hapmon.git
cd hapmon
./install.sh
~/.local/bin/hapmon
```

With bawk available, run without installing using `cargo run --locked`. To update a source installation, run `git pull --ff-only && ./install.sh` in the clone.

## Development

The native UI is Rust with [Anomaly Rune](https://github.com/anomalyco/rune). Blood’s bawk runs [the AWK collector](src/sample.awk) for CPU, memory and uptime. [The Rust sampler](src/monitor.rs) adds process counters, NVIDIA metrics and Hyprland clients. Hapmon itself contains Rust and AWK, not Blood source.

Render the screenshot with synthetic data using `cargo run --locked -- --scene preview --size 1080x800 --scale 2 --snap docs/hapmon.png`. For bug reports include your distribution, Hapmon version and steps to reproduce. Please redact personal data.

### Packaging a release

Update the version in `Cargo.toml` and `Cargo.lock`, then record the changes in [the changelog](CHANGELOG.md). Run `./scripts/package.sh` on x86-64 Linux with Podman. It builds the locked release, checks the pinned bawk archive, and tests installation and JSON output in an isolated Ubuntu 24.04 container. Publish all three files from `target/package/v<version>/` together on the matching GitHub release. The installer pins the archive version and checksum.
