// Only these browser profiles and their known preview partitions may be cleaned.
use super::*;

const PROFILES: &[(&str, &str)] = &[
    ("Codex", ".cache/Codex/Default"),
    ("T3 Code", ".config/t3code"),
    ("T3 Code", ".config/t3code-v2"),
    ("Tot", ".config/tot-desktop"),
];
const TYPES: &[(&str, &str, &str)] = &[
    ("Cache", "Web cache", "Cache_Data/index"),
    ("Code Cache", "Code cache", "js/index"),
    ("GPUCache", "Graphics cache", "index"),
];

fn candidates(home: &Path, mut visit: impl FnMut(PathBuf, &str, &str, &Path)) {
    for &(app, root) in PROFILES {
        let profile = home.join(root);
        let mut add = |dir: &Path, prefix: &str| {
            for &(name, label, marker) in TYPES {
                visit(
                    dir.join(name),
                    &format!("{app} · {prefix}{label}"),
                    marker,
                    &profile,
                );
            }
        };
        add(&profile, "");
        let partitions = profile.join("Partitions");
        if partitions.canonicalize().ok().as_ref() != Some(&partitions) {
            continue;
        }
        for entry in fs::read_dir(partitions).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let known = match app {
                "T3 Code" => name
                    .strip_prefix("t3code-preview-")
                    .is_some_and(|id| id.len() == 20 && id.bytes().all(|b| b.is_ascii_hexdigit())),
                "Tot" => name == "tot-project-preview",
                "Codex" => name == "codex-browser-app",
                _ => false,
            };
            if known && entry.file_type().is_ok_and(|t| t.is_dir()) {
                add(&entry.path(), "Preview · ");
            }
        }
    }
}

pub(super) fn scan(home: &Path, mut emit: impl FnMut(Disk)) {
    candidates(home, |path, label, marker, _| {
        if path.join(marker).is_file()
            && let Some(d) = item("Cleanup", label, path)
        {
            emit(d);
        }
    });
}

pub(super) fn check(d: &Disk) -> Result<(), &'static str> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("Missing home directory")?);
    let mut profile = None;
    candidates(&home, |path, label, marker, root| {
        if path == d.path && label == d.kind && path.join(marker).is_file() {
            profile = Some(root.to_owned());
        }
    });
    let root = profile.ok_or("Unrecognized browser cache.")?;
    if in_use(&root)
        || (root == home.join(".cache/Codex/Default") && in_use(&home.join(".config/Codex")))
    {
        return Err("Close the app using this profile and try again.");
    }
    // Accept only Chromium cache layouts. A document, link, repository or
    // unknown format makes the entire directory ineligible, even on manual review.
    let out = Command::new("find").arg(&d.path)
        .args(["-xdev", "-mindepth", "1", "-regextype", "posix-extended",
               "!", "(", "(", "-type", "d", "-regex",
               ".*/(Cache_Data|No_Vary_Search|index-dir|js|wasm|electron-preload)", ")",
               "-o", "(", "-type", "f", "-regex",
               r".*/(index|the-real-index|[a-f0-9]{16}_[0-9s]|[A-F0-9-]{64,}\.cache|data_[0-9]+|f_[a-f0-9]+|journal\.baj|snapshot\.baf)", ")",
               ")", "-print", "-quit"])
        .output().map_err(|_| "Cannot check cache contents.")?;
    if !out.status.success() || !out.stdout.is_empty() {
        return Err("Unexpected files or unreadable cache. Inspect manually.");
    }
    Ok(())
}

fn setting() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state/hapmon/auto-cache-v1"))
}

pub fn enabled() -> bool {
    setting().is_some_and(|p| fs::read_to_string(p).as_deref().ok() == Some("trash-after-30-days"))
}

pub fn set_enabled(on: bool) -> std::io::Result<()> {
    use std::io::Write;
    let path = setting().ok_or(std::io::ErrorKind::NotFound)?;
    if on {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::File::create_new(path)?.write_all(b"trash-after-30-days")
    } else {
        fs::remove_file(path)
    }
}

pub fn old(d: &Disk) -> bool {
    d.tool == "Cleanup" && !d.partial && d.age >= 30
}

// Called only after a complete scan. Never reuse a manual selection for automation.
pub fn automatic(d: Disk) -> Result<(), &'static str> {
    if !enabled() || !old(&d) {
        return Err("Auto cleanup is off or this cache is recent.");
    }
    let plan = Plan::inspect(d)?;
    if plan.action != Action::Trash || !enabled() {
        return Err("Skipped automatic cleanup.");
    }
    plan.execute(false)
}
