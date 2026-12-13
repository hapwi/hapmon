use super::*;
use rune::{LineCap, Shape, canvas};

pub fn icon(path: &str, c: u32, size: f32) -> El {
    canvas(
        Shape::new()
            .stroke_svg(path, 1.85, LineCap::Round, Color::srgb(c))
            .view_box(24., 24.),
    )
    .size(size, size)
}
pub fn spinner(size: f32) -> El {
    let ring = "M12 3A9 9 0 1 1 3 12A9 9 0 0 1 12 3";
    el().size(size, size)
        .role("progressbar")
        .label("In progress")
        .child(icon(ring, 0x454950, size).absolute(0., 0.))
        .child(
            icon("M12 3A9 9 0 0 1 21 12", 0xa3c9f4, size)
                .absolute(0., 0.)
                .looping(rune::LoopSpec::rotation(0.85).fps(30.)),
        )
}
// Two opposed bevels: a recessed socket and a key with a lit upper edge.
fn bevel(node: El, top: u32, bottom: u32) -> El {
    node.linear_gradient(
        std::f32::consts::PI,
        [(0., Color::srgb(top)), (1., Color::srgb(bottom))],
    )
}
pub struct Keycap {
    pub face: El,
    pub selected: bool,
    pub name: String,
}

impl Keycap {
    pub fn on_press(self, action: impl Fn(&mut State) + 'static) -> El {
        // The socket stays in place. Only the face travels when held down.
        let seated = self.selected;
        let (edge, base) = if seated {
            (0x101113, 0x363739)
        } else {
            (0x4e5156, 0x34363a)
        };
        let face = self.face.radius(6.).linear_gradient(
            std::f32::consts::PI,
            if seated {
                [
                    (0., Color::srgb(0x101113)),
                    (0.16, Color::srgb(0x191a1d)),
                    (1., Color::srgb(0x232427)),
                ]
            } else {
                [
                    (0., Color::srgb(0x393b40)),
                    (0.16, Color::srgb(0x34363a)),
                    (1., Color::srgb(0x292b2f)),
                ]
            },
        );
        let cap = bevel(col().padding(1.).radius(7.), edge, base)
            .child(face)
            .focusable(true)
            .role("button")
            .label(self.name)
            .hover_brightness(if seated { 1.08 } else { 1.17 })
            .press_brightness(0.82)
            .press_offset(0., if seated { 0. } else { 1. })
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                action(s)
            });
        bevel(col().radius(9.).padding(1.), 0x0e0f11, 0x34363a).child(
            col()
                .radius(8.)
                .padding(1.)
                .fill(Color::srgb(0x111214))
                .child(cap),
        )
    }
}
pub fn update_control(s: &State, full: bool) -> El {
    use update::Phase;
    let ready = matches!(s.updater.phase, Phase::Ready(_));
    let blocked = ready && (s.dash.busy || s.dash.reviewing() || s.dash.loading > 0);
    let refresh = "M20 9A8 8 0 0 0 6 6L3 9M3 4V9H8 M4 15A8 8 0 0 0 18 18L21 15M21 20V15H16";
    let (caption, glyph, color, hint) = match &s.updater.phase {
        Phase::Ready(r) => (
            if blocked {
                "Update ready".into()
            } else {
                format!("Update v{}", r.version)
            },
            "M12 4V16M6 10L12 16L18 10M4 16V20H20V16",
            BLUE,
            "Install update and restart",
        ),
        Phase::Checking => ("Checking…".into(), "", SILVER, "Checking for updates"),
        Phase::Downloading => ("Downloading…".into(), "", BLUE, "Downloading update"),
        Phase::Failed => ("Retry update".into(), refresh, GOLD, "Retry update check"),
        Phase::Idle if s.updater.current => {
            ("Up to date".into(), "M5 12L10 17L19 7", MINT, "Up to date")
        }
        _ => (
            if s.updater.hovered {
                "Check updates".into()
            } else {
                format!("v{}", env!("CARGO_PKG_VERSION"))
            },
            refresh,
            FAINT,
            "Check for updates",
        ),
    };
    let mut control = row()
        .key("update-control")
        .h(34.)
        .center_y()
        .radius(7.)
        .clip_rounded(7.)
        .role("button")
        .label(hint)
        .fill(Color::srgb(if ready { 0x203449 } else { 0x121315 }))
        .on_hover_change(|s: &mut State, inside, _| s.updater.hovered = inside);
    if full {
        control = control
            .w_full()
            .child(el().w(10.))
            .child(label(caption, 12., 500., color).w(0.).grow(1.));
    } else {
        control = control.w(34.);
    }
    control = control.child(el().size(34., 34.).center().child(if glyph.is_empty() {
        spinner(16.)
    } else {
        icon(glyph, if s.updater.hovered { INK } else { color }, 17.)
    }));
    if !blocked && !glyph.is_empty() {
        control = control
            .focusable(true)
            .hover_fill(Color::srgb(if ready { 0x29435e } else { 0x232529 }))
            .press_fill(Color::srgb(0x191b1f))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                // A refresh click must never install a release that just finished staging.
                if ready != matches!(s.updater.phase, Phase::Ready(_)) {
                    return;
                }
                if ready && (s.dash.busy || s.dash.reviewing() || s.dash.loading > 0) {
                    return;
                }
                tx.instant();
                s.updater.press();
                tx.wake_after(std::time::Duration::from_millis(100));
            });
    }
    control
}

