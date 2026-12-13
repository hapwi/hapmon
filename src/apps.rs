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
            "Send SIGTERM to {} (PID {}). This stops all ports owned by this process. A supervisor may restart it.\n\n{}\n{}",
            p["name"].as_str().unwrap_or("server"),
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
pub fn server_row(p: &Value, w: f32) -> El {
    let project = p["project"]
        .as_str()
        .and_then(|p| p.rsplit('/').next())
        .or(p["folder"].as_str())
        .unwrap_or("Unknown folder");
    let title = format!(
        "{} · {}",
        project,
        p["server"].as_str().unwrap_or("TCP listener")
    );
    let mut line = row().gap(8.).h(78.).center_y().w_full().child(
        col()
            .grow(1.)
            .w(0.)
            .gap(3.)
            .child(label(title, 14., 550., INK))
            .child(label(addresses(p), 12., 500., ACCENT))
            .child(label(
                format!("{} · PID {}", p["name"].as_str().unwrap_or(""), p["pid"]),
                12.,
                450.,
                FAINT,
            )),
    );
    if w > 490. {
        line = line
            .child(label(usage(p, "cpu_percent"), 13., 500., INK).w(62.))
            .child(label(usage(p, "rss_kib"), 13., 500., SKY).w(80.))
    }
    if activity::can_stop(p) {
        let target = p.clone();
        line = line.child(
            button("Stop", false).on_press(move |s: &mut State| s.dash.stop = Some(target.clone())),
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
            .child(label("CPU", 12., 500., FAINT).w(62.))
            .child(label("Memory", 12., 500., FAINT).w(86.))
            .child(el().w(73.));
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
        let mut line = row().w_full().center_y().gap(8.).h(60.).child(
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
                .child(label(format!("{cpu:.1}%"), 13., 500., INK).w(62.))
                .child(label(format!("{:.0} MiB", mem as f64 / 1024.), 13., 500., SKY).w(86.))
        }
        let line = focus_row(line, group.windows.first().copied());
        list = list
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.)
                    .child(line.w(0.).grow(1.))
                    .child(
                        row()
                            .padding(7.)
                            .radius(6.)
                            .center()
                            .child(if steam {
                                label("End Steam", 13., 500., SILVER)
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
    let mut servers: Vec<_> = live
        .values()
        .filter(|p| activity::can_stop(p) && s.dash.matches_process(p))
        .collect();
    servers.sort_by_key(|p| pid(p));
    if servers.is_empty() {
        list = list.child(inset_row(label(
            "No matching development servers",
            13.,
            450.,
            FAINT,
        )))
    }
    for p in servers {
        list = list.child(server_row(p, w))
    }
    col()
        .key("apps")
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .child(list)
}
