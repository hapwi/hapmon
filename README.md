<p align="center"><img src="hapmon.svg" width="64" alt=""></p>
<h1 align="center">Hapmon</h1>
<p align="center">See what’s using your Linux desktop’s CPU and memory. Jump to the window behind it.</p>
<p align="center"><a href="https://github.com/hapwi/hapmon/releases/latest">Download</a> · <a href="#install">Install</a> · <a href="#build-from-source">Build from source</a> · <a href="#json">JSON</a> · <a href="LICENSE">MIT</a></p>

![Hapmon showing CPU, memory, NVIDIA activity and processes sorted by CPU with sample data](docs/hapmon.png)

## When your desktop slows down

1. Sort by **CPU** to see which process is busy right now. Switch to **Memory** to spot a large resident process.
2. Hit **Space** to freeze the list before the order changes. The bars compare each row with the top result.
3. Click **Focus** to open a matching Hyprland window. If a browser or editor worker has no window of its own, press **2** to find the parent app by workspace. Press **1** to return.

Hapmon samples about once a second and keeps up to 48 readings in memory. Close the window to stop monitoring. No daemon, account or telemetry.

## Install

The prebuilt archive targets **x86-64 Linux with glibc 2.44 or newer**. Check with `getconf GNU_LIBC_VERSION`. For other Linux builds, use the [source instructions](#build-from-source).

### 1. Install the collector

Hapmon uses [bawk](https://github.com/anomalyco/blood), a command-line tool written in Blood. If you already have it on PATH, skip this step. Otherwise download the upstream installer, inspect it and install a private copy for Hapmon.

```sh
curl -fsSLo install-bawk.sh https://blood-lang.org/install-bawk.sh
less install-bawk.sh
BAWK_INSTALL_DIR="$HOME/.local/lib/hapmon" sh install-bawk.sh
```

Alternatively, with Homebrew on Linux:

```sh
brew install anomalyco/tap/bawk
```

### 2. Download and verify Hapmon

```sh
base=https://github.com/hapwi/hapmon/releases/download/v0.1.0
curl -fLO "$base/hapmon-linux-x86_64.tar.gz" &&
curl -fLO "$base/SHA256SUMS" &&
sha256sum -c SHA256SUMS &&
tar -xzf hapmon-linux-x86_64.tar.gz &&
cd hapmon-linux-x86_64 &&
./install.sh
```

### 3. Launch

Open **Hapmon** in your app launcher or run:

```sh
~/.local/bin/hapmon
```

Include `~/.local/bin` in your session PATH for the launcher and the short command `hapmon`. No sudo required.

## Build from source

Install bawk as above. Use a recent stable Rust toolchain with Cargo, Git, a C/C++ toolchain, pkg-config and Linux desktop development libraries. On Arch or Omarchy the system packages are:

```sh
sudo pacman -S --needed base-devel git rustup wayland libxkbcommon libx11 vulkan-icd-loader
rustup default stable
```

Skip Rust setup if you already have a current toolchain. The first build compiles Rune and may take several minutes.

```sh
git clone https://github.com/hapwi/hapmon.git
cd hapmon
./install.sh
~/.local/bin/hapmon
```

To run without installing, use `cargo run --locked`. To update a source installation, run `git pull --ff-only && ./install.sh` in the clone.

## JSON

Get a single snapshot without opening a window. Pipe it to jq to select just the readings you need.

```sh
hapmon --json | jq '{cpu_percent, used_gib, gpu}'
hapmon --json | jq '.processes | sort_by(.cpu_percent) | reverse | .[:5]'
```

The full output includes process names, PIDs, window addresses, application classes and workspace names. Review it before sharing. Unavailable readings are null.

## Reading the numbers

- CPU is a percentage of the whole machine. One fully busy thread on a 16-thread CPU is about 6.25%. The first sample establishes a baseline.
- Memory is total minus available. Process memory is RSS, which can include shared pages. The table shows the top 100 processes for the selected metric.
- GPU data comes from the first NVIDIA device reported by `nvidia-smi`. Other GPUs currently show no reading.
- Window discovery requires `hyprctl` in a running Hyprland session. Focus uses Hyprland’s Lua dispatch syntax. Only exact PID matches get a Focus button in Processes.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| No system readings | Run `~/.local/lib/hapmon/bawk --version` or `bawk --version`. Check that /proc is mounted and getconf is installed. |
| No GPU reading | Run `nvidia-smi` in the same session. CPU and memory work independently. |
| Empty Windows tab | Run `hyprctl -j clients` inside Hyprland. |
| Binary reports a missing GLIBC version | Build from source on the target machine. |
| Launcher cannot find Hapmon | Run `~/.local/bin/hapmon` directly and check your desktop session PATH. |

## Uninstall

```sh
rm -f ~/.local/bin/hapmon ~/.local/share/applications/hapmon.desktop \
  ~/.local/share/icons/hicolor/scalable/apps/hapmon.svg
```

If you installed the private collector only for Hapmon, also remove `~/.local/lib/hapmon/bawk`.

## Development

The native UI is Rust with [Anomaly Rune](https://github.com/anomalyco/rune). Blood’s bawk runs [the AWK collector](src/sample.awk) for CPU, memory and uptime. [The Rust sampler](src/monitor.rs) adds process counters, NVIDIA metrics and Hyprland clients. Hapmon itself contains Rust and AWK, not Blood source.

Render the screenshot with synthetic data using `cargo run --locked -- --scene preview --snap docs/hapmon.png`. For bug reports include your distribution, Hapmon version and steps to reproduce. Please redact personal data.

[MIT](LICENSE)
