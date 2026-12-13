#![forbid(unsafe_code)]
mod activity;
mod apps;
mod dashboard;
mod design;
mod github;
mod monitor;
mod preview;
mod storage;
mod update;
use monitor::Monitor;
use rune::{AppSpec, Color, Cx, El, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, el, row, text};
use serde_json::Value;
use std::{sync::mpsc, thread, time::Duration};

const BG: u32 = 0x191a1c;
const PANEL: u32 = 0x202124;
const LINE: u32 = 0x343538;
const INK: u32 = 0xf2f3f4;
const FAINT: u32 = 0xadafb4;
const ACCENT: u32 = 0xb8c6d8;
const SILVER: u32 = 0xc3c5c9;
const SKY: u32 = 0xafb9c5;
const GOLD: u32 = 0xf5c486;
const MINT: u32 = 0x78dbb4;
const BLUE: u32 = 0x8dbbf4;
const LILAC: u32 = 0xb69af6;
const N: usize = 48;

struct State {
    data: Value,
    history: Vec<[Option<f64>; 4]>,
    dash: dashboard::Dashboard,
    updater: update::Updater,
    memory: bool,
    with_windows: bool,
    ordering: Value,
    rank_at: f64,
    paused: bool,
    error: Option<&'static str>,
    rx: mpsc::Receiver<Result<Value, &'static str>>,
    request: mpsc::SyncSender<()>,
    next: f64,
}
fn init() -> State {
    let (request, requests) = mpsc::sync_channel(1);
    let (send, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut monitor = Monitor::default();
        while requests.recv().is_ok() {
            if send.send(monitor.sample()).is_err() {
                break;
            }
        }
    });
    State {
        data: Value::Null,
        history: vec![],
        dash: dashboard::Dashboard::new(),
        updater: update::Updater::new(),
        memory: false,
        with_windows: false,
        ordering: Value::Null,
        rank_at: 0.,
        paused: false,
        error: None,
        rx,
        request,
        next: 0.,
    }
}
fn poll(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    let ui_changed = s.dash.poll() | s.updater.poll(t, tx);
    if s.dash.busy {
        tx.wake_after(Duration::from_millis(80));
    } else if s.dash.scanning || s.dash.loading > 0 || s.dash.showing_success() {
        tx.wake_after(Duration::from_millis(300));
    }
    if matches!(s.updater.phase, update::Phase::Installing) {
        return ui_changed;
    }
    if s.paused {
        return ui_changed;
    }
    if t >= s.next {
        let _ = s.request.try_send(());
        s.next = t + 1.;
    }
    let mut changed = ui_changed;
    while let Ok(result) = s.rx.try_recv() {
        changed = true;
        match result {
            Err(e) => s.error = Some(e),
            Ok(d) => {
                s.error = None;
                s.history.push([
                    d["cpu_percent"].as_f64(),
                    Some(100. * d["used_gib"].as_f64().unwrap() / d["total_gib"].as_f64().unwrap()),
                    d["gpu"]["percent"].as_f64(),
                    d["cpu_percent"].as_f64().map(|_| {
                        d["processes"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter(|p| !p["tool"].is_null())
                            .filter_map(|p| p["cpu_percent"].as_f64())
                            .sum()
                    }),
                ]);
                if s.history.len() > N {
                    s.history.remove(0);
                }
                if s.data.is_null() {
                    s.dash.scan();
                }
                // Re-rank less often than we sample. Keep the same slots under the pointer.
                if s.ordering.is_null() || (!s.dash.hovered && t >= s.rank_at) {
                    s.ordering = d.clone();
                    s.rank_at = t + 5.;
                }
                s.data = d;
            }
        }
    }
    tx.wake_after(Duration::from_secs_f64(if changed {
        (s.next - t).clamp(0.01, 1.)
    } else {
        0.1
    }));
    changed
}
fn label(v: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(v.into())
        .font(TextStyle::new(size, weight).features("'tnum' 1"))
        .color(Color::srgb(color))
        .max_lines(1)
}
fn space() -> El {
    el().grow(1.)
}
fn button(title: &str, active: bool) -> design::Keycap {
    let glyph = match title {
        "Compact" => Some("M3 4H21V20H3Z M11 11H18V17H11Z"),
        "Pause" => Some("M7 5H9V19H7Z M15 5H17V19H15Z"),
        "Resume" => Some("M7 4L19 12L7 20Z"),
        "Rescan" => Some("M20 10A8 8 0 1 0 19 16 M20 4V10H14"),
        _ => None,
    };
    let color = if active { ACCENT } else { INK };
    let mut face = row().center().gap(6.).h(28.).child(el().w(4.));
    if let Some(path) = glyph {
        face = face.child(design::icon(path, color, 16.))
    }
    design::Keycap {
        face: face.child(label(title, 13., 500., color)).child(el().w(4.)),
        selected: active,
        name: title.to_owned(),
    }
}

fn chart_hover(chart: El, i: usize, w: f32) -> El {
    chart
        .on_pointer_move_local(move |s: &mut State, p, tx| {
            tx.instant();
            s.dash.chart = Some((i, (p.x / w.max(1.)).clamp(0., 1.)));
        })
        .on_hover_change(move |s: &mut State, inside, tx| {
            if !inside && s.dash.chart.is_some_and(|(id, _)| id == i) {
                tx.instant();
                s.dash.chart = None;
            }
        })
}
fn chart_index(s: &State, i: usize) -> Option<usize> {
    let (id, x) = s.dash.chart?;
    (id == i && !s.history.is_empty()).then(|| (x * (s.history.len() - 1) as f32).round() as usize)
}
fn chart_value(s: &State, i: usize) -> Option<f64> {
    chart_index(s, i)
        .and_then(|j| s.history.get(j))
        .or_else(|| s.history.last())
        .and_then(|v| v[i])
}
fn chart_label(s: &State, i: usize, name: &str) -> String {
    chart_index(s, i).map_or_else(
        || name.to_owned(),
        |j| format!("{name} -{}s", s.history.len() - 1 - j),
    )
}
fn graph(s: &State, i: usize, w: f32, h: f32, c: u32) -> El {
    use rune::{LineCap, Shape, canvas};
    let mut shape = Shape::new();
    for y in [1., h / 2., h - 1.] {
        shape = shape.line([0., y], [w, y], 1., LineCap::Butt, Color::srgb(LINE));
    }
    let mut points = vec![];
    for (j, sample) in s.history.iter().enumerate() {
        let Some(v) = sample[i] else {
            continue;
        };
        let x = w * j as f32 / (s.history.len().max(2) - 1) as f32;
        points.push([x, h - 2. - v.clamp(0., 100.) as f32 * (h - 4.) / 100.]);
    }
    if points.len() == 1 {
        points.push([w, points[0][1]])
    }
    if points.len() > 1 {
        let mut area = points.clone();
        area.extend([[w, h], [0., h]]);
        shape = shape
            .fill(area, Color::srgba((c << 8) | 32))
            .stroke(points, 2., Color::srgb(c));
    }
    if let Some(j) = chart_index(s, i) {
        let x = w * j as f32 / (s.history.len().max(2) - 1) as f32;
        shape = shape.line([x, 0.], [x, h], 1., LineCap::Butt, Color::srgb(INK));
    }
    chart_hover(canvas(shape.view_box(w, h)).size(w, h), i, w)
}
fn meter(s: &State, i: usize, name: &str, detail: String, c: u32, w: f32) -> El {
    let value = chart_value(s, i);
    col()
        .w(w)
        .gap(8.)
        .child(
            row()
                .center_y()
                .gap(8.)
                .child(el().size(8., 8.).radius(4.).fill(Color::srgb(c)))
                .child(label(name, 14., 600., INK))
                .child(space())
                .child(label(
                    value.map_or("—".into(), |x| format!("{x:.1}%")),
                    20.,
                    650.,
                    c,
                )),
        )
        .child(graph(s, i, w, 62., c))
        .child(label(
            if chart_index(s, i).is_some() {
                chart_label(s, i, name)
            } else {
                detail
            },
            12.,
            450.,
            FAINT,
        ))
}
fn usage(v: &Value, key: &str) -> String {
    match v[key].as_f64() {
        None => "—".into(),
        Some(n) if key == "cpu_percent" => format!("{n:.1}%"),
        Some(n) if n >= 1048576. => format!("{:.2} GiB", n / 1048576.),
        Some(n) => format!("{:.0} MiB", n / 1024.),
    }
}
impl State {
    fn ranked(&self) -> &Value {
        if self.ordering.is_null() {
            &self.data
        } else {
            &self.ordering
        }
    }
    fn set_sort(&mut self, memory: bool) {
        self.memory = memory;
        self.ordering = self.data.clone();
    }
}
fn hold_order(s: &mut State, inside: bool, _: &mut Tx) {
    s.dash.hovered = inside;
}
fn mapped<'a>(d: &'a Value, p: &Value) -> Option<&'a Value> {
    d["windows"]
        .as_array()?
        .iter()
        .find(|v| v["pid"] == p["pid"] && v["address"].is_string())
}
fn live_processes(d: &Value) -> std::collections::HashMap<u64, &Value> {
    d["processes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["pid"].as_u64()?, p)))
        .collect()
}
// Keep the previous sort values only for processes that still have the same identity.
fn ranked_processes(s: &State) -> Vec<(&Value, &Value)> {
    let prior = live_processes(s.ranked());
    s.data["processes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let rank = p["pid"]
                .as_u64()
                .and_then(|id| prior.get(&id))
                .copied()
                .filter(|old| old["start_ticks"] == p["start_ticks"] && old["name"] == p["name"])
                .unwrap_or(&Value::Null);
            (p, rank)
        })
        .collect()
}
fn inset_row(line: El) -> El {
    row()
        .w_full()
        .center_y()
        .gap(10.)
        .child(el().w(0.))
        .child(line.w(0.).grow(1.))
        .child(el().w(0.))
}
fn hover_row(line: El) -> El {
    line.radius(9.)
        .fill(Color::srgb(BG))
        .hover_fill(Color::srgb(0x202225))
        .press_fill(Color::srgb(0x151618))
}
fn focus_row(line: El, win: Option<&Value>) -> El {
    let Some(window) = win else {
        return inset_row(line.child(el().w(23.)));
    };
    let Some(address) = window["address"].as_str() else {
        return inset_row(line.child(el().w(23.)));
    };
    let addr = address.to_owned();
    let pid = window["pid"].clone();
    hover_row(inset_row(
        line.child(design::icon("M5 19L19 5 M7 5H19V17", SILVER, 16.))
            .child(el().w(0.)),
    ))
    .role("button")
    .label(format!(
        "Focus {}",
        window["app"].as_str().unwrap_or("window")
    ))
    .focusable(true)
    .on_press(move |s: &mut State| {
        if !s.data["windows"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|w| w["address"] == addr && w["pid"] == pid)
        {
            return;
        }
        if addr
            .strip_prefix("0x")
            .is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_hexdigit()))
        {
            let target = format!(r#"hl.dsp.focus({{window = hl.get_window("address:{addr}")}})"#);
            thread::spawn(move || {
                let _ = std::process::Command::new("hyprctl")
                    .args(["dispatch", &target])
                    .output();
            });
        }
    })
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let width = cx.window_size().0;
    let rail = if cx.window_size().1 < 370. {
        0.
    } else if width >= 760. {
        178.
    } else if width >= 690. {
        66.
    } else {
        0.
    };
    if matches!(
        s.updater.phase,
        update::Phase::Installing | update::Phase::Restart
    ) {
        return col()
            .key("updating")
            .w_full()
            .h_full()
            .center()
            .gap(10.)
            .fill(Color::srgb(BG))
            .child(design::spinner(24.))
            .child(label("Updating Hapmon…", 18., 600., INK))
            .child(label("Hapmon will reopen automatically.", 13., 450., FAINT));
    }
    let body = content(s, width - rail, rail == 0., cx.window_size().1);
    if rail > 0. {
        row()
            .w_full()
            .h_full()
            .child(design::rail(s, rail, cx.window_size().1))
            .child(body)
    } else {
        body
    }
}
fn content(s: &State, width: f32, compact: bool, height: f32) -> El {
    let short = height < 670.;
    let tiny = compact && height < 360.;
    let pad = if compact {
        12.
    } else if short {
        18.
    } else {
        24.
    };
    let w = (width - 2. * pad).max(230.);
    let d = &s.data;
    let gpu = &d["gpu"];
    if s.dash.page == 1 && s.dash.reviewing() && s.dash.stop.is_none() {
        return col()
            .w(width)
            .h_full()
            .fill(Color::srgb(BG))
            .padding(pad)
            .child(dashboard::view(s, w, short));
    }
    let mut header = row()
        .w_full()
        .center_y()
        .gap(12.)
        .child(label(
            ["AI activity", "Storage", "Processes", "Windows", "Apps"][s.dash.page],
            if compact || short { 19. } else { 22. },
            680.,
            INK,
        ))
        .child(space());
    if !tiny && !s.dash.reviewing() {
        header = header.child(s.dash.search(if compact {
            112.
        } else if w < 650. {
            152.
        } else {
            200.
        }));
    }
    if !compact {
        header = header.child(button("Compact", false).on_press(|_: &mut State| compact_window()));
    }
    if tiny {
        header = dashboard::nav(s, true).w_full().child(space());
    }
    if compact && let Some(pill) = design::update_pill(s, false) {
        header = header.child(pill);
    }
    header =
        header.child(button(if s.paused { "Resume" } else { "Pause" }, false).on_press(toggle));
    let mut root = col()
        .key(format!("page-{}-{}", s.dash.page, s.dash.reviewing()))
        .w(width)
        .h_full()
        .fill(Color::srgb(BG))
        .padding(pad)
        .gap(if short { 13. } else { 20. })
        .child(header.key("header"));
    if let Some(err) = s.error {
        return root.child(label(err, 14., 500., GOLD));
    }
    if d.is_null() {
        return root.child(label("Reading system counters…", 14., 500., FAINT));
    }
    let details = [
        format!("{} logical processors", d["threads"]),
        format!(
            "{:.1} of {:.1} GiB",
            d["used_gib"].as_f64().unwrap(),
            d["total_gib"].as_f64().unwrap()
        ),
        match (gpu["celsius"].as_f64(), gpu["used_mib"].as_f64()) {
            (Some(t), Some(m)) => format!("{t:.0} °C   /   {:.1} GiB VRAM", m / 1024.),
            _ => "Telemetry unavailable".into(),
        },
    ];
    let mut metrics = row()
        .w_full()
        .padding(18.)
        .radius(9.)
        .gap(20.)
        .fill(Color::srgb(PANEL));
    for (i, (name, c)) in [("CPU", MINT), ("Memory", BLUE), ("GPU", LILAC)]
        .into_iter()
        .enumerate()
    {
        if compact {
            let v = s.history.last().and_then(|a| a[i]);
            metrics = metrics.child(
                col()
                    .grow(1.)
                    .gap(6.)
                    .child(label(name, 12., 550., FAINT))
                    .child(label(
                        v.map_or("—".into(), |x| format!("{x:.0}%")),
                        18.,
                        650.,
                        c,
                    )),
            );
        } else {
            metrics = metrics.child(meter(s, i, name, details[i].clone(), c, (w - 76.) / 3.));
        }
    }
    if compact && !tiny {
        root = root.child(dashboard::nav(s, true))
    }
    let mut controls = el();
    if let Some(p) = &s.dash.stop {
        return root.child(apps::confirm(p));
    }
    if !s.dash.status.is_empty() {
        root = root.child(label(&s.dash.status, 13., 500., GOLD))
    }
    if s.dash.page < 2 || s.dash.page == 4 {
        if tiny && !s.dash.reviewing() {
            root = root.child(s.dash.search(w))
        }
        if s.dash.page == 0 && !tiny {
            root = root.child(if compact {
                metrics
            } else {
                design::overview(s, w, short)
            })
        }

        if s.dash.page == 4 {
            return root.child(apps::view(s, w));
        }
        return root.child(dashboard::view(s, w, short));
    }
    let windows = s.dash.page == 3;
    let live = live_processes(d);
    let mut ranked = ranked_processes(s);
    ranked
        .retain(|(p, _)| s.dash.matches_process(p) && (!s.with_windows || mapped(d, p).is_some()));
    let key = if s.memory { "rss_kib" } else { "cpu_percent" };
    let score = |p: &Value| p[key].as_f64().unwrap_or(-1.);
    ranked.sort_by(|(a, old_a), (b, old_b)| {
        score(old_b)
            .total_cmp(&score(old_a))
            .then_with(|| a["pid"].as_u64().cmp(&b["pid"].as_u64()))
    });
    let mut rows: Vec<_> = ranked.into_iter().map(|(p, _)| p).collect();
    let peak = rows.first().map(|p| score(p)).unwrap_or(0.).max(0.01);

    if !windows {
        controls = row()
            .w_full()
            .center_y()
            .gap(8.)
            .child(
                design::toggle("With windows", s.with_windows).on_press(|s: &mut State| {
                    s.with_windows = !s.with_windows;
                    s.ordering = s.data.clone();
                }),
            )
            .child(space());
        if w > 425. {
            controls = controls.child(label("↗  Click a row to focus", 12., 450., FAINT));
        }
    }
    if !tiny {
        root = root.child(if short && !compact {
            design::overview(s, w, true)
        } else {
            metrics
        });
    }
    if !windows
        && !short
        && !compact
        && let Some(p) = d["processes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| !s.with_windows || mapped(d, p).is_some())
            .max_by(|a, b| score(a).total_cmp(&score(b)))
    {
        let name = p["name"].as_str().unwrap_or("—");
        let msg = if s.memory {
            "Largest process"
        } else {
            "Most active process"
        };
        root = root.child(
            row()
                .center_y()
                .gap(12.)
                .child(label(msg, 15., 500., FAINT))
                .child(label(name, 19., 650., INK))
                .child(space())
                .child(label(
                    usage(p, key),
                    20.,
                    650.,
                    if s.memory { SKY } else { ACCENT },
                )),
        );
    }
    if tiny {
        root = root.child(s.dash.search(w));
    }
    if !tiny && !windows {
        root = root.child(controls);
    }
    let wide = w > 580.;
    let mut headings = row().gap(8.).center_y().child(
        label(
            if windows { "Application" } else { "Process" },
            12.,
            550.,
            FAINT,
        )
        .grow(1.),
    );
    if wide {
        headings = headings.child(label("PID", 12., 500., FAINT).w(72.))
    }
    if windows {
        headings = headings.child(label("Workspace", 12., 500., FAINT).w(90.))
    } else {
        for (name, mem) in [("CPU", false), ("Memory", true)] {
            headings = headings.child(
                label(
                    format!("{name}{}", if mem == s.memory { " ↓" } else { "" }),
                    12.,
                    600.,
                    if mem == s.memory { INK } else { FAINT },
                )
                .w(if mem { 86. } else { 62. })
                .on_press(move |s: &mut State| s.set_sort(mem)),
            );
        }
    }
    headings = headings.child(el().w(if windows { 57. } else { 23. }));
    let mut table = col()
        .w_full()
        .gap(3.)
        .child(inset_row(headings))
        .child(el().h(5.));
    if windows {
        rows = d["windows"].as_array().into_iter().flatten().collect();
        rows.retain(|p| s.dash.matches_process(p));
        rows.sort_by_key(|p| (p["app"].as_str(), p["address"].as_str()));
    }
    if rows.is_empty() {
        table = table.child(label("No matching entries", 14., 500., FAINT))
    }
    for p in rows.into_iter().take(100) {
        let name = p[if windows { "app" } else { "name" }]
            .as_str()
            .unwrap_or("—");
        let c = SILVER;
        let mut line = row().w_full().h(47.).gap(8.).center_y();
        if wide {
            line = line.child(
                el().size(29., 29.)
                    .center()
                    .radius(8.)
                    .fill(Color::srgba((c << 8) | 28))
                    .child(label(
                        name.chars()
                            .next()
                            .unwrap_or('?')
                            .to_uppercase()
                            .to_string(),
                        14.,
                        650.,
                        c,
                    )),
            );
        }
        line = line.child(label(name, 14., 550., INK).w(0.).grow(1.));
        if w > 710. && !windows {
            line = line
                .child(
                    el().w(132.).h(5.).radius(3.).fill(Color::srgb(LINE)).child(
                        el().h(5.)
                            .w(132. * ((score(p).max(0.) / peak).min(1.)) as f32)
                            .radius(3.)
                            .fill(Color::srgb(if s.memory { SKY } else { ACCENT })),
                    ),
                )
                .child(el().w(15.));
        }
        if wide {
            line = line.child(label(p["pid"].to_string(), 13., 450., FAINT).w(72.))
        }
        if windows {
            line = line.child(label(p["workspace"].as_str().unwrap_or("—"), 14., 550., SKY).w(90.))
        } else {
            line = line
                .child(
                    label(
                        usage(p, "cpu_percent"),
                        14.,
                        550.,
                        if s.memory { FAINT } else { INK },
                    )
                    .w(62.),
                )
                .child(
                    label(
                        usage(p, "rss_kib"),
                        14.,
                        550.,
                        if s.memory { INK } else { FAINT },
                    )
                    .w(86.),
                )
        }
        line = focus_row(line, if windows { Some(p) } else { mapped(d, p) });
        if windows {
            let process = live.get(&p["pid"].as_u64().unwrap_or(0)).copied();
            line = row()
                .w_full()
                .gap(4.)
                .center_y()
                .child(line.w(0.).grow(1.))
                .child(apps::window_close(p, d, process));
        }
        let identity = if windows {
            format!("window-{}-{}", p["pid"], p["address"])
        } else {
            format!("process-{}-{}", p["pid"], p["start_ticks"])
        };
        table = table.child(line.key(identity));
    }
    root.child(
        col()
            .on_hover_change(hold_order)
            .key(if windows {
                "windows"
            } else if s.with_windows {
                "with-windows"
            } else if s.memory {
                "memory"
            } else {
                "cpu"
            })
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec::default())
            .child(table),
    )
}
fn toggle(s: &mut State) {
    s.paused = !s.paused;
    s.next = 0.;
}
fn key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    match &e.key {
        Key::Text(k) if k == " " => toggle(s),
        Key::Text(k) if k == "c" => compact_window(),
        Key::Text(k) if matches!(k.as_str(), "1" | "2" | "3" | "4" | "5") => {
            tx.instant();
            s.dash.switch(k.parse::<usize>().unwrap() - 1)
        }
        _ => return false,
    }
    true
}
fn compact_window() {
    thread::spawn(|| {
        let pid = std::process::id();
        for action in [
            r#"float({window="pid:PID",action="on"})"#,
            r#"resize({window="pid:PID",relative=false,x=420,y=540})"#,
            r#"pin({window="pid:PID",action="on"})"#,
        ] {
            let _ = std::process::Command::new("hyprctl")
                .args([
                    "dispatch",
                    &format!("hl.dsp.window.{}", action.replace("PID", &pid.to_string())),
                ])
                .output();
        }
    });
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("update") {
        if let Err(error) = update::run() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("hapmon {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if std::env::args().any(|a| a == "--json") {
        let mut monitor = Monitor::default();
        let result = monitor.sample().and_then(|_| {
            thread::sleep(Duration::from_millis(250));
            monitor.sample()
        });
        match result {
            Ok(d) => println!("{d}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    rune::set_app_id("hapmon");
    rune::run(AppSpec {
        fonts: &[
            include_bytes!("../fonts/OpenMono-Regular.ttf"),
            include_bytes!("../fonts/OpenMono-Medium.ttf"),
            include_bytes!("../fonts/OpenMono-SemiBold.ttf"),
            include_bytes!("../fonts/OpenMono-Bold.ttf"),
        ],
        families: ("OpenMono", "OpenMono"),
        scenes: &[("preview", preview::preview)],
        poll: Some(poll),
        on_key: Some(key),
        ..AppSpec::new("Hapmon", (1080., 800.), init, view)
    });
}
