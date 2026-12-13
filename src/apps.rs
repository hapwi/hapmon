use super::*;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn window_close(win: &Value, data: &Value, process: Option<&Value>) -> El {
    let pid = &win["pid"];
    let shared: Vec<_> = data["windows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["pid"] == *pid)
        .collect();
    let target = json!({"single":true,"name":win["app"],"pid":pid,"start_ticks":process.map(|p|&p["start_ticks"]),"windows":[win],"shared":shared});
    row()
        .size(30., 30.)
        .center()
        .radius(7.)
        .child(design::icon("M6 6L18 18M18 6L6 18", SILVER, 15.))
        .role("button")
        .label(format!("Close {}", win["app"]))
        .focusable(true)
        .hover_fill(Color::srgb(0x423033))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            s.dash.stop = Some(target.clone())
        })
}

pub fn confirm(p: &Value) -> El {
    let app = p["windows"].is_array();
    let steam = p["steam"] == true;
    let force = p["force"] == true;
    let single = p["single"] == true;
    let end = p["end_process"] == true;
    let action = if end {
        "End process"
    } else if single {
        "Close window"
    } else if steam {
        if force {
            "Force quit Steam"
        } else {
            "End Steam"
        }
    } else if app {
        "Close windows"
    } else {
        "Stop server"
    };
    let detail = if end {
        let n = p["shared"].as_array().map_or(0, Vec::len);
        format!(
            "Ending this process affects {}. Unsaved work may be lost.",
            if n == 1 {
                "this window".into()
            } else {
                format!("the {n} windows listed below")
            }
        )
    } else if single {
        "Close just this window. The app may keep running in the background.".into()
    } else if steam {
        if force{"Immediately kill the Steam client and its web helpers. Unsynced saves and downloads may be lost. Games are not targeted directly."}else{"Send SIGTERM directly to the Steam client. Finish games and sync saves first. Use Force quit only if Steam is stuck."}.into()
    } else if app {
        format!(
            "Ask {} to close {} window(s). Save your work first. The app can keep running in the tray.",
            p["name"].as_str().unwrap_or("app"),
            p["windows"].as_array().unwrap().len()
        )
    } else {
        format!(
            "Stop {} (PID {})? Any pages using this server will disconnect. The project files stay on disk. Another app may restart the server.\n\n{}\n{}",
            p["project_name"]
                .as_str()
                .or(p["server"].as_str())
                .unwrap_or("this server"),
            p["pid"],
            p["project"].as_str().unwrap_or(""),
            addresses(p)
        )
    };
    let mut card = col()
        .w_full()
        .gap(14.)
        .child(label(format!("{action}?"), 18., 600., INK))
        .child(
            text(detail)
                .w_full()
                .wrap()
                .font(TextStyle::new(13., 450.))
                .color(Color::srgb(FAINT)),
        );
    if steam {
        card = card.child(design::toggle("Force quit (SIGKILL)", force).on_press(
            move |s: &mut State| {
                if let Some(target) = s.dash.stop.as_mut() {
                    target["force"] = Value::from(!force)
                }
            },
        ));
    }
    if single
        && p["start_ticks"].is_u64()
        && p["pid"]
            .as_u64()
            .is_some_and(|id| id > 1 && id != std::process::id() as u64)
    {
        card = card.child(design::toggle("End the whole process", end).on_press(
            move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                if let Some(target) = s.dash.stop.as_mut() {
                    target["end_process"] = Value::from(!end);
                }
            },
        ));
    }
    if let Some(wins) = p[if end { "shared" } else { "windows" }].as_array() {
        for win in wins {
            card = card.child(
                label(
                    format!(
                        "{} · Workspace {} · PID {}",
                        win["app"].as_str().unwrap_or(""),
                        win["workspace"].as_str().unwrap_or(""),
                        win["pid"]
                    ),
                    12.,
                    500.,
                    SKY,
                )
                .key(format!("affected-{}", win["address"])),
            )
        }
    }
    card = card.child(
        row()
            .gap(10.)
            .child(button("Cancel", false).on_press(|s: &mut State| s.dash.stop = None))
            .child(button(action, false).on_press(move |s: &mut State| {
                let Some(mut target) = s.dash.stop.take() else {
                    return;
                };
                if end {
                    target["windows"] = target["shared"].take();
                }
                s.dash.loading += 1;
                s.dash.status = "Sending request…".into();
                let tx = s.dash.tx.clone();
                thread::spawn(move || {
                    let result = if steam {
                        activity::end_steam(&target)
                    } else if app {
                        activity::request_quit(&target)
                    } else {
                        activity::stop(&target)
                    };
                    let message = match result {
                        Ok(()) if steam && force => "SIGKILL sent to Steam",
                        Ok(()) if steam => "SIGTERM sent to Steam",
                        Ok(()) if end => "Termination signal sent",
                        Ok(()) if app => "Close request sent",
                        Ok(()) => "SIGTERM sent",
                        Err(e) => e,
                    };
                    let _ = tx.send(dashboard::Update::Signal(message.into()));
                });
            })),
    );
    col()
        .min_h(0.)
        .grow(1.)
        .scroll(ScrollSpec::default())
        .child(card)
}
fn addresses(p: &Value) -> String {
    p["addresses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
fn worktree<'a>(s: &'a State, p: &Value) -> Option<&'a crate::storage::Disk> {
    let path = std::path::Path::new(p["project"].as_str()?);
    s.dash
        .disks
        .iter()
        .find(|d| d.repo.is_some() && d.path == path)
}