pub fn rail(s: &State, width: f32, height: f32) -> El {
    let full = width > 100.;
    let tall = height >= 480.;
    let pad = if full { 12. } else { 10. };
    let bg = 0x121315;
    let mut mark = row().gap(2.).center_y();
    for h in [8., 15., 10., 20., 12.] {
        mark = mark.child(el().size(2.5, h).radius(1.25).fill(Color::srgb(0x191b1e)));
    }
    let mut brand = row().w_full().center_y().h(36.);
    if full {
        brand = brand.child(el().w(8.));
    } else {
        brand = brand.center();
    }
    brand =
        brand.child(bevel(el().size(30., 30.).radius(9.).center(), 0xf0f2f5, 0xb9c1ca).child(mark));
    if full {
        brand = brand
            .child(el().w(10.))
            .child(label("Hapmon", 17., 650., INK));
    }
    let mut rail = col()
        .w(width)
        .h_full()
        .padding(pad)
        .fill(Color::srgb(bg))
        .child(el().h(if tall { 7. } else { 0. }))
        .child(brand)
        .child(el().h(if tall { 22. } else { 10. }));
    for (i,(name,path)) in [
        ("AI activity","M2 12H6L9 4L14 20L17 12H22"),
        ("Storage","M4 6Q4 3 12 3Q20 3 20 6V18Q20 21 12 21Q4 21 4 18ZM4 6Q4 9 12 9Q20 9 20 6M4 12Q4 15 12 15Q20 15 20 12"),
        ("Processes","M4 5H6M10 5H20M4 12H6M10 12H17M4 19H6M10 19H20"),
        ("Windows","M8 4H21V16H17M3 8H17V20H3ZM3 12H17"),
        ("Apps","M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z")
    ].into_iter().enumerate() {
        if i==0 || i==2 {
            if i==2 {rail=rail.child(el().h(if tall {20.} else {8.}));}
            if tall && full {
                rail=rail.child(row().h(24.).center_y().child(el().w(10.))
                    .child(label(if i==0 {"Workspace"} else {"System"},11.5,500.,0x92969e))).child(el().h(4.));
            }
        }
        let active=i==s.dash.page;
        let mut link=row().w_full().h(if tall {38.}else{34.}).center_y().radius(8.).clip_rounded(8.);
        if full {link=link.child(el().w(10.));}else{link=link.center();}
        link=link.child(icon(path,if active {INK} else {0xa7abb2},18.));
        if full {link=link.child(el().w(12.)).child(label(name,13.5, if active {600.}else{450.},if active {INK}else{SILVER}));}
        link=link.fill(Color::srgb(if active {0x2a2c30}else{bg})).hover_fill(Color::srgb(if active {0x2d3034}else{0x1e2023}));
        rail=rail.child(link.key(format!("nav-{i}")).role("button").label(name).focusable(true)
            .on_press(move|s:&mut State,tx:&mut Tx| {tx.instant();s.dash.switch(i)})).child(el().h(3.));
    }
    if full && height >= 580. {
        let mut servers: Vec<_> = s.data["processes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| activity::can_stop(p))
            .filter_map(|p| {
                Some((
                    p["ports"]
                        .as_array()?
                        .iter()
                        .filter_map(Value::as_u64)
                        .min()?,
                    p,
                ))
            })
            .collect();
        servers.sort_by_key(|(port, _)| *port);
        if !servers.is_empty() {
            rail = rail
                .child(el().h(20.))
                .child(row().h(24.).center_y().child(el().w(10.)).child(label(
                    "Local servers",
                    11.5,
                    500.,
                    0x92969e,
                )))
                .child(el().h(4.));
        }
        for (port, p) in servers.into_iter().take(if height < 630. { 2 } else { 3 }) {
            let title = p["tool"]
                .as_str()
                .or(p["project_name"].as_str())
                .or(p["server"].as_str())
                .unwrap_or("Local");
            let selected = s.dash.server_selected(port);
            rail = rail.child(
                row()
                    .key(format!("port-{port}"))
                    .w_full()
                    .h(33.)
                    .center_y()
                    .radius(7.)
                    .clip_rounded(7.)
                    .fill(Color::srgb(if selected { 0x22272c } else { bg }))
                    .hover_fill(Color::srgb(0x222427))
                    .child(el().w(12.))
                    .child(el().size(6., 6.).radius(3.).fill(Color::srgb(MINT)))
                    .child(el().w(10.))
                    .child(label(title, 12.5, 500., SILVER).w(0.).grow(1.))
                    .child(label(
                        format!(":{port}"),
                        12.,
                        500.,
                        if selected { BLUE } else { FAINT },
                    ))
                    .child(el().w(9.))
                    .role("button")
                    .focusable(true)
                    .label(format!("Show {title} server on port {port}"))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        tx.instant();
                        s.dash.toggle_server(port);
                    }),
            );
        }
    }
    rail = rail.child(space());
    if full && tall {
        let up = s.data["uptime_seconds"].as_u64().unwrap_or(0);
        rail = rail.child(
            row()
                .w_full()
                .h(34.)
                .center_y()
                .child(el().w(10.))
                .child(icon(
                    "M12 7V12L15 14M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12",
                    FAINT,
                    15.,
                ))
                .child(el().w(8.))
                .child(label("Uptime", 12., 450., FAINT))
                .child(space())
                .child(label(
                    format!("{}h {:02}m", up / 3600, up / 60 % 60),
                    12.,
                    500.,
                    SILVER,
                ))
                .child(el().w(9.)),
        );
    }
    rail = rail
        .child(el().h(6.))
        .child(el().w_full().h(1.).fill(Color::srgb(0x2b2d31)))
        .child(el().h(8.));
    if full {
        rail.child(update_control(s, true))
    } else {
        rail.child(row().w_full().center().child(update_control(s, false)))
    }
}
pub fn badge(name: &str) -> El {
    let color = SILVER;
    let path = match name {
        "Codex" => {
            "M7 19Q2 19 2 14Q2 10 6 9Q7 3 13 4Q18 4 19 10Q23 11 22 15Q21 19 17 19Z M8 10L11 13L8 16 M13 16H16"
        }
        "Claude" => {
            "M12 2V22 M2 12H22 M5 5L19 19 M5 19L19 5 M8 3L16 21 M3 8L21 16 M3 16L21 8 M8 21L16 3"
        }
        "T3 Code" => "M3 6H12 M7.5 6V18 M15 6H20L16 11Q22 11 20 16Q19 19 14 17",
        "ChatGPT" => {
            "M12 2L21 7V17L12 22L3 17V7Z M12 7L17 10V15L12 18L7 15V10Z M12 7V2 M17 15L21 17 M7 15L3 17"
        }
        "OpenCode" => "M4 3H20V21H4Z M9 8H15V16H9Z",
        "Cursor" => "M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22",
        "Other listeners" => "M3 9Q12 0 21 9 M6 13Q12 7 18 13 M9 17Q12 14 15 17 M12 20V21",
        _ => "M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z",
    };
    el().size(36., 36.)
        .radius(8.)
        .center()
        .fill(Color::srgba((color << 8) | 27))
        .child(icon(path, color, 22.))
}
pub fn overview(s: &State, w: f32, short: bool) -> El {
    if short {
        let cell = (w - 2.) / 3.;
        let mut strip = row()
            .w_full()
            .radius(9.)
            .fill(Color::srgb(0x141517))
            .border(1., Color::srgb(0x0c0d0e))
            .shadow(1., 1., Color::srgba(0xffffff27));
        for (i, name, c) in [(3, "AI CPU", MINT), (1, "Memory", BLUE), (2, "GPU", LILAC)] {
            let value = chart_value(s, i).map_or("—".into(), |v| format!("{v:.1}%"));
            if i != 3 {
                strip = strip.child(el().w(1.).h(73.).fill(Color::srgb(LINE)))
            }
            strip = strip.child(
                row()
                    .w(cell - 1.)
                    .h(73.)
                    .padding(13.)
                    .center_y()
                    .gap(6.)
                    .child(
                        col()
                            .w(75.)
                            .gap(5.)
                            .child(label(chart_label(s, i, name), 10.5, 500., c))
                            .child(label(value, 21., 600., c)),
                    )
                    .child(graph(s, i, cell - 110., 34., c)),
            );
        }
        return strip;
    }
    let h = 112.;
    let left = (w * 0.61).floor();
    let cw = left - 40.;
    let mut chart = Shape::new();
    for i in 0..5 {
        let y = 1. + i as f32 * (h - 2.) / 4.;
        chart = chart.line([0., y], [cw, y], 0.8, LineCap::Butt, Color::srgb(0x2b2d30));
    }
    for (series, c) in [(0, BLUE), (3, MINT)] {
        let mut pts: Vec<_> = s
            .history
            .iter()
            .enumerate()
            .filter_map(|(j, v)| v[series].map(|n| (j, n)))
            .map(|(i, v)| {
                [
                    i as f32,
                    h - 3. - (h - 6.) * v.clamp(0., 100.) as f32 / 100.,
                ]
            })
            .collect();
        if pts.is_empty() {
            continue;
        }
        if pts.len() == 1 {
            pts.push([1., pts[0][1]])
        }
        let n = pts.len() - 1;
        for p in &mut pts {
            p[0] *= (cw - 5.) / (s.history.len().max(2) - 1) as f32
        }
        if series == 3 {
            let mut area = pts.clone();
            area.extend([[cw - 5., h], [0., h]]);
            chart = chart.fill(area, Color::srgba(0x78dbb422));
        }
        chart = chart.stroke(
            pts.clone(),
            if series == 3 { 2.5 } else { 1.5 },
            Color::srgb(c),
        );
        let [x, y] = pts[n];
        if series == 3 {
            chart = chart.line([x - 0.1, y], [x, y], 7., LineCap::Round, Color::srgb(MINT))
        }
    }
    let index = chart_index(s, 3);
    if let Some(j) = index {
        let x = (cw - 5.) * j as f32 / (s.history.len().max(2) - 1) as f32;
        chart = chart.line([x, 0.], [x, h], 1., LineCap::Butt, Color::srgb(INK));
    }
    let last = s.history.last().unwrap();
    let pct = |i: usize| {
        (if i == 0 || i == 3 {
            index.map_or(last[i], |j| s.history[j][i])
        } else {
            last[i]
        })
        .map_or("—".into(), |v| format!("{v:.1}%"))
    };
    let hero = col()
        .w(left)
        .padding(19.)
        .gap(10.)
        .radius(10.)
        .fill(Color::srgb(0x121315))
        .border(1., Color::srgb(0x08090a))
        .shadow(1., 1., Color::srgba(0xffffff30))
        .child(
            row()
                .center_y()
                .gap(7.)
                .child(label("AI CPU usage", 14., 500., MINT))
                .child(space())
                .child(label(
                    index.map_or("Now".into(), |j| {
                        format!("{}s ago", s.history.len() - 1 - j)
                    }),
                    12.,
                    450.,
                    FAINT,
                )),
        )
        .child(
            row()
                .center_y()
                .gap(12.)
                .child(label(pct(3), 34., 650., INK))
                .child(space())
                .child(label(format!("System  {}", pct(0)), 13., 500., BLUE)),
        )
        .child(chart_hover(
            canvas(chart.view_box(cw, h)).size(cw, h),
            3,
            cw - 5.,
        ));
    let rw = w - left - 14.;
    let mut side = col()
        .w(rw)
        .padding(19.)
        .radius(10.)
        .gap(13.)
        .fill(Color::srgb(PANEL))
        .border(1., Color::srgb(LINE));
    let gpu = &s.data["gpu"];
    for (name, i, c, sub) in [
        (
            "Memory",
            1,
            BLUE,
            format!(
                "{:.1} / {:.1} GiB",
                s.data["used_gib"].as_f64().unwrap_or(0.),
                s.data["total_gib"].as_f64().unwrap_or(0.)
            ),
        ),
        (
            "GPU",
            2,
            LILAC,
            gpu["celsius"].as_f64().map_or("Unavailable".into(), |v| {
                format!(
                    "{v:.0} °C  ·  {:.1} GiB VRAM",
                    gpu["used_mib"].as_f64().unwrap_or(0.) / 1024.
                )
            }),
        ),
    ] {
        if i == 2 {
            side = side.child(el().h(1.).w_full().fill(Color::srgb(LINE)))
        }
        side = side
            .child(
                row()
                    .center_y()
                    .child(label(name, 14., 550., INK))
                    .child(space())
                    .child(label(pct(i), 18., 600., c)),
            )
            .child(
                el().w_full()
                    .h(7.)
                    .radius(4.)
                    .fill(Color::srgb(0x101113))
                    .shadow(1., 1., Color::srgba(0xffffff25))
                    .child(
                        el().w((rw - 40.) * last[i].unwrap_or(0.) as f32 / 100.)
                            .h(7.)
                            .radius(4.)
                            .fill(Color::srgb(c)),
                    ),
            )
            .child(label(sub, 12., 500., FAINT));
    }
    row().w_full().gap(14.).child(hero).child(side)
}

