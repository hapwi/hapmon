# Changelog

## Unreleased

## 0.7.0 - 2026-12-13

### New

- The refresh icon in the sidebar and compact header checks for updates without restarting Hapmon. Available updates download in the background and wait for confirmation before installation.
- The sidebar lists local development servers. Selecting a port filters AI activity to that server.

### Improved

- The sidebar groups navigation under Workspace and System and shows update progress in the footer.
- Hapmon recognizes Tot and identifies development servers launched through it.
- Search stays available in narrow windows alongside the update control.

## 0.6.0 - 2026-12-13

### New

- AI activity and Apps group development servers with the same package name and show their combined memory use. Each server lists its port, running time and available project or worktree details, with separate controls to open the folder or stop the server.
- Servers with recognized build folders link directly to their storage usage.

### Improved

- Expanding an AI tool groups its processes by role and project. Individual process IDs, app windows and storage are available from the same panel.
- Storage lists align dates and sizes in columns. Build folders in recognized worktrees show the repository and branch.
- The sidebar, tabs and tables use consistent spacing and more compact controls.

### Fixed

- Hover highlights stay inside rounded panels, and system folders such as fdinfo no longer appear as project names.

## 0.5.0 - 2026-12-13

### New

- Storage now groups browser caches from Codex, T3 Code and Tot for bulk review. Optional auto cleanup moves eligible caches unchanged for 30 days to Trash on startup or refresh. It skips profiles detected in use and leaves Trash for you to empty.
- Build folders show the latest change inside each folder and can be searched by date.

### Improved

- Expanding a tool in Storage shows its largest folders and their sizes. Folder details and cleanup actions stay together.
- AI activity shows the first six processes in an expanded group, with an option to see them all. Apps separates running applications from development servers.

### Fixed

- Installing or updating Hapmon now keeps its desktop shortcut available in the app launcher and dock.

## 0.4.0 - 2026-12-13

### New

- Hapmon downloads verified updates in the background. The blue arrow in the sidebar lets you install the update and reopen the app with one click.
- Background checks can be disabled for a session with `HAPMON_NO_UPDATE=1`.

### Improved

- The sidebar groups related views together and shows uptime and the installed version in the footer.
- Storage keeps the list visible during refresh. Cleanup highlights the current folder and updates affected totals as the batch finishes.
- Worktree scans read branch details together for each project.

## 0.3.0 - 2026-12-13

### New

- `hapmon update` checks for a newer stable release, verifies the download and installs it. `hapmon update --check` reports availability without changing your installation.

### Improved

- The README puts the one-command installer and updater together. Build instructions now live in the contributor guide.

## 0.2.0 - 2026-12-13

### New

- One command installs or updates Hapmon and its monitoring tool on x86-64 Linux.
- Storage shows which projects take up space, supports batch cleanup and lists Trash items by size.
- Worktrees show the latest saved change, tracked branch and links to matching GitHub pull requests. Cleanup includes the local branch by default unless it is protected.
- Windows can close one window or end its process after showing which windows share it. Apps groups related processes and identifies local development servers.

### Improved

- Chart hover labels show past CPU, memory and GPU readings. Storage groups related folders in one bar.
- Cleanup reviews highlight local settings and explain what will be deleted permanently.

### Fixed

- Finished processes disappear from lists and group counts while the pointer rests over a row.
- Selecting folders keeps the cleanup controls and list in place.
