use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    process::Command,
};

fn provider(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "codex" | "codex-code-mode" | "codex-app-serve" => "Codex",
        "claude" | "claude-code" => "Claude",
        "chatgpt" => "ChatGPT",
        "cursor" | "cursor-agent" => "Cursor",
        "gemini" | "gemini-cli" => "Gemini",
        "t3code" | "t3-code" => "T3 Code",
        "tot" | "tot-desktop" => "Tot",
        "opencode" | "opencode-browse" => "OpenCode",
        "copilot" | "copilot-cli" => "Copilot",
        "ollama" => "Ollama",
        "lm studio" | "lm-studio" | "lms" => "LM Studio",
        "llama-server" | "llama-cli" => "llama.cpp",
        "aider" => "Aider",
        "goose" => "Goose",
        "windsurf" => "Windsurf",
        "kiro" => "Kiro",
        "antigravity" => "Antigravity",
        "qwen" => "Qwen",
        "kimi" => "Kimi",
        "droid" => "Droid",
        _ => return None,
    })
}

fn detect(pid: u32, name: &str) -> Option<&'static str> {
    if let Some(tool) = provider(name) {
        return Some(tool);
    }
    if !matches!(
        name,
        "node" | "node-MainThread" | "bun" | "python" | "python3" | "deno"
    ) {
        return None;
    }
    // Only match the entrypoint, never collect prompts or full command lines.
    let bytes = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let entry = std::str::from_utf8(bytes.split(|b| *b == 0).nth(1)?).ok()?;
    for (pattern, tool) in [
        ("@anthropic-ai/claude-code/", "Claude"),
        ("@google/gemini-cli/", "Gemini"),
        ("@openai/codex/", "Codex"),
        ("@github/copilot/", "Copilot"),
        ("opencode-ai/", "OpenCode"),
    ] {
        if entry.contains(pattern) {
            return Some(tool);
        }
    }
    provider(entry.rsplit('/').next()?.trim_end_matches(".js"))
}

pub fn annotate(processes: &mut [Value]) {
    let mut parents = HashMap::new();
    let mut tools = HashMap::new();
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let mut ports = listeners();
    for p in processes.iter() {
        let pid = p["pid"].as_u64().unwrap() as u32;
        parents.insert(pid, p["ppid"].as_u64().unwrap() as u32);
        if let Some(tool) = detect(pid, p["name"].as_str().unwrap()) {
            tools.insert(pid, tool);
        }
    }
    for p in processes {
        let pid = p["pid"].as_u64().unwrap() as u32;
        let mut cursor = pid;
        let mut seen = HashSet::new();
        while seen.insert(cursor) {
            if let Some(tool) = tools.get(&cursor) {
                p["tool"] = Value::from(*tool);
                p["inherited"] = Value::from(cursor != pid);
                break;
            }
            let Some(parent) = parents.get(&cursor) else {
                break;
            };
            cursor = *parent;
        }
        if let Some(list) = ports.remove(&pid) {
            let numbers: HashSet<u16> = list
                .iter()
                .filter_map(|a| a.rsplit(':').next()?.parse().ok())
                .collect();
            p["ports"] = Value::from(numbers.into_iter().collect::<Vec<_>>());
            p["addresses"] = Value::from(list);
            identify(p, pid);
        }
        if !p["tool"].is_null() || !p["ports"].is_null() {
            if let Ok(dir) = fs::read_link(format!("/proc/{pid}/cwd")) {
                if dir.starts_with("/proc")
                    || dir.starts_with("/sys")
                    || home.as_ref() == Some(&dir)
                {
                    continue;
                }
                if p["project"].is_null() && dir.join(".git").exists() {
                    p["workspace"] = Value::from(dir.to_string_lossy().to_string());
                }
                if let Some(name) = dir.file_name() {
                    p["folder"] = Value::from(name.to_string_lossy().to_string())
                }
            }
        }
    }
}

