use serde_json::Value;
use std::process::Command;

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

pub fn run() -> Result<(), &'static str> {
    let check = match std::env::args().skip(2).collect::<Vec<_>>().as_slice() {
        [] => false,
        [arg] if arg == "--check" => true,
        _ => return Err("Usage: hapmon update [--check]"),
    };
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
        println!("Hapmon {CURRENT} is up to date.");
        return Ok(());
    }
    println!("Hapmon {latest} is available. Installed version: {CURRENT}.");
    if check {
        println!("Run hapmon update to install it.");
        return Ok(());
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
    let url = format!("https://github.com/hapwi/hapmon/releases/download/v{latest}/{ARCHIVE}");
    let status = Command::new("sh")
        .args([
            "-c",
            include_str!("../scripts/update.sh"),
            "hapmon-update",
            &url,
            digest,
            latest,
        ])
        .status()
        .map_err(|_| "Could not start the updater")?;
    if !status.success() {
        return Err("Update failed. Check the messages above.");
    }
    println!("Updated to Hapmon {latest}. Reopen Hapmon if it is running.");
    Ok(())
}
