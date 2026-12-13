pub mod cleanup;
use std::{
    collections::HashSet,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
};

const CACHES: &[(&str, &str, &str)] = &[
    ("Shared", "npm cache", ".npm/_cacache"),
    ("Shared", "Bun cache", ".bun/install/cache"),
    ("Shared", "pnpm store", ".local/share/pnpm/store"),
    ("Shared", "Rust crates", ".cargo/registry"),
    ("Shared", "Browser builds", ".cache/ms-playwright"),
    ("Shared", "Python cache", ".cache/uv"),
];

#[derive(Clone)]
pub struct Disk {
    pub tool: String,
    pub kind: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub partial: bool,
    pub repo: Option<PathBuf>,
    pub build: bool,
    pub identity: (u64, u64),
    pub age: u64,
    pub last_changed: String,
    pub head: Option<String>,
    pub commit_date: Option<String>,
    pub subject: String,
    pub upstream: Option<String>,
}
// Read all linked branch tips in one Git process per repository.
fn worktree_history(root: &Path, names: &[&str]) -> std::collections::HashMap<String, String> {
    if names.is_empty() {
        return Default::default();
    }
    let mut args = vec![
        "for-each-ref",
        "--format=%(refname:lstrip=2)%00%(objectname)%00%(committerdate:iso-strict)%00%(subject)%00%(upstream:remotename) %(upstream:remoteref)",
    ];
    args.extend_from_slice(names);
    git(root, &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (name, fields) = line.split_once('\0')?;
            Some((name.to_owned(), fields.to_owned()))
        })
        .collect()
}
pub(crate) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-C",
        ])
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).ok())?
}
pub(crate) fn measure(path: &Path) -> Option<(u64, bool, String, u64)> {
    // GNU du reports the newest modification anywhere in the tree in the same pass.
    let out = Command::new("du")
        .args(["-sx", "-B1", "--time", "--time-style=+%s %F %R", "--"])
        .arg(path)
        .output()
        .ok()?;
    let output = String::from_utf8_lossy(&out.stdout);
    let mut fields = output.splitn(3, '\t');
    let bytes = fields.next()?.parse().ok()?;
    let (stamp, changed) = fields.next()?.split_once(' ')?;
    let now = std::time::UNIX_EPOCH.elapsed().ok()?.as_secs();
    let days = now.saturating_sub(stamp.parse().ok()?) / 86400;
    Some((bytes, !out.status.success(), changed.to_owned(), days))
}
fn item(tool: &str, kind: &str, path: PathBuf) -> Option<Disk> {
    let m = path.symlink_metadata().ok()?;
    if !m.is_dir() || path.canonicalize().ok()? != path {
        return None;
    }
    let (bytes, partial, last_changed, age) = measure(&path)?;
    Some(Disk {
        tool: tool.into(),
        kind: kind.into(),
        path,
        bytes,
        partial,
        last_changed,
        repo: None,
        build: false,
        identity: (m.dev(), m.ino()),
        head: None,
        commit_date: None,
        subject: String::new(),
        upstream: None,
        age,
    })
}
pub fn scan(mut emit: impl FnMut(Disk)) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };

    cleanup::scan(&home, &mut emit);
    let mut projects = Vec::new();
    for (tool, kind, path) in [
        ("Codex", "App data", ".codex"),
        ("Codex", "Browser data", ".cache/Codex"),
        ("Tot", "Chats, projects and worktrees", ".local/share/tot"),
        ("Tot", "Installed versions", ".local/share/tot-desktop"),
        ("Tot", "Desktop", ".config/tot-desktop"),
        ("Tot", "Desktop downloads", ".cache/tot-desktop"),
        ("Tot", "Release builds", ".cache/tot-release-builds"),
        (
            "Tot",
            "Development builds",
            ".cache/tot-desktop-activity-target",
        ),
        ("T3 Code", "Tools", ".t3/tools"),
        ("Codex", "Runtime cache", ".cache/codex-runtimes"),
        ("Codex", "Desktop", ".config/Codex"),
        ("Claude", "App data", ".claude"),
        ("Claude", "Cache", ".cache/claude"),
        ("Claude", "Cache", ".cache/claude-cli-nodejs"),
        ("Claude", "Runtime", ".local/share/claude"),
        ("Gemini", "App data", ".gemini"),
        ("Cursor", "Extensions", ".cursor"),
        ("Cursor", "Desktop", ".config/Cursor"),
        ("OpenCode", "App data", ".local/share/opencode"),
        ("OpenCode", "Cache", ".cache/opencode"),
        ("OpenCode", "Runtime", ".opencode"),
        ("ChatGPT", "Desktop", ".config/ChatGPT"),
        ("T3 Code", "Worktrees", ".t3/worktrees"),
        ("T3 Code", "Scratch", ".t3/scratch"),
        ("T3 Code", "Cache", ".t3/caches"),
        ("T3 Code", "Runtime", ".t3/runtime"),
        ("T3 Code", "User data", ".t3/userdata"),
        ("T3 Code", "Desktop", ".config/t3code"),
        ("T3 Code", "Desktop", ".config/t3code-v2"),
        ("Ollama", "Models", ".ollama/models"),
        ("LM Studio", "Models", ".lmstudio/models"),
        ("Hugging Face", "Models", ".cache/huggingface"),
        ("Copilot", "App data", ".copilot"),
        ("Windsurf", "App data", ".windsurf"),
        ("Kiro", "App data", ".kiro"),
    ]
    .into_iter()
    .chain(CACHES.iter().copied())
    {
        if path == ".t3/scratch" {
            if let Ok(dirs) = fs::read_dir(home.join(path)) {
                for dir in dirs
                    .flatten()
                    .filter(|r| r.file_type().is_ok_and(|t| t.is_dir()))
                {
                    if let Some(d) = item(tool, kind, dir.path()) {
                        projects.push(dir.path());
                        emit(d);
                    }
                }
            }
            continue;
        }
        if let Some(d) = item(tool, kind, home.join(path)) {
            emit(d)
        }
    }

    let mut seen = HashSet::new();
    if let Ok(repos) = fs::read_dir(home.join("github")) {
        for repo in repos
            .flatten()
            .filter(|r| r.file_type().is_ok_and(|t| t.is_dir()))
        {
            let root = repo.path();
            if !root.join(".git").is_dir() {
                continue;
            }
            projects.push(root.clone());
            let Some(list) = git(&root, &["worktree", "list", "--porcelain", "-z"]) else {
                continue;
            };
            let names: Vec<_> = list
                .split("\0\0")
                .skip(1)
                .filter_map(|block| block.split('\0').find_map(|f| f.strip_prefix("branch ")))
                .collect();
            let history = worktree_history(&root, &names);
            for block in list.split("\0\0").skip(1) {
                let Some(raw) = block
                    .split('\0')
                    .next()
                    .and_then(|l| l.strip_prefix("worktree "))
                else {
                    continue;
                };
                let path = PathBuf::from(raw);
                if !path.starts_with(&home) && !path.starts_with("/tmp") {
                    continue;
                }
                if !path.join(".git").is_file() || !seen.insert(path.clone()) {
                    continue;
                }
                let name = block
                    .split('\0')
                    .find_map(|v| v.strip_prefix("branch refs/heads/"))
                    .unwrap_or("Detached HEAD");
                if let Some(mut disk) = item("Worktrees", name, path.clone()) {
                    disk.repo = Some(root.clone());
                    let fallback;
                    let fields = if let Some(fields) = history.get(name) {
                        fields.as_str()
                    } else {
                        fallback = git(&path, &["log", "-1", "--format=%H%x00%cI%x00%s"])
                            .unwrap_or_default();
                        fallback.trim_end()
                    };
                    let mut fields = fields.split('\0');
                    disk.head = fields.next().filter(|s| !s.is_empty()).map(str::to_owned);
                    disk.commit_date = fields.next().map(str::to_owned);
                    disk.subject = fields.next().unwrap_or_default().to_owned();
                    disk.upstream = fields
                        .next()
                        .and_then(|v| v.strip_prefix("origin refs/heads/"))
                        .map(str::to_owned);
                    emit(disk);
                    projects.push(path);
                }
            }
        }
    }
    projects.sort();
    projects.dedup();
    for root in projects {
        for name in ["target", "node_modules", ".next", ".venv", "dist"] {
            if let Some(mut d) = item("Builds", name, root.join(name)) {
                d.build = true;
                emit(d)
            }
        }
    }
}
fn in_use(path: &Path) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return true;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().parse::<u32>().is_err() {
            continue;
        }
        let base = entry.path();
        if ["cwd", "exe"]
            .iter()
            .any(|f| fs::read_link(base.join(f)).is_ok_and(|p| p.starts_with(path)))
        {
            return true;
        }
        if let Ok(fds) = fs::read_dir(base.join("fd")) {
            if fds
                .flatten()
                .any(|f| fs::read_link(f.path()).is_ok_and(|p| p.starts_with(path)))
            {
                return true;
            }
        }
    }
    false
}

