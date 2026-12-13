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
    let mut ports: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
    if let Ok(out) = Command::new("ss").arg("-Hltnp").output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let Some(port) = line
                .split_whitespace()
                .nth(3)
                .and_then(|a| a.rsplit(':').next()?.parse::<u16>().ok())
            else {
                continue;
            };
            for field in line.split("pid=").skip(1) {
                if let Some(pid) = field.split(',').next().and_then(|x| x.parse::<u32>().ok()) {
                    let list = ports.entry(pid).or_default();
                    if !list.contains(&port) {
                        list.push(port)
                    }
                }
            }
        }
    }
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
            p["ports"] = Value::from(list)
        }
        if !p["tool"].is_null() || !p["ports"].is_null() {
            if let Ok(dir) = fs::read_link(format!("/proc/{pid}/cwd")) {
                if let Some(name) = dir.file_name() {
                    p["folder"] = Value::from(name.to_string_lossy().to_string())
                }
            }
        }
    }
}
