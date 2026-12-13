use super::*;
use crate::storage::{self, Disk};
use std::{collections::BTreeMap, process::Command};

pub enum Update {
    Item(Disk),
    Scan,
    Review(Result<Disk, &'static str>),
    Done(Result<(), &'static str>),
}
pub struct Dashboard {
    pub page: usize,
    pub expanded: String,
    pub disks: Vec<Disk>,
    pub pending: Option<Disk>,
    pub notice: String,
    pub busy: bool,
    pub tx: mpsc::Sender<Update>,
    rx: mpsc::Receiver<Update>,
    pub tab: usize,
}
impl Dashboard {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            page: 0,
            expanded: String::new(),
            disks: vec![],
            pending: None,
            notice: String::new(),
            busy: false,
            tx,
            rx,
            tab: 0,
        }
    }
    pub fn scan(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.disks.clear();
        self.pending = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            storage::scan(|d| {
                let _ = tx.send(Update::Item(d));
            });
            let _ = tx.send(Update::Scan);
        });
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(update) = self.rx.try_recv() {
            changed = true;
            self.busy = false;
            match update {
                Update::Item(d) => {
                    self.disks.push(d);
                    self.busy = true;
                }
                Update::Scan => {
                    if self.notice.starts_with("Completed") {
                        self.notice = "Completed. Sizes refreshed.".into()
                    }
                }
                Update::Review(Ok(d)) => {
                    if self.page == 1 {
                        self.pending = Some(d)
                    }
                }
                Update::Review(Err(e)) | Update::Done(Err(e)) => self.notice = e.into(),
                Update::Done(Ok(())) => {
                    self.notice = "Completed. Refreshing sizes…".into();
                    self.scan();
                }
            }
        }
        if changed {
            self.disks.sort_by_key(|d| std::cmp::Reverse(d.bytes))
        }
        changed
    }
    pub fn switch(&mut self, page: usize) {
        self.page = page;
        self.pending = None;
        self.notice.clear()
    }
}
fn bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GiB", n as f64 / 1073741824.)
    } else {
        format!("{:.1} MiB", n as f64 / 1048576.)
    }
}
pub fn nav(s: &State, compact: bool) -> El {
    let mut bar = row().gap(if compact { 2. } else { 6. }).center_y();
    let tabs = if compact {
        ["AI", "Disk", "All", "Win"]
    } else {
        ["AI activity", "Storage", "Processes", "Windows"]
    };
    for (i, name) in tabs.iter().enumerate() {
        bar = bar
            .child(button(name, s.dash.page == i).on_press(move |s: &mut State| s.dash.switch(i)));
    }
    bar
}
fn folder(d: &Disk) -> String {
    let home = std::env::var_os("HOME").unwrap_or_default();
    d.path
        .strip_prefix(home)
        .map(|p| format!("~/{}", p.display()))
        .unwrap_or_else(|_| d.path.display().to_string())
}
fn open(d: &Disk) -> El {
    let path = d.path.clone();
    button("Open", false).on_press(move |_: &mut State| {
        let path = path.clone();
        thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(path).status();
        });
    })
}
fn disk_view(s: &State, w: f32) -> El {
    let dash = &s.dash;
    if let Some(d) = &dash.pending {
        let mut box_=col().w_full().gap(14.).padding(18.).fill(Color::srgb(PANEL)).radius(14.)
            .child(label(if d.build{"Move build folder to Trash?"}else{"Remove clean Git worktree?"},20.,650.,INK))
            .child(text(folder(d)).color(Color::srgb(SKY)))
            .child(label(format!("{}   /   {}",d.kind,bytes(d.bytes)),14.,550.,INK))
            .child(text(if d.build{"Review the contents first. This moves the entire folder, including any custom files. Space is freed only when you empty Trash."}else{"Git will permanently remove this checkout and its worktree metadata. The merged branch is kept. This bypasses Trash."}).color(Color::srgb(GOLD)));
        box_ = box_.child(
            row()
                .gap(8.)
                .child(button("Cancel", true).on_press(|s: &mut State| s.dash.pending = None))
                .child(open(d))
                .child(
                    button(
                        if d.build {
                            "Move to Trash"
                        } else {
                            "Remove checkout"
                        },
                        false,
                    )
                    .on_press(|s: &mut State| {
                        if let Some(d) = s.dash.pending.take() {
                            let tx = s.dash.tx.clone();
                            s.dash.busy = true;
                            thread::spawn(move || {
                                let _ = tx.send(Update::Done(storage::cleanup(&d)));
                            });
                        }
                    }),
                ),
        );
        return box_;
    }
    let mut filters = row().gap(4.).center_y();
    for (i, name) in ["Tools", "Builds", "Worktrees", "Shared"]
        .into_iter()
        .enumerate()
    {
        filters = filters.child(button(name, dash.tab == i).on_press(move |s: &mut State| {
            s.dash.tab = i;
            s.dash.notice.clear()
        }));
    }
    let mut content = col().gap(10.).w_full().child(filters);
    let items: Vec<_> = dash
        .disks
        .iter()
        .filter(|d| match dash.tab {
            1 => d.build,
            2 => d.repo.is_some(),
            3 => d.tool == "Shared",
            _ => !d.build && d.repo.is_none() && d.tool != "Shared",
        })
        .collect();
    let total = items.iter().map(|d| d.bytes).sum();
    let mut summary = row()
        .center_y()
        .gap(10.)
        .child(label(
            format!("{}   /   {} folders", bytes(total), items.len()),
            16.,
            600.,
            INK,
        ))
        .child(space());
    if dash.busy {
        summary = summary.child(label("Scanning…", 13., 500., GOLD))
    } else {
        summary = summary.child(button("Rescan", false).on_press(|s: &mut State| {
            s.dash.notice.clear();
            s.dash.scan()
        }));
    }
    let mut bar = row().h(11.).w_full();
    let palette = [design::VIOLET, SKY, MINT, GOLD, 0xf08bad, 0x656b88];
    if total > 0 {
        for (i, d) in items.iter().enumerate() {
            bar = bar.child(
                el().h(11.)
                    .w((w - 38.) * (d.bytes as f32 / total as f32))
                    .fill(Color::srgb(palette[i.min(5)])),
            );
        }
    }
    content = content.child(
        col()
            .padding(18.)
            .radius(15.)
            .gap(15.)
            .fill(Color::srgb(PANEL))
            .child(summary)
            .child(bar),
    );
    let info = match dash.tab {
        1 => "Builds inside worktrees are also counted there. Review before moving to Trash.",
        2 => "Includes builds. Review checks for activity, local files and unmerged commits.",
        3 => "Shared by multiple projects. These sizes cannot be attributed to a single AI tool.",
        _ => "Includes sessions, models and app data. Open a folder to inspect it.",
    };
    content = content.child(
        text(if dash.notice.is_empty() {
            info.to_owned()
        } else {
            dash.notice.clone()
        })
        .font(TextStyle::new(13., 500.))
        .color(Color::srgb(if dash.notice.is_empty() {
            FAINT
        } else {
            GOLD
        })),
    );
    let mut list = col().w_full();
    for (index, d) in items.into_iter().enumerate() {
        let mut line = row()
            .h(70.)
            .center_y()
            .child(
                el().size(8., 8.)
                    .radius(4.)
                    .fill(Color::srgb(palette[index.min(5)])),
            )
            .gap(8.)
            .child(
                col()
                    .w(0.)
                    .grow(1.)
                    .gap(5.)
                    .child(label(
                        format!(
                            "{}   ·   {}   ·   {}d",
                            if d.build || d.repo.is_some() {
                                d.path
                                    .parent()
                                    .and_then(|p| p.file_name())
                                    .and_then(|p| p.to_str())
                                    .unwrap_or(&d.tool)
                            } else {
                                &d.tool
                            },
                            d.kind,
                            d.age
                        ),
                        14.,
                        600.,
                        INK,
                    ))
                    .child(label(folder(d), 12., 450., FAINT)),
            )
            .child(
                label(
                    format!("{}{}", if d.partial { "≥ " } else { "" }, bytes(d.bytes)),
                    14.,
                    600.,
                    SKY,
                )
                .w(90.),
            );
        if w > 480. {
            line = line.child(open(d))
        }
        if !dash.busy
            && (d.repo.is_some()
                || d.build && matches!(d.kind.as_str(), "target" | "node_modules" | ".next"))
        {
            let disk = d.clone();
            line = line.child(button("Review", true).on_press(move |s: &mut State| {
                if s.dash.busy {
                    return;
                }
                s.dash.busy = true;
                s.dash.notice.clear();
                let tx = s.dash.tx.clone();
                let d = disk.clone();
                thread::spawn(move || {
                    let _ = tx.send(Update::Review(storage::check(&d).map(|_| d)));
                });
            }));
        }
        list = list
            .child(line)
            .child(el().h(1.).w_full().fill(Color::srgb(LINE)));
    }
    content.grow(1.).min_h(0.).child(
        col()
            .key(format!("disk-{}", dash.tab))
            .min_h(0.)
            .grow(1.)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

pub fn view(s: &State, w: f32) -> El {
    if s.dash.page == 1 {
        return disk_view(s, w);
    }
    let mut groups: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for p in s.data["processes"].as_array().into_iter().flatten() {
        if let Some(tool) = p["tool"].as_str() {
            groups.entry(tool).or_default().push(p)
        } else if !p["ports"].is_null() {
            groups.entry("Other listeners").or_default().push(p)
        }
    }
    let mut list = col().w_full();
    let mut groups: Vec<_> = groups
        .into_iter()
        .map(|(name, rows)| {
            let mem: u64 = rows.iter().filter_map(|r| r["rss_kib"].as_u64()).sum();
            let cpu: f64 = rows.iter().filter_map(|r| r["cpu_percent"].as_f64()).sum();
            (name, rows, mem, cpu)
        })
        .collect();
    groups.sort_by_key(|(n, _, m, _)| (*n == "Other listeners", std::cmp::Reverse(*m)));
    let mut body = col().gap(12.).w_full().grow(1.).min_h(0.);
    let ai: Vec<_> = groups.iter().filter(|g| g.0 != "Other listeners").collect();
    let cpu: f64 = ai.iter().map(|g| g.3).sum();
    let mem = ai.iter().map(|g| g.2 * 1024).sum();
    let mut summary = row()
        .center_y()
        .gap(8.)
        .child(label("Running tools", 17., 650., INK))
        .child(
            el().size(24., 22.)
                .radius(7.)
                .center()
                .fill(Color::srgb(0x302947))
                .child(label(ai.len().to_string(), 12., 650., design::VIOLET)),
        )
        .child(space());
    if w > 540. {
        summary = summary.child(label(
            format!("{cpu:.1}% CPU    /    {} RSS", bytes(mem)),
            13.,
            500.,
            FAINT,
        ))
    }
    body = body.child(summary);
    let mut columns = row()
        .h(32.)
        .center_y()
        .gap(8.)
        .child(label("APPLICATION", 11., 600., FAINT).w(0.).grow(1.));
    if w > 540. {
        columns = columns.child(label("PROCESSES", 11., 600., FAINT).w(92.))
    }
    columns = columns
        .child(label("CPU", 11., 600., FAINT).w(64.))
        .child(label("MEMORY", 11., 600., FAINT).w(84.));
    if w > 540. {
        columns = columns.child(label("ON DISK", 11., 600., FAINT).w(88.))
    }
    list = list.child(columns);
    if ai.is_empty() {
        list = list.child(label(
            "No recognized AI processes running",
            14.,
            500.,
            FAINT,
        ))
    }
    for (name, mut rows, mem, cpu) in groups {
        let expanded = s.dash.expanded == name;
        let disk: u64 = s
            .dash
            .disks
            .iter()
            .filter(|d| d.tool == name)
            .map(|d| d.bytes)
            .sum();
        let title = name.to_string();
        let mut head = row().center_y().h(65.).w_full().gap(8.).child(design::icon(
            if expanded {
                "M5 9L12 16L19 9"
            } else {
                "M9 5L16 12L9 19"
            },
            FAINT,
            14.,
        ));
        if w > 440. {
            head = head.child(design::badge(name)).child(el().w(3.))
        }
        head = head.child(label(name, 15., 600., INK).w(0.).grow(1.));
        if w > 540. {
            head = head.child(label(rows.len().to_string(), 14., 500., FAINT).w(92.))
        }
        head = head
            .child(label(format!("{cpu:.1}%"), 14., 550., design::VIOLET).w(64.))
            .child(label(bytes(mem * 1024), 14., 550., INK).w(84.));
        if w > 540. {
            head = head.child(
                label(
                    if disk > 0 {
                        bytes(disk)
                    } else if s.dash.busy {
                        "Scanning".into()
                    } else {
                        "—".into()
                    },
                    14.,
                    500.,
                    FAINT,
                )
                .w(88.),
            )
        }
        let mut panel = col()
            .w_full()
            .child(el().h(1.).w_full().fill(Color::srgb(LINE)))
            .child(head.on_press(move |s: &mut State| {
                s.dash.expanded = if s.dash.expanded == title {
                    String::new()
                } else {
                    title.clone()
                };
            }));
        if expanded {
            rows.sort_by(|a, b| {
                b["cpu_percent"]
                    .as_f64()
                    .unwrap_or(0.)
                    .total_cmp(&a["cpu_percent"].as_f64().unwrap_or(0.))
            });
            for p in rows {
                let ports = p["ports"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .map(|v| format!(":{v}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                let folder = p["folder"].as_str().unwrap_or("");
                let pid = p["pid"].as_u64().unwrap_or(0);
                let mut line = row()
                    .h(52.)
                    .center_y()
                    .gap(8.)
                    .child(
                        col()
                            .w(0.)
                            .grow(1.)
                            .gap(3.)
                            .child(label(
                                format!(
                                    "{}{}  {ports}",
                                    if p["inherited"] == true { "↳ " } else { "" },
                                    p["name"].as_str().unwrap_or("")
                                ),
                                14.,
                                550.,
                                INK,
                            ))
                            .child(label(format!("PID {pid}   {folder}"), 12., 450., FAINT)),
                    )
                    .child(label(usage(p, "cpu_percent"), 13., 550., MINT).w(58.))
                    .child(label(usage(p, "rss_kib"), 13., 550., SKY).w(82.));
                if w > 540. {
                    let mut action = el().w(110.);
                    if let Some(addr) = s.data["windows"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|v| v["pid"] == pid)
                        .and_then(|v| v["address"].as_str())
                    {
                        action = action.child(focus(addr))
                    }
                    line = line.child(action);
                }
                panel = panel
                    .child(el().w_full().h(1.).fill(Color::srgb(LINE)))
                    .child(line);
            }
        }
        list = list.child(panel);
    }
    body.child(
        col()
            .key("activity")
            .padding(15.)
            .fill(Color::srgb(PANEL))
            .radius(16.)
            .min_h(0.)
            .grow(1.)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}