fn check_folder(d: &Disk) -> Result<(), &'static str> {
    let path = &d.path;
    let m = fs::symlink_metadata(path).map_err(|_| "Folder missing")?;
    if d.partial
        || !m.is_dir()
        || path.canonicalize().ok().as_ref() != Some(path)
        || (m.dev(), m.ino()) != d.identity
        || !measure(path).is_some_and(|(bytes, partial, changed, age)| {
            !partial
                && bytes == d.bytes
                && (!(d.build || d.tool == "Cleanup") || changed == d.last_changed)
                && (d.tool != "Cleanup" || age == d.age)
        })
    {
        return Err("Folder changed or partially readable. Rescan first.");
    }
    if in_use(path) {
        return Err("A running process is using this folder.");
    }
    // Refuse mount points and nested mounts, including same-device bind mounts.
    let mounts = fs::read_to_string("/proc/self/mountinfo").map_err(|_| "Cannot check mounts")?;
    if mounts
        .lines()
        .filter_map(|l| l.split_whitespace().nth(4))
        .any(|m| {
            let decoded = m
                .replace(r"\040", " ")
                .replace(r"\011", "\t")
                .replace(r"\012", "\n")
                .replace(r"\134", r"\");
            Path::new(&decoded).starts_with(path)
        })
    {
        return Err("This folder contains a mounted filesystem.");
    }
    Ok(())
}