fn listeners() -> BTreeMap<u32, Vec<String>> {
    let mut ports = BTreeMap::<u32, Vec<String>>::new();
    let Ok(out) = Command::new("ss").arg("-Hltnp").output() else {
        return ports;
    };
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some(address) = line.split_whitespace().nth(3) else {
            continue;
        };
        for field in line.split("pid=").skip(1) {
            if let Some(pid) = field.split(',').next().and_then(|x| x.parse::<u32>().ok()) {
                ports.entry(pid).or_default().push(address.to_owned());
            }
        }
    }
    for values in ports.values_mut() {
        values.sort();
        values.dedup()
    }
    ports
}
fn identify(p: &mut Value, pid: u32) {
    let Ok(dir) = fs::read_link(format!("/proc/{pid}/cwd")) else {
        return;
    };
    let project = dir.ancestors().find(|parent| {
        [
            "package.json",
            "Cargo.toml",
            "pyproject.toml",
            "go.mod",
            ".git",
            "manage.py",
        ]
        .iter()
        .any(|m| parent.join(m).exists())
    });
    if let Some(path) = project {
        p["project"] = Value::from(path.to_string_lossy().to_string());
    }
    let args = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let tokens: Vec<_> = args
        .split(|b| *b == 0)
        .take(10)
        .filter_map(|v| std::str::from_utf8(v).ok())
        .map(|v| v.rsplit('/').next().unwrap_or(""))
        .collect();
    let has = |v: &str| tokens.contains(&v);
    let name = p["name"].as_str().unwrap_or("");
    let kind = if has("vite") || has("vite.js") {
        "Vite"
    } else if name.starts_with("next-server") || has("next") {
        "Next.js"
    } else if has("http.server") {
        "Python HTTP server"
    } else if has("uvicorn") {
        "Uvicorn"
    } else if has("manage.py") && has("runserver") {
        "Django dev server"
    } else if has("webpack-dev-server") {
        "Webpack dev server"
    } else if has("dev") && project.is_some() {
        "Likely dev server"
    } else if name.starts_with("node") {
        "Node.js listener"
    } else if name == "bun" {
        "Bun listener"
    } else {
        "TCP listener"
    };
    use std::os::unix::fs::MetadataExt;
    p["owned"] = Value::from(
        fs::metadata(format!("/proc/{pid}"))
            .is_ok_and(|m| m.uid() == rustix::process::getuid().as_raw()),
    );
    p["server"] = Value::from(kind);
    if can_stop(p)
        && let Some(path) = project
    {
        // Only retain the display name. Never run project scripts to identify a server.
        let file = path.join("package.json");
        if file
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 262144)
            && let Ok(data) = fs::read(file)
            && let Ok(manifest) = serde_json::from_slice::<Value>(&data)
            && let Some(name) = manifest["name"].as_str()
            && !name.is_empty()
            && name.len() <= 128
            && !name.chars().any(char::is_control)
        {
            p["project_name"] = Value::from(name);
        }
    }
}
fn verified_process(p: &Value) -> Result<(rustix::fd::OwnedFd, u32), &'static str> {
    use rustix::process::{Pid, PidfdFlags, getuid, pidfd_open};
    use std::os::unix::fs::MetadataExt;
    let id = p["pid"]
        .as_u64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n > 1 && *n as u32 != std::process::id())
        .ok_or("Invalid PID")?;
    let fd = pidfd_open(Pid::from_raw(id).ok_or("Invalid PID")?, PidfdFlags::empty())
        .map_err(|_| "Process exited or pidfd unavailable")?;
    let base = format!("/proc/{id}");
    if fs::metadata(&base).map_err(|_| "Process exited")?.uid() != getuid().as_raw() {
        return Err("Only your own processes can be stopped");
    }
    let stat = fs::read_to_string(format!("{base}/stat")).map_err(|_| "Process exited")?;
    let start = stat
        .rsplit_once(") ")
        .and_then(|(_, fields)| fields.split_whitespace().nth(19)?.parse::<u64>().ok())
        .ok_or("Cannot verify process")?;
    if p["start_ticks"] != start {
        return Err("The process changed. Review again.");
    }
    Ok((fd, id as u32))
}
pub fn stop(p: &Value) -> Result<(), &'static str> {
    use rustix::process::{Signal, pidfd_send_signal};
    let (fd, id) = verified_process(p)?;
    let addresses = listeners().remove(&id).ok_or("No longer listening")?;
    if p["addresses"] != Value::from(addresses) {
        return Err("Process or ports changed. Review again");
    }
    let mut current = serde_json::json!({"name":p["name"],"addresses":p["addresses"]});
    identify(&mut current, id);
    if !can_stop(&current) || current["server"] != p["server"] || current["project"] != p["project"]
    {
        return Err("Server identity changed");
    }
    pidfd_send_signal(fd, Signal::TERM).map_err(|_| "Could not send SIGTERM")
}

pub fn can_stop(p: &Value) -> bool {
    matches!(
        p["server"].as_str(),
        Some(
            "Vite"
                | "Next.js"
                | "Python HTTP server"
                | "Uvicorn"
                | "Django dev server"
                | "Webpack dev server"
                | "Likely dev server"
        )
    ) && p["owned"] == true
        && p["addresses"].is_array()
}

