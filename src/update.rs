use serde_json::Value;
use std::{os::unix::process::CommandExt, path::PathBuf, process::Command, sync::mpsc, thread};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/hapwi/hapmon/releases/latest";
const ARCHIVE: &str = "hapmon-linux-x86_64.tar.gz";

// Hapmon publishes stable releases as vMAJOR.MINOR.PATCH.
fn version(text: &str) -> Result<[u64; 3], &'static str> {
    let mut parts = text.split('.');
    let mut result = [0; 3];
    for part in &mut result {
        let field = parts.next().ok_or("Incomplete release version")?;
        *part = field.parse().map_err(|_| "Invalid release version")?;
        if part.to_string() != field {
            return Err("Invalid release version");
        }
    }
    if parts.next().is_some() {
        return Err("Unexpected release version");
    }
    Ok(result)
}

#[derive(Clone)]
pub struct Release {
    pub version: String,
    digest: String,
}

fn latest_release() -> Result<Option<Release>, &'static str> {
    let output = Command::new("curl")
        .args(["-qfsS", "--max-time", "20", "--retry", "2", LATEST])
        .output()
        .map_err(|_| "Could not run curl")?;
    if !output.status.success() {
        return Err("Could not check GitHub for updates. Try again later.");
    }
    let release: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid GitHub response")?;
    let latest = release["tag_name"]
        .as_str()
        .and_then(|t| t.strip_prefix('v'))
        .ok_or("Missing release tag")?;
    if version(latest)? <= version(CURRENT)? {
        return Ok(None);
    }
    if !cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        return Err("No prebuilt package for this platform. Update from source.");
    }
    let digest = release["assets"]
        .as_array()
        .and_then(|assets| assets.iter().find(|a| a["name"] == ARCHIVE))
        .and_then(|asset| asset["digest"].as_str())
        .and_then(|hash| hash.strip_prefix("sha256:"))
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("No verified Linux package is available for this release.")?;
    Ok(Some(Release {
        version: latest.into(),
        digest: digest.into(),
    }))
}

fn installed() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/hapmon"))
}

fn package(release: &Release, action: &str) -> Result<(), &'static str> {
    let latest = &release.version;
    if action == "install"
        && let Some(path) = installed().filter(|p| p.is_file())
    {
        let out = Command::new(path)
            .arg("--version")
            .output()
            .map_err(|_| "Cannot check the installed version.")?;
        let text = String::from_utf8_lossy(&out.stdout);
        let current = text
            .trim()
            .strip_prefix("hapmon ")
            .ok_or("Cannot identify installed Hapmon.")?;
        if version(current)? >= version(latest)? {
            return Ok(());
        }
    }
    let url = format!("https://github.com/hapwi/hapmon/releases/download/v{latest}/{ARCHIVE}");
    let status = Command::new("sh")
        .args([
            "-c",
            include_str!("../scripts/update.sh"),
            "hapmon-update",
            &url,
            &release.digest,
            latest,
            action,
        ])
        .status()
        .map_err(|_| "Could not start the updater")?;
    if !status.success() {
        return Err("Update failed. Check the messages above.");
    }
    Ok(())
}

pub fn run() -> Result<(), &'static str> {
    let check = match std::env::args().skip(2).collect::<Vec<_>>().as_slice() {
        [] => false,
        [arg] if arg == "--check" => true,
        _ => return Err("Usage: hapmon update [--check]"),
    };
    let Some(release) = latest_release()? else {
        println!("Hapmon {CURRENT} is up to date.");
        return Ok(());
    };
    println!(
        "Hapmon {} is available. Installed version: {CURRENT}.",
        release.version
    );
    if check {
        println!("Run hapmon update to install it.");
    } else {
        package(&release, "install")?;
        println!(
            "Updated to Hapmon {}. Reopen Hapmon if it is running.",
            release.version
        );
    }
    Ok(())
}

pub enum Phase {
    Idle,
    Checking,
    Downloading,
    Ready(Release),
    Installing,
    Restart,
    Failed,
}
pub struct Updater {
    pub phase: Phase,
    pub hovered: bool,
    pub current: bool,
    manual: bool,
    background: bool,
    clear_at: f64,
    next: f64,
    tx: mpsc::Sender<Phase>,
    rx: mpsc::Receiver<Phase>,
}
impl Updater {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let enabled = std::env::var_os("HAPMON_NO_UPDATE").is_none()
            && installed().is_some_and(|p| std::env::current_exe().ok().as_ref() == Some(&p));
        Self {
            phase: Phase::Idle,
            hovered: false,
            current: false,
            manual: false,
            background: enabled,
            clear_at: f64::INFINITY,
            next: if enabled { 2. } else { f64::INFINITY },
            tx,
            rx,
        }
    }
    fn check(&mut self) {
        self.current = false;
        self.clear_at = f64::INFINITY;
        self.phase = Phase::Checking;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let phase = match latest_release() {
                Ok(None) => Phase::Idle,
                Err(_) => Phase::Failed,
                Ok(Some(r)) => {
                    let _ = tx.send(Phase::Downloading);
                    if package(&r, "stage").is_ok() {
                        Phase::Ready(r)
                    } else {
                        Phase::Failed
                    }
                }
            };
            let _ = tx.send(phase);
        });
    }
    pub fn press(&mut self) {
        match &self.phase {
            Phase::Idle | Phase::Failed => {
                self.manual = true;
                self.check();
            }
            Phase::Ready(r) => {
                let r = r.clone();
                self.phase = Phase::Installing;
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let _ = tx.send(if package(&r, "install").is_ok() {
                        Phase::Restart
                    } else {
                        Phase::Failed
                    });
                });
            }
            _ => {}
        }
    }
    pub fn poll(&mut self, t: f64, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        while let Ok(phase) = self.rx.try_recv() {
            if self.manual && matches!(phase, Phase::Idle) {
                self.current = true;
                self.clear_at = t + 5.;
            }
            self.manual = false;
            self.phase = phase;
            changed = true;
            self.next = t + if !self.background {
                f64::INFINITY
            } else if matches!(self.phase, Phase::Failed) {
                1800.
            } else {
                21600.
            };
        }
        if self.current {
            if t >= self.clear_at {
                self.current = false;
                changed = true;
            } else {
                tx.wake_after(std::time::Duration::from_secs_f64(self.clear_at - t));
            }
        }
        if matches!(self.phase, Phase::Restart) {
            if let Some(path) = installed() {
                let err = Command::new(path).exec();
                eprintln!("Could not reopen Hapmon: {err}");
            }
            self.phase = Phase::Failed;
        }
        if matches!(self.phase, Phase::Idle | Phase::Failed) && t >= self.next {
            self.check();
            changed = true;
        }
        if matches!(
            self.phase,
            Phase::Checking | Phase::Downloading | Phase::Installing
        ) {
            tx.wake_after(std::time::Duration::from_millis(250));
        } else if self.next.is_finite() && self.next > t {
            tx.wake_after(std::time::Duration::from_secs_f64(self.next - t));
        }
        changed
    }
}