fn check_build(d: &Disk) -> Result<(), &'static str> {
    let path = &d.path;

    let root = path.parent().ok_or("Missing project")?;
    let marker = match d.kind.as_str() {
        "target" if root.join("Cargo.toml").is_file() => "CACHEDIR.TAG",
        "node_modules" if root.join("package.json").is_file() => ".bin",
        ".next" if root.join("package.json").is_file() => "cache",
        _ => return Err("Unverified output. Inspect manually."),
    };
    if !path.join(marker).exists()
        || path.file_name().and_then(|n| n.to_str()) != Some(&d.kind)
        || git(root, &["check-ignore", "--", &d.kind]).is_none()
        || git(root, &["ls-files", "--", &d.kind]).as_deref() != Some("")
    {
        return Err("Not a recognized, ignored, untracked build folder.");
    }
    let out = Command::new("find")
        .arg(path)
        .args(["-xdev", "-name", ".git", "-print", "-quit"])
        .output()
        .map_err(|_| "Cannot inspect folder")?;
    if !out.status.success() || !out.stdout.is_empty() {
        return Err("Nested repository or unreadable folder.");
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
pub enum Action {
    Trash,
    Cache,
    Checkout {
        head: String,
        changes: Vec<u8>,
        unique: u64,
        unmerged: u64,
        protected: bool,
    },
}
#[derive(Clone)]
pub struct Plan {
    pub disk: Disk,
    pub action: Action,
}
impl Plan {
    pub fn inspect(d: Disk) -> Result<Self, &'static str> {
        check_folder(&d)?;
        let action = if d.tool == "Cleanup" {
            cleanup::check(&d)?;
            Action::Trash
        } else if d.build {
            check_build(&d)?;
            Action::Trash
        } else if d.tool == "Shared" {
            let home = PathBuf::from(std::env::var_os("HOME").ok_or("Missing home directory")?);
            if !CACHES
                .iter()
                .any(|(_, kind, path)| *kind == d.kind && home.join(path) == d.path)
            {
                return Err("Unrecognized cache location.");
            }
            no_repositories(&d.path)?;
            Action::Cache
        } else if let Some(repo) = &d.repo {
            inspect_checkout(&d, repo)?
        } else {
            return Err("Protected application data.");
        };
        Ok(Self { disk: d, action })
    }
    pub fn execute(&self, delete_branch: bool) -> Result<(), &'static str> {
        let d = &self.disk;
        if Self::inspect(d.clone())?.action != self.action {
            return Err("Contents or Git state changed. Review again.");
        }
        match &self.action {
            Action::Trash => {
                if Command::new("gio")
                    .args(["trash", "--"])
                    .arg(&d.path)
                    .output()
                    .is_ok_and(|o| o.status.success())
                {
                    Ok(())
                } else {
                    Err("Could not move to Trash.")
                }
            }
            Action::Cache => {
                fs::remove_dir_all(&d.path).map_err(|_| "Could not clear every cache file. Rescan.")
            }
            Action::Checkout {
                head,
                protected,
                changes,
                ..
            } => {
                if *protected && delete_branch {
                    return Err("Protected branch.");
                }
                let repo = d.repo.as_ref().unwrap();
                let mut cmd = Command::new("git");
                cmd.arg("-C").arg(repo).args(["worktree", "remove"]);
                if !changes.is_empty() {
                    cmd.arg("--force");
                }
                if !cmd
                    .arg("--")
                    .arg(&d.path)
                    .output()
                    .is_ok_and(|o| o.status.success())
                {
                    return Err("Git could not remove the checkout. Branch kept.");
                }
                if delete_branch {
                    let reference = format!("refs/heads/{}", d.kind);
                    let free =
                        git(repo, &["worktree", "list", "--porcelain", "-z"]).is_some_and(|v| {
                            !v.split('\0').any(|l| l == format!("branch {reference}"))
                        });
                    if !free || git(repo, &["update-ref", "-d", &reference, head]).is_none() {
                        return Err("Checkout removed. Branch changed or in use, so it was kept.");
                    }
                }
                Ok(())
            }
        }
    }
}

