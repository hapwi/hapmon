use super::*;
use rune::{LineCap, Shape, canvas};
pub const VIOLET: u32 = 0xad9aff;
const LAVENDER: u32 = 0xd2c7ff;

pub fn icon(path: &str, c: u32, size: f32) -> El {
    canvas(
        Shape::new()
            .stroke_svg(path, 1.85, LineCap::Round, Color::srgb(c))
            .view_box(24., 24.),
    )
    .size(size, size)
}
pub fn rail(s: &State, width: f32) -> El {
    let names = ["AI activity", "Storage", "Processes", "Windows"];
    let icons = [
        "M2 12H7L10 3L14 21L17 12H22",
        "M3 14L6 5H18L21 14V19H3Z M3 14H21 M7 17H8 M11 17H12",
        "M4 5H20 M4 12H20 M4 19H20 M8 3V7 M16 10V14 M10 17V21",
        "M3 4H21V20H3Z M3 9H21 M10 9V20",
    ];
    let full = width > 100.;
    let mut mark = row().gap(2.5).center_y();
    for h in [9., 17., 11., 23., 13.] {
        mark = mark.child(el().size(3., h).radius(1.5).fill(Color::srgb(0x151128)))
    }
    let mut brand = row().center_y().gap(10.).child(
        el().size(38., 38.)
            .center()
            .radius(12.)
            .fill(Color::srgb(VIOLET))
            .child(mark),
    );
    if full {
        brand = brand.child(label("Hapmon", 19., 700., INK))
    }
    let mut rail = col()
        .w(width)
        .h_full()
        .padding(13.)
        .gap(8.)
        .fill(Color::srgb(0x14151c))
        .child(el().h(6.))
        .child(brand)
        .child(el().h(20.));
    for i in 0..4 {
        let active = i == s.dash.page;
        let c = if active { LAVENDER } else { FAINT };
        let mut link = row()
            .w_full()
            .h(42.)
            .center_y()
            .gap(11.)
            .padding(10.)
            .radius(11.)
            .fill(Color::srgb(if active { 0x302947 } else { 0x14151c }))
            .child(icon(icons[i], c, 20.));
        if full {
            link = link.child(label(names[i], 14., 550., c))
        }
        rail = rail.child(
            link.label(names[i])
                .role("button")
                .focusable(true)
                .on_press(move |s: &mut State| s.dash.switch(i)),
        );
    }
    if full {
        let up = s.data["uptime_seconds"].as_u64().unwrap_or(0);
        rail = rail
            .child(space())
            .child(label("SYSTEM UPTIME", 10., 600., FAINT))
            .child(label(
                format!("{}h {:02}m", up / 3600, up / 60 % 60),
                16.,
                600.,
                INK,
            ))
            .child(el().h(5.));
    }
    rail
}
pub fn badge(name: &str) -> El {
    let (color, path) = match name {
        "Codex" => (
            0x8abfff,
            "M7 19Q2 19 2 14Q2 10 6 9Q7 3 13 4Q18 4 19 10Q23 11 22 15Q21 19 17 19Z M8 10L11 13L8 16 M13 16H16",
        ),
        "Claude" => (
            0xff9f79,
            "M12 2V22 M2 12H22 M5 5L19 19 M5 19L19 5 M8 3L16 21 M3 8L21 16 M3 16L21 8 M8 21L16 3",
        ),
        "T3 Code" => (
            0xd4a1ff,
            "M3 6H12 M7.5 6V18 M15 6H20L16 11Q22 11 20 16Q19 19 14 17",
        ),
        "ChatGPT" => (
            0x6ce0ba,
            "M12 2L21 7V17L12 22L3 17V7Z M12 7L17 10V15L12 18L7 15V10Z M12 7V2 M17 15L21 17 M7 15L3 17",
        ),
        "OpenCode" => (0xdee2f0, "M4 3H20V21H4Z M9 8H15V16H9Z"),
        "Cursor" => (
            0xe2dcff,
            "M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22",
        ),
        "Other listeners" => (
            0x97a4b8,
            "M3 9Q12 0 21 9 M6 13Q12 7 18 13 M9 17Q12 14 15 17 M12 20V21",
        ),
        _ => (GOLD, "M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z"),
    };
    el().size(36., 36.)
        .radius(11.)
        .center()
        .fill(Color::srgba((color << 8) | 27))
        .child(icon(path, color, 22.))
}
pub fn overview(s: &State, w: f32) -> El {
    let h = 112.;
    let left = (w * 0.61).floor();
    let cw = left - 40.;
    let mut chart = Shape::new();
    for i in 0..5 {
        let y = 1. + i as f32 * (h - 2.) / 4.;
        chart = chart.line([0., y], [cw, y], 0.8, LineCap::Butt, Color::srgb(0x33313f));
    }
    for (series, c) in [(0, 0x78788e), (3, VIOLET)] {
        let mut pts: Vec<_> = s
            .history
            .iter()
            .filter_map(|v| v[series])
            .enumerate()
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
            p[0] *= (cw - 5.) / n as f32
        }
        if series == 3 {
            let mut area = pts.clone();
            area.extend([[cw - 5., h], [0., h]]);
            chart = chart.fill(area, Color::srgba(0xa389ff32));
        }
        chart = chart.stroke(
            pts.clone(),
            if series == 3 { 2.5 } else { 1.5 },
            Color::srgb(c),
        );
        let [x, y] = pts[n];
        if series == 3 {
            chart = chart.line(
                [x - 0.1, y],
                [x, y],
                7.,
                LineCap::Round,
                Color::srgb(LAVENDER),
            )
        }
    }
    let last = s.history.last().unwrap();
    let pct = |i: usize| last[i].map_or("—".into(), |v| format!("{v:.1}%"));
    let hero = col()
        .w(left)
        .padding(19.)
        .gap(10.)
        .radius(18.)
        .fill(Color::srgb(0x1e1c2a))
        .border(1., Color::srgb(0x363145))
        .child(
            row()
                .center_y()
                .gap(7.)
                .child(label("AI CPU usage", 14., 550., LAVENDER))
                .child(space())
                .child(label(
                    format!("{} samples", s.history.len()),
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
                .child(label(format!("System  {}", pct(0)), 13., 500., FAINT)),
        )
        .child(canvas(chart.view_box(cw, h)).size(cw, h));
    let rw = w - left - 14.;
    let mut side = col()
        .w(rw)
        .padding(19.)
        .radius(18.)
        .gap(13.)
        .fill(Color::srgb(PANEL))
        .border(1., Color::srgb(LINE));
    let gpu = &s.data["gpu"];
    for (name, i, c, sub) in [
        (
            "Memory",
            1,
            SKY,
            format!(
                "{:.1} / {:.1} GiB",
                s.data["used_gib"].as_f64().unwrap_or(0.),
                s.data["total_gib"].as_f64().unwrap_or(0.)
            ),
        ),
        (
            "GPU",
            2,
            MINT,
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
                    .child(label(pct(i), 19., 650., c)),
            )
            .child(
                el().w_full()
                    .h(7.)
                    .radius(4.)
                    .fill(Color::srgb(0x32333e))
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
