#![forbid(unsafe_code)]
mod monitor;
mod preview;
use monitor::Monitor;
use rune::{AppSpec, Color, Cx, El, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, el, row, text};
use serde_json::Value;
use std::{sync::mpsc, thread, time::Duration};

const BG: u32 = 0x101115;
const PANEL: u32 = 0x1b1d24;
const LINE: u32 = 0x2b2e37;
const INK: u32 = 0xf0f5ef;
const FAINT: u32 = 0xa0a5b4;
const MINT: u32 = 0xaff582;
const SKY: u32 = 0x88bdfc;
const GOLD: u32 = 0xf5c486;
const N: usize = 48;

struct State {
    data: Value,
    history: Vec<[Option<f64>; 3]>,
    windows: bool,
    memory: bool,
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
        windows: false,
        memory: false,
        paused: false,
        error: None,
        rx,
        request,
        next: 0.,
    }
}
fn poll(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    if s.paused {
        return false;
    }
    if t >= s.next {
        let _ = s.request.try_send(());
        s.next = t + 1.;
    }
    let mut changed = false;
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
                ]);
                if s.history.len() > N {
                    s.history.remove(0);
                }
                s.data = d;
            }
        }
    }
    tx.wake_after(Duration::from_secs_f64(if changed {
        (s.next - t).max(0.01)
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
fn button(title: &str, active: bool) -> El {
    row()
        .h(34.)
        .padding(8.)
        .center()
        .radius(9.)
        .fill(Color::srgb(if active { 0x30343e } else { PANEL }))
        .child(label(
            format!("  {title}  "),
            13.,
            600.,
            if active { INK } else { FAINT },
        ))
        .focusable(true)
        .role("button")
        .label(title.to_owned())
}

fn graph(s: &State, i: usize, w: f32, h: f32, c: u32) -> El {
    use rune::{LineCap, Shape, canvas};
    let mut shape = Shape::new();
    for y in [1., h / 2., h - 1.] {
        shape = shape.line([0., y], [w, y], 1., LineCap::Butt, Color::srgb(LINE));
    }
    let samples: Vec<_> = s.history.iter().filter_map(|v| v[i]).collect();
    let mut points = vec![];
    for (j, v) in samples.iter().enumerate() {
        let x = w * j as f32 / (samples.len().max(2) - 1) as f32;
        points.push([x, h - 2. - *v as f32 * (h - 4.) / 100.]);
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
    canvas(shape.view_box(w, h)).size(w, h)
}
fn meter(s: &State, i: usize, name: &str, detail: String, c: u32, w: f32) -> El {
    let value = s.history.last().and_then(|v| v[i]);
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
        .child(label(detail, 12., 450., FAINT))
}
fn usage(v: &Value, key: &str) -> String {
    match v[key].as_f64() {
        None => "—".into(),
        Some(n) if key == "cpu_percent" => format!("{n:.1}%"),
        Some(n) if n >= 1048576. => format!("{:.2} GiB", n / 1048576.),
        Some(n) => format!("{:.0} MiB", n / 1024.),
    }
}
fn focus(address: &str) -> El {
    let addr = address.to_string();
    button("Focus", false).on_press(move |_: &mut State| {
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
    let compact = width < 690.;
    let pad = if compact { 14. } else { 28. };
    let w = (width - 2. * pad).max(230.);
    let d = &s.data;
    let gpu = &d["gpu"];
    let up = d["uptime_seconds"].as_u64().unwrap_or(0);
    let mut logo = row().gap(3.).center_y();
    for h in [10., 21., 15., 26., 12.] {
        logo = logo.child(el().size(4., h).radius(2.).fill(Color::srgb(MINT)))
    }
    let mut header = row()
        .w_full()
        .center_y()
        .gap(12.)
        .child(logo)
        .child(label("Hapmon", 23., 700., INK))
        .child(space());
    if !compact {
        header = header
            .child(label(
                format!("Uptime  {}h {:02}m", up / 3600, up / 60 % 60),
                13.,
                500.,
                FAINT,
            ))
            .child(el().size(6., 6.).radius(3.).fill(Color::srgb(
                if s.paused || s.error.is_some() {
                    GOLD
                } else {
                    MINT
                },
            )))
            .child(label(
                if s.paused {
                    "Paused"
                } else if s.error.is_some() {
                    "Offline"
                } else if d.is_null() {
                    "Starting"
                } else {
                    "Live"
                },
                13.,
                600.,
                INK,
            ));
    }
    header =
        header.child(button(if s.paused { "Resume" } else { "Pause" }, false).on_press(toggle));
    let mut root = col()
        .w_full()
        .h_full()
        .fill(Color::srgb(BG))
        .padding(pad)
        .gap(20.)
        .child(header);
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
        .radius(16.)
        .gap(20.)
        .fill(Color::srgb(PANEL));
    for (i, (name, c)) in [("CPU", MINT), ("Memory", SKY), ("GPU", GOLD)]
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
    let mut rows: Vec<_> = d["processes"].as_array().into_iter().flatten().collect();
    let key = if s.memory { "rss_kib" } else { "cpu_percent" };
    let score = |p: &Value| p[key].as_f64().unwrap_or(-1.);
    rows.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let peak = rows.first().map(|p| score(p)).unwrap_or(0.).max(0.01);
    let wins = d["windows"].as_array();
    let mut controls = row()
        .center_y()
        .gap(6.)
        .child(button("Processes", !s.windows).on_press(|s: &mut State| s.windows = false))
        .child(button("Windows", s.windows).on_press(|s: &mut State| s.windows = true))
        .child(space());
    if !compact && !s.windows {
        controls = controls
            .child(label("Sort by", 13., 500., FAINT))
            .child(button("CPU", !s.memory).on_press(|s: &mut State| s.memory = false))
            .child(button("Memory", s.memory).on_press(|s: &mut State| s.memory = true));
    }
    root = root.child(metrics);
    if !s.windows
        && !compact
        && let Some(p) = rows.first()
        && score(p) > 0.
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
                    if s.memory { SKY } else { MINT },
                )),
        );
    }
    root = root.child(controls);
    let wide = w > 580.;
    let mut headings = row().gap(8.).center_y().child(
        label(
            if s.windows { "Application" } else { "Process" },
            12.,
            550.,
            FAINT,
        )
        .grow(1.),
    );
    if wide {
        headings = headings.child(label("PID", 12., 500., FAINT).w(72.))
    }
    if s.windows {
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
                .on_press(move |s: &mut State| s.memory = mem),
            );
        }
    }
    if wide || s.windows {
        headings = headings.child(el().w(74.))
    }
    let mut table = col().w_full().child(headings).child(el().h(10.));
    if s.windows {
        rows = wins.into_iter().flatten().collect()
    }
    if rows.is_empty() {
        table = table.child(label("No mapped Hyprland windows", 14., 500., FAINT))
    }
    for p in rows.into_iter().take(100) {
        let name = p[if s.windows { "app" } else { "name" }]
            .as_str()
            .unwrap_or("—");
        let c =
            [MINT, SKY, GOLD, 0xc5a4ff, 0xff91aa][name.bytes().map(usize::from).sum::<usize>() % 5];
        let mut line = row().w_full().h(49.).gap(8.).center_y();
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
        if w > 710. && !s.windows {
            line = line
                .child(
                    el().w(132.).h(5.).radius(3.).fill(Color::srgb(LINE)).child(
                        el().h(5.)
                            .w(132. * (score(p).max(0.) / peak) as f32)
                            .radius(3.)
                            .fill(Color::srgb(if s.memory { SKY } else { MINT })),
                    ),
                )
                .child(el().w(15.));
        }
        if wide {
            line = line.child(label(p["pid"].to_string(), 13., 450., FAINT).w(72.))
        }
        if s.windows {
            line = line.child(label(p["workspace"].as_str().unwrap_or("—"), 14., 550., SKY).w(90.))
        } else {
            line = line
                .child(
                    label(
                        usage(p, "cpu_percent"),
                        14.,
                        550.,
                        if s.memory { FAINT } else { MINT },
                    )
                    .w(62.),
                )
                .child(
                    label(
                        usage(p, "rss_kib"),
                        14.,
                        550.,
                        if s.memory { SKY } else { FAINT },
                    )
                    .w(86.),
                )
        }
        if wide || s.windows {
            let win = if s.windows {
                Some(p)
            } else {
                wins.and_then(|a| a.iter().find(|v| v["pid"] == p["pid"]))
            };
            let mut action = el().w(74.).center();
            if let Some(address) = win.and_then(|v| v["address"].as_str()) {
                action = action.child(focus(address))
            }
            line = line.child(action);
        }
        table = table
            .child(el().w_full().h(1.).fill(Color::srgb(LINE)))
            .child(line);
    }
    root.child(
        col()
            .key(if s.windows {
                "windows"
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
fn key(s: &mut State, e: &KeyEvent, _: &mut Tx) -> bool {
    match &e.key {
        Key::Text(k) if k == " " => toggle(s),
        Key::Text(k) if k == "1" || k == "2" => s.windows = k == "2",
        _ => return false,
    }
    true
}
fn main() {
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
        scenes: &[("preview", preview::preview)],
        poll: Some(poll),
        on_key: Some(key),
        ..AppSpec::new("Hapmon", (880., 720.), init, view)
    });
}