fn no_repositories(path: &Path) -> Result<(), &'static str> {
    let out = Command::new("find")
        .arg(path)
        .args([
            "-xdev",
            "-mindepth",
            "1",
            "-name",
            ".git",
            "-print",
            "-quit",
        ])
        .output()
        .map_err(|_| "Cannot inspect folder")?;
    if !out.status.success() || !out.stdout.is_empty() {
        return Err("Nested Git repository or unreadable folder.");
    }
    Ok(())
}

fn inspect_checkout(d: &Disk, repo: &Path) -> Result<Action, &'static str> {
    let path = &d.path;
    if !path.join(".git").is_file()
        || path == repo
        || !repo.join(".git").is_dir()
        || repo.canonicalize().ok().as_deref() != Some(repo)
    {
        return Err("Not a linked worktree.");
    }
    let reference =
        git(path, &["symbolic-ref", "HEAD"]).ok_or("Detached HEAD. Keep for manual review.")?;
    let name = reference
        .trim_end()
        .strip_prefix("refs/heads/")
        .ok_or("Invalid branch.")?;
    let admin =
        git(path, &["rev-parse", "--absolute-git-dir"]).ok_or("Missing worktree metadata.")?;
    let admin = Path::new(admin.trim_end());
    if name != d.kind
        || admin.parent() != Some(repo.join(".git/worktrees").as_path())
        || fs::read_to_string(admin.join("gitdir"))
            .ok()
            .is_none_or(|v| Path::new(v.trim_end()) != path.join(".git"))
    {
        return Err("Checkout or branch changed.");
    }
    if [
        "locked",
        "rebase-merge",
        "rebase-apply",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
    ]
    .iter()
    .any(|f| admin.join(f).exists())
    {
        return Err("Worktree locked or a Git operation is in progress.");
    }
    if git(path, &["ls-files", "-v", "-z"]).is_none_or(|out| {
        out.split('\0')
            .any(|v| !v.is_empty() && !v.starts_with("H "))
    }) {
        return Err("Special Git index flags. Inspect manually.");
    }
    let nested = Command::new("find")
        .arg(path)
        .args([
            "-xdev",
            "-mindepth",
            "2",
            "-name",
            ".git",
            "-print",
            "-quit",
        ])
        .output()
        .map_err(|_| "Cannot inspect checkout")?;
    if !nested.status.success() || !nested.stdout.is_empty() {
        return Err("Nested repository or submodule. Inspect manually.");
    }
    let head = git(path, &["rev-parse", "HEAD"])
        .ok_or("Cannot read HEAD.")?
        .trim_end()
        .to_owned();
    if d.head.as_ref() != Some(&head) {
        return Err("Head changed. Rescan before review.");
    }
    let count = |args: &[&str]| {
        git(repo, args)
            .and_then(|s| s.trim().parse::<u64>().ok())
            .ok_or("Cannot count commits.")
    };
    let unique = count(&[
        "rev-list",
        "--count",
        &head,
        "--not",
        &format!("--exclude={name}"),
        "--branches",
        "--remotes",
        "--tags",
    ])?;
    let unmerged = count(&["rev-list", "--count", &head, "--not", "HEAD"])?;
    let changes = git(
        path,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--ignored",
            "--untracked-files=normal",
            "--no-renames",
            "--ignore-submodules=none",
        ],
    )
    .ok_or("Cannot inspect local files.")?
    .into_bytes();
    let protected = matches!(name, "main" | "master" | "dev" | "develop" | "trunk")
        || git(
            repo,
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        )
        .is_some_and(|r| r.trim_end() == format!("origin/{name}"));
    Ok(Action::Checkout {
        head,
        changes,
        unique,
        unmerged,
        protected,
    })
}

