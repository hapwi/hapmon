# Changelog

## Unreleased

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
