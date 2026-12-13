<p align="center"><img src="hapmon.svg" width="64" alt=""></p>
<h1 align="center">Hapmon</h1>
<p align="center">Track local AI tools, the processes they start and the disk space their projects use.</p>
<p align="center"><a href="https://github.com/hapwi/hapmon/releases/latest">Download</a> · <a href="#install">Install</a> · <a href="#build-from-source">Build from source</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="#json">JSON</a> · <a href="LICENSE">MIT</a></p>

## Install

On **x86-64 Linux with glibc 2.39 or newer** (including Ubuntu 24.04), run this command to install or update Hapmon.

```sh
curl -fsSL https://github.com/hapwi/hapmon/releases/latest/download/install.sh | sh
```

Open **Hapmon** from your app launcher or run `~/.local/bin/hapmon`. Restart the app after updating.

The installer verifies the release archive against its SHA-256 checksum. It installs Hapmon, a private copy of [bawk](https://github.com/anomalyco/blood), the app icon and a desktop entry under `~/.local`. No administrator access, Rust setup or separate collector install is needed.

To inspect the installer first, download **install.sh** from the [latest release](https://github.com/hapwi/hapmon/releases/latest), read it and run `sh install.sh`. Check your system with `uname -m` and `getconf GNU_LIBC_VERSION`. For other Linux systems see [Build from source](#build-from-source).

![Hapmon in Rune showing simulated AI activity, memory and tool storage](docs/hapmon.png)

## Find out where the resources went

| View | What you can do |
| --- | --- |
| **1 · AI activity** | Expand a tool to see child processes, CPU, resident memory, the working directory name and listening TCP ports. Compare AI CPU with the whole machine. |
| **2 · Storage** | Find large app folders, local models, project builds, linked worktrees and shared caches. Open the folder or review eligible cleanup actions. |
| **3 · Processes** | Click CPU or Memory to sort. Choose **With windows** to show only rows with a ↗ arrow. Click a row to focus its window. |
| **4 · Windows** | Focus a window or choose **×** to review closing it. **End the whole process** sends SIGTERM after checking ownership, start time and all mapped windows sharing the process. |
| **5 · Apps** | See desktop apps with their child processes and local development servers. Quit Steam or request that an app close its windows. |

Search the current view by app, tool, PID, port, project, path or branch. The process ranking refreshes every five seconds and holds its order under the pointer. Live values keep updating and finished processes disappear. Hover over a chart to read an earlier sample. Press **Space** to pause or resume monitoring.

**Stop** sends SIGTERM to a recognized development server after confirmation. Hapmon checks ownership, process start time, project, server type and listening addresses using a Linux pidfd. A supervisor may start the server again. **Close** asks Hyprland to close the listed windows. Some apps stay in the tray. **End Steam** sends SIGTERM directly to the Steam client. **Force quit** uses SIGKILL on the client and its web helpers. This may interrupt games or lose unsynced data.

Press **C** or click **Compact** to request a small floating, pinned window on recent Hyprland. Use your compositor’s floating and pin controls to return to tiled mode. Narrow windows show a condensed layout.

For example, if your fans spin up during a coding session, expand Codex and look for a busy compiler or a local server. If disk space stays low after the build, check **Storage → Builds** for the project’s target directory. A large folder can still contain useful work.

### How attribution works

Hapmon recognizes local processes such as Codex, Claude, ChatGPT, Cursor, T3 Code, OpenCode, Gemini, Copilot, Ollama and LM Studio. A child inherits the closest recognized ancestor. A process is counted once. The Apps view groups visible programs separately from AI attribution. These totals can overlap. Only recognized development servers have a Stop action. Other listeners remain visible in the JSON output. Detection is heuristic. Detached workers, custom launchers, remote sessions and browser tabs may be missing or misclassified. Hapmon cannot see cloud compute, token costs or which agent created a file. GPU readings are system-wide.

### Storage and cleanup

Open **Storage** and hover over a colored segment to see its name, size and share of the total. Worktrees from the same project share a segment. The four largest groups with at least 4% each get their own colors. Smaller groups appear under **Other**.

1. Choose a category and search for a project or folder. Expand a row to inspect it.
2. Check individual folders or use **Select visible**. **Review cleanup** shows eligible selections in the current filter.
3. Check the paths, local files and skipped items. Save anything important elsewhere before confirming. Hapmon checks each folder again, so a batch can finish partially.

**What gets removed?**

- **Builds** · Review checks for expected project markers, Git ignore rules, tracked files, nested repositories, changed size or identity, and visible processes using the folder. Only recognized target, node_modules and .next folders are eligible. Inspect the path and contents before confirming. The entire folder moves to desktop Trash, including custom files. Restore there if needed. Space is released when Trash is emptied.
- **Worktrees** · Inspect the branch, latest commit, local change summary and commits outside the main checkout. Discard permanently removes every file in the checkout, including untracked and ignored files. Git uses force for dirty checkouts. Review selects the local branch currently checked out in each worktree for deletion by default, except protected branches. Uncheck **Delete this local branch too** to keep it. Deleting the branch can make commits saved only there unreachable. Git may retain the underlying objects until garbage collection. Hapmon leaves other branches and remotes alone. Locked, active, detached and nested checkouts have additional protections.
- **Trash** · Review disk usage from all apps, sorted largest first. Unknown sizes are excluded from the total. Open the desktop Trash to restore files, or choose **Empty Trash** and confirm permanent deletion. Hapmon checks the list again before asking GIO to empty it.
- **Shared** · Clear one or several npm, pnpm, Bun, uv, Playwright or Cargo cache directories. This bypasses Trash and can break offline installs. Shared links can reduce the space recovered.
- **Tools** · Open app data and models for inspection. No automatic removal.

The scan checks known tool paths, repositories directly under `~/github`, linked worktrees under your home directory or `/tmp`, and T3 scratch folders. **Refresh** updates sizes. Build folders can also appear in worktree totals, so adding tabs together can double-count files. Trash sizes measure allocated disk space. Shared files can reduce the space actually recovered.

### Which change does a worktree belong to?

A generated folder name can hide what a project copy was for. The worktree list shows the latest commit message, tracked branch and commit date. Expand it to see the local name and folder modification age. Neither date tells you whether later work has merged.

**Check pull requests** uses the authenticated GitHub CLI on demand and sends the repository, branch and commit ID to GitHub.com. Hapmon prefers the exact commit and labels matches to a different version of the same branch. Select a PR title to open it. For merged work it also lists up to two newer open PRs in the project. These may be unrelated. The merge count covers other PRs merged since the matched PR opened, or since the checkout commit if no match was found. Review local changes before deleting even when a PR has merged.

Checks repeat at confirmation. Process visibility and filesystem races limit what they can detect. Stop related tasks first and back up anything irreplaceable. No cleanup runs on a timer. Close the window to stop monitoring.

## Optional integrations

| Feature | Requirement |
| --- | --- |
| Window focus and closing | Hyprland with `hyprctl` and Lua dispatch support |
| Git worktrees and PR links | Git for local history, plus an authenticated GitHub CLI (`gh auth login`) for PRs |
| Desktop Trash | GIO with a working Trash backend such as GVfs |
| Listener detection and opening folders | `ss` from iproute2 and `xdg-open` |
| GPU readings | NVIDIA drivers with `nvidia-smi` |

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

## JSON

Get a single snapshot without opening a window. Pipe it to jq to select just the readings you need.

```sh
hapmon --json | jq '{cpu_percent, used_gib, gpu}'
hapmon --json | jq '.processes | sort_by(.cpu_percent) | reverse | .[:5]'
```

The full output includes process names, PIDs, working folder names, project paths, listening addresses, ports, window addresses, application classes and workspace names. Review it before sharing. Unavailable readings are null.

## Reading the numbers

- CPU is a percentage of the whole machine. One fully busy thread on a 16-thread CPU is about 6.25%. The first sample establishes a baseline.
- Memory is total minus available. Process memory is RSS, which can include shared pages. The table shows the top 100 processes for the selected metric.
- GPU data comes from the first NVIDIA device reported by `nvidia-smi`. Other GPUs currently show no reading.
- Window discovery requires `hyprctl` in a running Hyprland session. Focus uses Hyprland’s Lua dispatch syntax. The ↗ arrow appears for processes with a matching window PID.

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
  ~/.local/share/icons/hicolor/scalable/apps/hapmon.svg ~/.local/share/licenses/hapmon/OpenMono-OFL.txt
```

The release installer also places a private collector and licenses in these locations.

```sh
rm -f ~/.local/lib/hapmon/bawk ~/.local/share/licenses/hapmon/LICENSE \
  ~/.local/share/licenses/hapmon/bawk-LICENSE ~/.local/share/licenses/hapmon/bawk-UNICODE-LICENSE.txt
```

## Development

The native UI is Rust with [Anomaly Rune](https://github.com/anomalyco/rune). Blood’s bawk runs [the AWK collector](src/sample.awk) for CPU, memory and uptime. [The Rust sampler](src/monitor.rs) adds process counters, NVIDIA metrics and Hyprland clients. Hapmon itself contains Rust and AWK, not Blood source.

Render the screenshot with synthetic data using `cargo run --locked -- --scene preview --size 1080x800 --scale 2 --snap docs/hapmon.png`. For bug reports include your distribution, Hapmon version and steps to reproduce. Please redact personal data.

### Packaging a release

Update the version in `Cargo.toml` and `Cargo.lock`, then record the changes in [the changelog](CHANGELOG.md). Run `./scripts/package.sh` on x86-64 Linux with Podman. It builds the locked release, checks the pinned bawk archive, and tests installation and JSON output in an isolated Ubuntu 24.04 container. Publish all three files from `target/package/v<version>/` together on the matching GitHub release. The installer pins the archive version and checksum.

[MIT](LICENSE) · [OpenMono by Anomaly](https://github.com/anomalyco/openmono) is bundled under the [SIL Open Font License](fonts/OFL.txt).