#[derive(PartialEq, Eq)]
pub struct TrashItem {
    pub entry: String,
    pub size: Option<u64>,
}
impl TrashItem {
    pub fn original(&self) -> &str {
        self.entry.split_once('\t').map_or(&self.entry, |(_, p)| p)
    }
}
fn local_target(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut chars = uri.strip_prefix("file://")?.bytes();
    let mut raw = Vec::new();
    while let Some(b) = chars.next() {
        raw.push(if b == b'%' {
            let hi = (chars.next()? as char).to_digit(16)?;
            let lo = (chars.next()? as char).to_digit(16)?;
            (hi * 16 + lo) as u8
        } else {
            b
        });
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(raw));
    path.is_absolute().then_some(path)
}

// Measure the actual trashed files, never the old paths where replacements may exist.
fn trash_sizes() -> std::collections::HashMap<String, u64> {
    use std::os::unix::ffi::OsStrExt;
    let mut sizes = std::collections::HashMap::new();
    let Ok(out) = Command::new("gio")
        .args(["list", "-u", "-a", "standard::target-uri", "trash:///"])
        .output()
    else {
        return sizes;
    };
    let listing = String::from_utf8_lossy(&out.stdout);
    let paths: Vec<_> = listing
        .lines()
        .filter_map(|line| {
            let (uri, rest) = line.split_once('\t')?;
            Some((
                uri,
                local_target(rest.split_once("standard::target-uri=")?.1)?,
            ))
        })
        .collect();
    for batch in paths.chunks(128) {
        let Ok(out) = Command::new("du")
            .args(["-sx", "-B1", "--null", "--"])
            .args(batch.iter().map(|(_, p)| p))
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            for (uri, p) in batch {
                if let Some((n, false, _, _)) = measure(p) {
                    sizes.insert(uri.to_string(), n);
                }
            }
            continue;
        }
        for line in out.stdout.split(|b| *b == 0) {
            let Some(tab) = line.iter().position(|b| *b == b'\t') else {
                continue;
            };
            if let Some((uri, _)) = batch
                .iter()
                .find(|(_, p)| p.as_os_str().as_bytes() == &line[tab + 1..])
                && let Ok(n) = String::from_utf8_lossy(&line[..tab]).parse()
            {
                sizes.insert(uri.to_string(), n);
            }
        }
    }
    sizes
}
// Let the desktop Trash backend handle mounted volumes and metadata.
pub fn trash_items() -> Result<Vec<TrashItem>, &'static str> {
    let out = Command::new("gio")
        .args(["trash", "--list"])
        .output()
        .map_err(|_| "Install GIO to view the Trash.")?;
    if !out.status.success() {
        return Err("Could not read the desktop Trash.");
    }
    let sizes = trash_sizes();
    let mut entries = String::from_utf8(out.stdout)
        .map_err(|_| "Some names could not be read. Open Trash to review them.")?
        .lines()
        .map(|entry| TrashItem {
            entry: entry.to_owned(),
            size: entry
                .split_once('\t')
                .and_then(|(uri, _)| sizes.get(uri).copied()),
        })
        .collect::<Vec<_>>();
    entries.sort_by(|a, b| b.size.cmp(&a.size).then(a.entry.cmp(&b.entry)));
    Ok(entries)
}