pub fn end_steam(target: &Value) -> Result<(), &'static str> {
    use rustix::process::{Pid, PidfdFlags, Signal, getuid, pidfd_open, pidfd_send_signal};
    use std::os::unix::fs::MetadataExt;
    let force = target["force"] == true;
    let mut handles = vec![];
    let mut has_client = false;
    for p in target["clients"].as_array().ok_or("No Steam processes")? {
        let Some(name @ ("steam" | "steamwebhelper")) = p["name"].as_str() else {
            continue;
        };
        if !force && name != "steam" {
            continue;
        }
        let Some(id) = p["pid"]
            .as_u64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 1 && *n as u32 != std::process::id())
        else {
            continue;
        };
        let Ok(fd) = pidfd_open(Pid::from_raw(id).unwrap(), PidfdFlags::empty()) else {
            continue;
        };
        let base = format!("/proc/{id}");
        if !fs::metadata(&base).is_ok_and(|m| m.uid() == getuid().as_raw()) {
            continue;
        }
        let Ok(exe) = fs::read_link(format!("{base}/exe")) else {
            continue;
        };
        if exe.file_name().and_then(|f| f.to_str()) != Some(name) {
            continue;
        }
        let Ok(stat) = fs::read_to_string(format!("{base}/stat")) else {
            continue;
        };
        let ticks = stat
            .rsplit_once(") ")
            .and_then(|(_, fields)| fields.split_whitespace().nth(19)?.parse::<u64>().ok());
        if ticks.is_none_or(|t| p["start_ticks"] != t) {
            continue;
        }
        has_client |= name == "steam";
        handles.push(fd);
    }
    if !has_client {
        return Err("Steam exited or changed. Refresh and try again.");
    }
    let signal = if force { Signal::KILL } else { Signal::TERM };
    for fd in handles {
        if let Err(e) = pidfd_send_signal(fd, signal) {
            if e != rustix::io::Errno::SRCH {
                return Err("Could not signal every Steam process");
            }
        }
    }
    Ok(())
}

pub fn request_quit(target: &Value) -> Result<(), &'static str> {
    let out = Command::new("hyprctl")
        .args(["-j", "clients"])
        .output()
        .map_err(|_| "Hyprland unavailable")?;
    let current: Vec<Value> =
        serde_json::from_slice(&out.stdout).map_err(|_| "Cannot verify app windows")?;
    let windows = target["windows"].as_array().ok_or("No windows")?;
    if windows.is_empty() {
        return Err("No windows");
    }
    if target["end_process"] == true {
        let (fd, id) = verified_process(target)?;
        let mapped: Vec<_> = current
            .iter()
            .filter(|v| v["mapped"] == true && v["pid"] == id)
            .collect();
        if mapped.len() != windows.len()
            || !windows.iter().all(|win| {
                mapped
                    .iter()
                    .any(|v| v["address"] == win["address"] && v["class"] == win["app"])
            })
        {
            return Err("The app’s windows changed. Review again.");
        }
        return rustix::process::pidfd_send_signal(fd, rustix::process::Signal::TERM)
            .map_err(|_| "Could not end this process.");
    }
    for win in windows {
        let address = win["address"].as_str().ok_or("Window unavailable")?;
        if !address
            .strip_prefix("0x")
            .is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_hexdigit()))
            || !current.iter().any(|v| {
                v["address"] == address
                    && v["pid"] == win["pid"]
                    && v["class"] == win["app"]
                    && v["mapped"] == true
            })
        {
            return Err("Window changed. Check the app again.");
        }
        let command = format!(r#"hl.dsp.window.close({{window="address:{address}"}})"#);
        if !Command::new("hyprctl")
            .args(["dispatch", &command])
            .output()
            .is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"ok"))
        {
            return Err("Window close request failed");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_only_the_reviewed_listener() {
        use std::{thread::sleep, time::Duration};
        let mut child = Command::new("python3")
            .args(["-m", "http.server", "0", "--bind", "127.0.0.1"])
            .spawn()
            .unwrap();
        let pid = child.id();
        let result = std::panic::catch_unwind(|| {
            for _ in 0..40 {
                if listeners().contains_key(&pid) {
                    break;
                }
                sleep(Duration::from_millis(50));
            }
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            let ticks = stat
                .rsplit_once(") ")
                .unwrap()
                .1
                .split_whitespace()
                .nth(19)
                .unwrap()
                .parse::<u64>()
                .unwrap();
            let mut sample = [
                serde_json::json!({"pid":pid,"ppid":std::process::id(),"name":"python3","start_ticks":ticks}),
            ];
            annotate(&mut sample);
            let server = &sample[0];
            assert!(can_stop(server));
            let mut stale = server.clone();
            stale["start_ticks"] = Value::from(ticks + 1);
            assert!(stop(&stale).is_err());
            assert!(listeners().contains_key(&pid));
            stop(server).unwrap();
            for _ in 0..40 {
                if !listeners().contains_key(&pid) {
                    return;
                }
                sleep(Duration::from_millis(50));
            }
            panic!("test listener stayed up");
        });
        let _ = child.kill();
        let _ = child.wait();
        result.unwrap();
    }
}