pub fn matches_server(s: &State, p: &Value) -> bool {
    activity::can_stop(p)
        && (s.dash.matches_process(p)
            || worktree(s, p).is_some_and(|d| s.dash.matches(&format!("{} {}", d.kind, d.subject))))
}

// A matching package name is a comparison hint. Each process keeps its own
// identity, folder and confirmation even when two projects use the same name.
pub fn server_list(s: &State, mut servers: Vec<&Value>, w: f32) -> El {
    servers.sort_by_key(|p| {
        (
            p["project_name"].as_str().unwrap_or_default(),
            p["pid"].as_u64(),
        )
    });
    let mut list = col().w_full().gap(8.);
    for group in servers
        .chunk_by(|a, b| a["project_name"].is_string() && a["project_name"] == b["project_name"])
    {
        let mut card = col()
            .w_full()
            .radius(9.)
            .clip_rounded(9.)
            .fill(Color::srgb(PANEL));
        let multiple = group.len() > 1;
        if multiple {
            let memory: u64 = group.iter().filter_map(|p| p["rss_kib"].as_u64()).sum();
            let title = group[0]["project_name"].as_str().unwrap_or_default();
            card = card.child(inset_row(
                row()
                    .h(36.)
                    .center_y()
                    .gap(10.)
                    .child(label(title, 14., 600., INK).w(0.).grow(1.))
                    .child(label(
                        format!(
                            "{} servers · {} memory",
                            group.len(),
                            dashboard::bytes(memory * 1024)
                        ),
                        12.,
                        500.,
                        SILVER,
                    )),
            ));
        }
        for p in group {
            if multiple {
                card = card.child(el().w_full().h(1.).fill(Color::srgb(LINE)));
            }
            card = card.child(
                server_row(s, p, w, multiple)
                    .key(format!("server-{}-{}", p["pid"], p["start_ticks"])),
            );
        }
        list = list.child(card);
    }
    list
}