pub fn empty_trash(reviewed: &[TrashItem]) -> Result<(), &'static str> {
    if reviewed.is_empty() || trash_items()? != reviewed {
        return Err("The Trash changed. Check the updated list and try again.");
    }
    if !Command::new("gio")
        .args(["trash", "--empty"])
        .output()
        .is_ok_and(|o| o.status.success())
        || !trash_items()?.is_empty()
    {
        return Err("Some items could not be removed. Check the Trash again.");
    }
    Ok(())
}

// Read sizes only on expansion. Keep child totals out of the parent inventory.
pub fn breakdown(path: &Path) -> Vec<(String, u64)> {
    let mut rows = Vec::new();
    if path.canonicalize().ok().as_deref() != Some(path) {
        return rows;
    }
    let Ok(out) = Command::new("du")
        .args(["-x", "-B1", "-d1", "--null", "--"])
        .arg(path)
        .output()
    else {
        return rows;
    };
    if !out.status.success() {
        return rows;
    }
    for line in out.stdout.split(|b| *b == 0) {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let Some((size, dir)) = line.split_once('\t') else {
            continue;
        };
        let Ok(size) = size.parse::<u64>() else {
            continue;
        };
        if let Ok(child) = Path::new(dir).strip_prefix(path)
            && !child.as_os_str().is_empty()
        {
            rows.push((child.display().to_string(), size));
        } else if Path::new(dir) == path {
            let loose = size.saturating_sub(rows.iter().map(|(_, n)| *n).sum());
            if loose > 4096 {
                rows.push(("Files in this folder".into(), loose));
            }
        }
    }
    rows.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    rows.truncate(6);
    rows
}
