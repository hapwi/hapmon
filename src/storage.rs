use std::{
    collections::HashSet,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
};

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
}
fn git(dir: &Path, args: &[&str]) -> Option<String> {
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
fn measure(path: &Path) -> Option<(u64, bool)> {
    let out = Command::new("du")
        .args(["-sx", "-B1", "--"])
        .arg(path)
        .output()
        .ok()?;
    Some((
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()?
            .parse()
            .ok()?,
        !out.status.success(),
    ))
}
fn item(tool: &str, kind: &str, path: PathBuf) -> Option<Disk> {
    let m = path.symlink_metadata().ok()?;
    if !m.is_dir() || path.canonicalize().ok()? != path {
        return None;
    }
    let (bytes, partial) = measure(&path)?;
    Some(Disk {
        tool: tool.into(),
        kind: kind.into(),
        path,
        bytes,
        partial,
        repo: None,
        build: false,
        identity: (m.dev(), m.ino()),
        age: m.modified().ok()?.elapsed().unwrap_or_default().as_secs() / 86400,
    })
}
pub fn scan(mut emit: impl FnMut(Disk)) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };

    let mut projects = Vec::new();
    for (tool, kind, path) in [
        ("Codex", "App data", ".codex"),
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
        ("Shared", "npm cache", ".npm/_cacache"),
        ("Shared", "Bun cache", ".bun/install/cache"),
        ("Shared", "pnpm store", ".local/share/pnpm/store"),
        ("Shared", "Rust crates", ".cargo/registry"),
        ("Shared", "Browser builds", ".cache/ms-playwright"),
        ("Shared", "Python cache", ".cache/uv"),
    ] {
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

pub fn check(d: &Disk) -> Result<(), &'static str> {
    let path = &d.path;
    let m = fs::symlink_metadata(path).map_err(|_| "Folder missing")?;
    if d.partial
        || !m.is_dir()
        || path.canonicalize().ok().as_ref() != Some(path)
        || (m.dev(), m.ino()) != d.identity
        || measure(path) != Some((d.bytes, false))
    {
        return Err("Folder changed or partially readable. Rescan first.");
    }
    if in_use(path) {
        return Err("A running process is using this folder.");
    }
    if d.build {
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
    } else if let Some(repo) = &d.repo {
        if git(path, &["ls-files", "-v", "-z"]).is_none_or(|out| {
            out.split('\0')
                .any(|v| !v.is_empty() && !v.starts_with("H "))
        }) {
            return Err("Special index flags detected. Inspect manually.");
        }
        let branch = git(path, &["symbolic-ref", "--short", "HEAD"])
            .ok_or("Detached worktree. Keep for manual review.")?;
        if branch.trim_end() != d.kind
            || git(
                path,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )
            .is_none_or(|v| Path::new(v.trim_end()) != repo.join(".git"))
        {
            return Err("Branch or repository changed.");
        }
        let admin = git(path, &["rev-parse", "--absolute-git-dir"])
            .ok_or("Cannot read worktree metadata")?;
        if Path::new(admin.trim_end()).join("locked").exists() {
            return Err("Locked worktree.");
        }
        if git(
            path,
            &[
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignored",
                "--ignore-submodules=none",
            ],
        )
        .as_deref()
            != Some("")
        {
            return Err("Modified, untracked or ignored files present.");
        }
        let head = git(path, &["rev-parse", "HEAD"]).ok_or("Cannot read HEAD")?;
        if git(
            repo,
            &["merge-base", "--is-ancestor", head.trim_end(), "HEAD"],
        )
        .is_none()
        {
            return Err("Not merged into the main checkout’s current HEAD.");
        }
    } else {
        return Err("Protected data. Inspect manually.");
    }
    Ok(())
}

pub fn cleanup(d: &Disk) -> Result<(), &'static str> {
    check(d)?;
    let result = if d.build {
        Command::new("gio")
            .args(["trash", "--"])
            .arg(&d.path)
            .output()
    } else {
        Command::new("git")
            .arg("-C")
            .arg(d.repo.as_ref().unwrap())
            .args(["worktree", "remove", "--"])
            .arg(&d.path)
            .output()
    };
    if result.is_ok_and(|o| o.status.success()) {
        Ok(())
    } else {
        Err("Cleanup failed. Inspect the folder and rescan.")
    }
}