fn server_row(s: &State, p: &Value, w: f32, multiple: bool) -> El {
    let project = p["project_name"]
        .as_str()
        .or_else(|| {
            p["project"]
                .as_str()
                .and_then(|path| path.rsplit('/').next())
        })
        .or(p["folder"].as_str())
        .unwrap_or("Local project");
    let path = p["project"].as_str().map(std::path::Path::new);
    let tree = worktree(s, p);
    let title = if let Some(tree) = tree {
        let repo = tree
            .repo
            .as_deref()
            .and_then(|r| r.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(project);
        format!("{repo} · {}", tree.kind)
    } else if multiple {
        path.and_then(|r| r.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(project)
            .to_owned()
    } else {
        project.to_owned()
    };
    let server = p["server"].as_str().unwrap_or("Server");
    let root = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let location = p["project"].as_str().and_then(|path| {
        let relative = std::path::Path::new(path)
            .strip_prefix(root.as_ref()?)
            .ok()?;
        [
            (
                ".local/share/tot/chat/backend-data/worktrees",
                "Tot worktree",
            ),
            (".t3/worktrees", "T3 worktree"),
            (".t3/scratch", "T3 scratch"),
            (".codex/worktrees", "Codex worktree"),
            (".cache", "Cache folder"),
            ("github", "GitHub folder"),
        ]
        .into_iter()
        .find_map(|(dir, label)| relative.starts_with(dir).then_some(label))
    });
    let owner = match (p["tool"].as_str(), location) {
        (Some(tool), Some(place)) if place.starts_with(tool) => place.to_owned(),
        (Some(tool), Some(place)) if w > 590. => format!("{tool} · {place}"),
        (tool, place) => tool.or(place).unwrap_or("Local").to_owned(),
    };
    let mut numbers: Vec<_> = p["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .collect();
    numbers.sort_unstable();
    let ports = match numbers.as_slice() {
        [] => String::new(),
        [port] => format!(":{port}"),
        [first, rest @ ..] => format!(":{first} +{}", rest.len()),
    };
    let age = match p["running_seconds"].as_u64() {
        Some(t) if t >= 86400 => format!("  ·  {}d {}h", t / 86400, t % 86400 / 3600),
        Some(t) if t >= 3600 => format!("  ·  {}h {}m", t / 3600, t % 3600 / 60),
        Some(t) if t < 60 => "  ·  <1m".into(),
        Some(t) => format!("  ·  {}m", t / 60),
        None => String::new(),
    };
    let mut line = row().gap(8.).h(62.).center_y().w_full();
    if w > 460. {
        line = line.child(design::icon(
            "M4 5H20V11H4ZM4 14H20V20H4ZM7 8H9M7 17H9",
            MINT,
            18.,
        ));
    }
    let mut info = col()
        .grow(1.)
        .w(0.)
        .gap(5.)
        .clip_rounded(0.)
        .child(
            row()
                .gap(8.)
                .center_y()
                .w_full()
                .child(label(ports, 13., 550., BLUE))
                .child(label(title, 14., 600., INK).w(0.).grow(1.)),
        )
        .child(label(
            format!("{owner}{age}  ·  {server}"),
            12.,
            450.,
            SILVER,
        ));
    if let Some(path) = p["project"].as_str() {
        let path = std::path::PathBuf::from(path);
        info = info
            .role("button")
            .focusable(true)
            .label(format!("Open project folder for {project}"))
            .hover_brightness(1.14)
            .on_press(move |_: &mut State| {
                let dir = path.clone();
                thread::spawn(move || {
                    if dir.is_absolute() && dir.is_dir() {
                        let _ = std::process::Command::new("xdg-open").arg(dir).status();
                    }
                });
            });
    }
    line = line.child(info);
    if w > 680.
        && let Some(dir) = path
    {
        let size: u64 = s
            .dash
            .disks
            .iter()
            .filter(|d| d.build && d.path.parent() == Some(dir))
            .map(|d| d.bytes)
            .sum();
        if size > 0 {
            let dir = dir.to_owned();
            line = line.child(
                row()
                    .h(30.)
                    .center_y()
                    .gap(6.)
                    .radius(6.)
                    .child(el().w(2.))
                    .child(label(
                        format!("Builds · {}", dashboard::bytes(size)),
                        12.,
                        500.,
                        BLUE,
                    ))
                    .child(el().w(2.))
                    .role("button")
                    .focusable(true)
                    .label("See project builds")
                    .hover_fill(Color::srgb(0x2a3038))
                    .on_press(move |s: &mut State| s.dash.show_builds(&dir)),
            );
        }
    }
    if w > 490. {
        line = line
            .child(label(usage(p, "cpu_percent"), 13., 500., SILVER).w(64.))
            .child(label(usage(p, "rss_kib"), 13., 500., SILVER).w(84.));
    }
    if activity::can_stop(p) {
        let target = p.clone();
        line = line.child(
            row()
                .w(if w > 490. { 88. } else { 58. })
                .child(space())
                .child(
                    button("Stop", false)
                        .on_press(move |s: &mut State| s.dash.stop = Some(target.clone())),
                ),
        );
    }
    inset_row(line)
}
#[derive(Default)]
struct Group<'a> {
    windows: Vec<&'a Value>,
    processes: Vec<&'a Value>,
}
pub fn view(s: &State, w: f32) -> El {
    let mut roots = HashMap::new();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let live = live_processes(&s.data);
    let pid = |p: &Value| p["pid"].as_u64().unwrap_or(0);
    for win in s.data["windows"].as_array().into_iter().flatten() {
        let id = pid(win);
        let Some(p) = live.get(&id) else { continue };
        if id == std::process::id() as u64 {
            continue;
        }
        let raw = p["name"].as_str().unwrap_or("");
        let title = match raw {
            "steam" | "steamwebhelper" => "Steam",
            "t3code" => "T3 Code",
            "electron" | "python" | "python3" | "node" => win["app"].as_str().unwrap_or(raw),
            _ => raw,
        };
        let name = roots.entry(id).or_insert_with(|| title.to_owned());
        groups.entry(name.clone()).or_default().windows.push(win);
    }
    for (&id, p) in &live {
        if p["name"] == "steam" {
            roots.insert(id, "Steam".to_string());
        }
    }
    for p in live.values() {
        let mut id = pid(p);
        let mut seen = HashSet::new();
        while id > 1 && seen.insert(id) {
            if let Some(name) = roots.get(&id) {
                groups.entry(name.clone()).or_default().processes.push(p);
                break;
            }
            let Some(parent) = live.get(&id) else { break };
            id = parent["ppid"].as_u64().unwrap_or(0);
        }
    }
    let mut list = col().w_full().gap(4.);
    let mut header = row()
        .w_full()
        .h(30.)
        .center_y()
        .gap(8.)
        .child(el().w(2.))
        .child(label("Running apps", 14., 600., INK).w(0.).grow(1.));
    if w > 460. {
        header = header
            .child(label("CPU", 12., 500., FAINT).w(64.))
            .child(label("Memory", 12., 500., FAINT).w(84.))
            .child(el().w(98.));
    }
    list = list.child(header);
    for (name, group) in groups {
        if !s.dash.matches(&name)
            && !group
                .processes
                .iter()
                .chain(group.windows.iter())
                .any(|p| s.dash.matches_process(p))
        {
            continue;
        }
        let cpu: f64 = group
            .processes
            .iter()
            .filter_map(|p| p["cpu_percent"].as_f64())
            .sum();
        let mem: u64 = group
            .processes
            .iter()
            .filter_map(|p| p["rss_kib"].as_u64())
            .sum();
        let steam = name == "Steam" && group.processes.iter().any(|p| p["name"] == "steam");
        let clients: Vec<_> = group
            .processes
            .iter()
            .filter(|p| steam && (p["name"] == "steam" || p["name"] == "steamwebhelper"))
            .map(|p| json!({"pid":p["pid"],"start_ticks":p["start_ticks"],"name":p["name"]}))
            .collect();
        let target = json!({"steam":steam,"clients":clients,"name":name,"windows":group.windows});
        let mut line = row().w_full().center_y().gap(8.).h(56.).child(
            col()
                .grow(1.)
                .w(0.)
                .gap(3.)
                .child(label(&name, 15., 600., INK))
                .child(label(
                    format!(
                        "{} {} · {} {}",
                        group.processes.len(),
                        if group.processes.len() == 1 {
                            "process"
                        } else {
                            "processes"
                        },
                        group.windows.len(),
                        if group.windows.len() == 1 {
                            "window"
                        } else {
                            "windows"
                        }
                    ),
                    12.,
                    450.,
                    FAINT,
                )),
        );
        if w > 460. {
            line = line
                .child(label(format!("{cpu:.1}%"), 13., 500., INK).w(64.))
                .child(label(dashboard::bytes(mem * 1024), 13., 500., SKY).w(84.))
        }
        let line = focus_row(line, group.windows.first().copied());
        list = list
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.)
                    .child(line.w(0.).grow(1.))
                    .child(
                        row()
                            .w(56.)
                            .padding(7.)
                            .radius(6.)
                            .center()
                            .child(if steam {
                                label("End", 13., 500., SILVER)
                            } else {
                                design::icon("M6 6L18 18M18 6L6 18", FAINT, 16.)
                            })
                            .role("button")
                            .focusable(true)
                            .label(format!("Close {name}"))
                            .hover_fill(Color::srgb(0x353034))
                            .on_press(move |s: &mut State| s.dash.stop = Some(target.clone())),
                    ),
            )
            .child(el().h(1.));
    }
    list = list
        .child(el().h(8.))
        .child(el().w_full().h(1.).fill(Color::srgb(LINE)))
        .child(el().h(8.))
        .child(inset_row(label("Development servers", 14., 600., INK)));
    let servers: Vec<_> = live
        .values()
        .copied()
        .filter(|p| matches_server(s, p))
        .collect();
    if servers.is_empty() {
        list = list.child(inset_row(label(
            "No matching development servers",
            13.,
            450.,
            FAINT,
        )))
    }
    if !servers.is_empty() {
        list = list.child(server_list(s, servers, w));
    }
    col()
        .key("apps")
        .clip_rounded(8.)
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .child(list)
}
