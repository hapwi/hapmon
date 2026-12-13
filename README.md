<p align="center"><img src="hapmon.svg" width="64" alt=""></p>
<h1 align="center">Hapmon</h1>
<p align="center">Track local AI tools, the processes they start and the disk space their projects use.</p>
<p align="center"><a href="https://github.com/hapwi/hapmon/releases/latest">Download</a> · <a href="#install">Install</a> · <a href="#build-from-source">Build from source</a> · <a href="#json">JSON</a> · <a href="LICENSE">MIT</a></p>

![Hapmon in Rune showing simulated AI activity, memory and tool storage](docs/hapmon.png)

## Find out where the resources went

| View | What you can do |
| --- | --- |
| **1 · AI activity** | Expand a tool to see child processes, CPU, resident memory, the working directory name and listening TCP ports. Compare AI CPU with the whole machine. |
| **2 · Storage** | Find large app folders, local models, project builds, linked worktrees and shared caches. Open the folder or review eligible cleanup actions. |
| **3 · Processes** | Rank all visible processes by CPU or memory. Pause with Space to keep the order stable. |
| **4 · Windows** | Jump to a mapped Hyprland window by workspace. |

Press **C** or click **Compact** to request a small floating, pinned window on recent Hyprland. Use your compositor’s floating and pin controls to return to tiled mode. Narrow windows show a condensed layout.

For example, if your fans spin up during a coding session, expand Codex and look for a busy compiler or a local server. If disk space stays low after the build, check **Storage → Builds** for the project’s target directory. A large folder can still contain useful work.

### How attribution works

Hapmon recognizes local processes such as Codex, Claude, ChatGPT, Cursor, T3 Code, OpenCode, Gemini, Copilot, Ollama and LM Studio. A child inherits the closest recognized ancestor. A process is counted once. “Other listeners” shows unassigned TCP listeners separately. Detection is heuristic. Detached workers, custom launchers, remote sessions and browser tabs may be missing or misclassified. Hapmon cannot see cloud compute, token costs or which agent created a file. GPU readings are system-wide.

### Storage and cleanup

The background scan starts at launch. It checks known tool paths, direct repositories under `~/github`, their existing linked worktrees under home or /tmp, and T3 scratch directories. It looks for top-level target, node_modules, .next, .venv and dist folders. Results appear progressively. **Rescan** updates sizes. Age is the folder modification time in days, not proof of inactivity. Builds may also be counted in scratch or worktree totals. Do not add these categories together.

- **Builds** · Review checks for expected project markers, Git ignore rules, tracked files, nested repositories, changed size or identity, and visible processes using the folder. Only recognized target, node_modules and .next folders are eligible. Inspect the path and contents before confirming. The entire folder moves to desktop Trash, including custom files. Restore there if needed. Space is released when Trash is emptied.
- **Worktrees** · Review rejects locked or detached worktrees, special index flags, ignored or untracked files, local changes and commits not merged into the main checkout’s current HEAD. Confirmation runs Git worktree remove without force. This permanently removes the checkout and worktree metadata, bypassing Trash. The branch stays. Missing checkout paths are skipped.
- **Tool data and shared caches** · Open for inspection only. Hapmon never deletes sessions, models or shared caches automatically.

Checks repeat at confirmation. Process visibility and filesystem races limit what they can detect. Stop related tasks first and back up anything irreplaceable. No cleanup runs on a timer. Close the window to stop monitoring.

## Install

The prebuilt archive targets **x86-64 Linux with glibc 2.44 or newer**. Check with `getconf GNU_LIBC_VERSION`. For other Linux builds, use the [source instructions](#build-from-source).

Use a Linux graphical session with a working GPU driver. Hapmon uses GNU coreutils, getconf and Git. Install iproute2 for port detection, xdg-utils for opening folders, findutils and GIO for Trash. On Arch these are available with `sudo pacman -S --needed coreutils git iproute2 xdg-utils findutils glib2`. NVIDIA and Hyprland are optional.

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

The full output includes process names, PIDs, working folder names, ports, window addresses, application classes and workspace names. Review it before sharing. Unavailable readings are null.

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
