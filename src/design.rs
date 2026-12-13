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
            (0x66686c, 0x3d3f43)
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
                    (0., Color::srgb(0x47494d)),
                    (0.16, Color::srgb(0x414348)),
                    (1., Color::srgb(0x313337)),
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
        bevel(col().radius(9.).padding(1.), 0x0e0f11, 0x414348).child(
            col()
                .radius(8.)
                .padding(1.)
                .fill(Color::srgb(0x111214))
                .child(cap),
        )
    }
}
pub fn update_pill(s: &State, full: bool) -> Option<El> {
    use update::Phase;
    let (title, glyph, description) = match &s.updater.phase {
        Phase::Ready(r) => (
            "Update",
            "M12 4V19M5 12L12 19L19 12",
            format!("Restart to update to {}", r.version),
        ),
        Phase::Downloading => (
            "Downloading…",
            "M12 4V18M6 12L12 18L18 12M4 21H20",
            "Downloading update".into(),
        ),
        Phase::Failed => (
            "Retry",
            "M20 10A8 8 0 1 0 19 16 M20 4V10H14",
            "Update unavailable. Retry".into(),
        ),
        _ => return None,
    };
    let blocked = s.dash.busy || s.dash.reviewing() || s.dash.loading > 0;
    let open = full && (s.updater.hovered || matches!(s.updater.phase, Phase::Downloading));
    let mut pill = row()
        .key("update-pill")
        .h(28.)
        .w(if open {
            if title == "Downloading…" { 133. } else { 88. }
        } else {
            28.
        })
        .center_y()
        .radius(14.)
        .clip_rounded(14.)
        .fill(Color::srgb(0x203449))
        .hover_fill(Color::srgb(0x29435e))
        .child(el().size(28., 28.).center().child(
            if matches!(s.updater.phase, Phase::Downloading) {
                spinner(16.)
            } else {
                icon(glyph, 0x92c8ff, 16.)
            },
        ));
    if open {
        pill = pill.child(label(title, 12., 550., 0xafd6ff));
    }
    let mut target = row()
        .w(if full { 146. } else { 28. })
        .h(28.)
        .center_y()
        .gap(6.)
        .child(pill)
        .role("button")
        .focusable(true)
        .label(description)
        .on_hover_change(|s: &mut State, inside, _| s.updater.hovered = inside);
    if full && !open {
        let hint = match &s.updater.phase {
            Phase::Ready(r) => format!("v{} ready", r.version),
            _ => "Retry update".into(),
        };
        target = target.child(label(hint, 11., 500., BLUE).w(0.).grow(1.));
    }
    if !blocked && !matches!(s.updater.phase, Phase::Downloading) {
        target = target.on_press(|s: &mut State, tx: &mut Tx| {
            tx.instant();
            if !s.dash.busy && !s.dash.reviewing() && s.dash.loading == 0 {
                s.updater.press();
            }
        });
    }
    Some(target)
}

pub fn rail(s: &State, width: f32, height: f32) -> El {
    let names = ["AI activity", "Storage", "Processes", "Windows", "Apps"];
    let icons = [
        "M2 12H7L10 3L14 21L17 12H22",
        "M3 14L6 5H18L21 14V19H3Z M3 14H21 M7 17H8 M11 17H12",
        "M3 5H21M3 12H21M3 19H21M8 3V7M16 10V14M10 17V21",
        "M3 4H21V20H3Z M3 9H21 M10 9V20",
        "M3 3H10V10H3Z M14 3H21V10H14Z M3 14H10V21H3Z M14 14H21V21H14Z",
    ];
    let full = width > 100.;
    let tall = height >= 480.;
    let bg = 0x151618;
    let mut mark = row().gap(2.).center_y();
    for h in [7., 14., 9., 19., 11.] {
        mark = mark.child(el().size(2.5, h).radius(1.25).fill(Color::srgb(0x202328)))
    }
    let mut brand = row().center_y().gap(10.).child(el().w(0.)).child(
        bevel(el().size(30., 30.).center().radius(8.), 0xe1e6ed, 0xa8b1be)
            .shadow(1., 2., Color::srgba(0x00000070))
            .child(mark),
    );
    if full {
        brand = brand.child(label("Hapmon", 17., 650., INK));
    }
    let pad = if full { 10. } else { 13. };
    let inner = width - 2. * pad;
    let mut rail = col()
        .w(width)
        .h_full()
        .padding(pad)
        .gap(4.)
        .fill(Color::srgb(bg))
        .child(el().h(if tall { 8. } else { 2. }))
        .child(if full { brand } else { brand.gap(5.) })
        .child(el().h(if tall { 18. } else { 6. }));
    for i in 0..5 {
        if i == 2 {
            rail = rail
                .child(el().h(if tall { 12. } else { 3. }))
                .child(el().w_full().h(1.).fill(Color::srgb(0x2a2c30)))
                .child(el().h(if tall { 12. } else { 3. }));
        }
        let active = i == s.dash.page;
        let mut link = row()
            .w(inner)
            .h(36.)
            .center_y()
            .gap(10.)
            .radius(8.)
            .child(el().w(0.))
            .child(icon(icons[i], if active { INK } else { FAINT }, 18.));
        if full {
            link = link.child(label(
                names[i],
                13.,
                if active { 600. } else { 450. },
                if active { INK } else { SILVER },
            ));
        }
        link = if active {
            bevel(link.border(1., Color::srgb(0x3b3d41)), 0x313337, 0x292b2f)
        } else {
            link.fill(Color::srgb(bg)).hover_fill(Color::srgb(0x222427))
        };
        rail = rail.child(
            link.key(format!("nav-{i}"))
                .role("button")
                .label(names[i])
                .focusable(true)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.dash.switch(i)
                }),
        );
    }
    rail = rail.child(space());
    if full && tall {
        let up = s.data["uptime_seconds"].as_u64().unwrap_or(0);
        rail = rail.child(
            row()
                .w_full()
                .padding(8.)
                .gap(7.)
                .center_y()
                .child(icon(
                    "M12 7V12L15 14M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12",
                    FAINT,
                    15.,
                ))
                .child(label("Uptime", 11., 450., FAINT))
                .child(space())
                .child(label(
                    format!("{}h {:02}m", up / 3600, up / 60 % 60),
                    11.,
                    500.,
                    SILVER,
                )),
        );
    }
    rail = rail.child(el().h(1.).w_full().fill(Color::srgb(0x2a2c30)));
    let mut footer = row().w_full().center_y().h(40.).gap(6.).child(el().w(0.));
    if let Some(pill) = update_pill(s, full) {
        footer = footer.child(pill);
    } else if full {
        footer = footer.child(label(
            format!("Hapmon  v{}", env!("CARGO_PKG_VERSION")),
            11.,
            450.,
            FAINT,
        ));
    }
    rail.child(footer.key("rail-footer"))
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
    col()
        .h(31.)
        .center()
        .gap(5.)
        .child(
            row()
                .center()
                .gap(6.)
                .child(el().w(1.))
                .child(label(
                    name,
                    13.,
                    if selected { 600. } else { 450. },
                    if selected { INK } else { FAINT },
                ))
                .child(el().w(1.)),
        )
        .child(
            el().w_full()
                .h(2.)
                .radius(1.)
                .fill(Color::srgb(if selected { SILVER } else { LINE })),
        )
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .hover_brightness(1.35)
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