pub fn tab(name: &str, selected: bool) -> El {
    row()
        .h(30.)
        .center()
        .gap(8.)
        .radius(7.)
        .clip_rounded(7.)
        .fill(Color::srgb(if selected { 0x303237 } else { BG }))
        .hover_fill(Color::srgb(if selected { 0x303237 } else { 0x232529 }))
        .child(el().w(1.))
        .child(label(
            name,
            13.,
            if selected { 600. } else { 450. },
            if selected { INK } else { FAINT },
        ))
        .child(el().w(1.))
        .role("button")
        .label(name.to_owned())
        .focusable(true)
}
pub fn toggle(name: &str, selected: bool) -> El {
    let mut check = el()
        .size(16., 16.)
        .radius(4.)
        .center()
        .border(1., Color::srgb(if selected { SILVER } else { 0x676a70 }))
        .fill(Color::srgb(if selected { SILVER } else { 0x141518 }));
    if selected {
        check = check.child(icon("M5 12L10 17L19 7", BG, 14.))
    }
    let mut node = row()
        .h(26.)
        .center_y()
        .gap(8.)
        .child(check)
        .role("checkbox")
        .checked(selected)
        .focusable(true)
        .hover_brightness(1.25);
    if !name.is_empty() {
        node = node.child(label(name, 13., 500., SILVER))
    }
    node
}
