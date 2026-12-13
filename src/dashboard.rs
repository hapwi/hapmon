use super::*;
use crate::github::History;
use crate::storage::cleanup;
use crate::storage::{self, Action, Disk, Plan};
use rune::{TextEdit, text_input};
use std::{collections::BTreeMap, process::Command};
use std::{collections::HashSet, path::PathBuf};

pub enum Update {
    Item(Disk),
    History(PathBuf, Option<String>, History),
    Signal(String),
    Scan(bool),
    Progress(PathBuf, String),
    Removed(PathBuf),
    Measured(PathBuf, (u64, u64), u64, bool, String, u64),
    AutoDone(usize, usize, Vec<PathBuf>),
    Breakdown(PathBuf, Vec<(String, u64)>),
    MeasuredAll,
    Trash(
        Result<Vec<storage::TrashItem>, &'static str>,
        Option<&'static str>,
    ),
    Review(Result<(Vec<Plan>, Vec<String>), String>),
    Done(String, String, Vec<PathBuf>),
}
pub struct Dashboard {
    pub page: usize,
    pub hovered: bool,
    pub expanded: String,
    show_all: bool,
    pub disks: Vec<Disk>,
    pending: Vec<Plan>,
    selected: std::collections::HashSet<std::path::PathBuf>,
    delete_branch: HashSet<PathBuf>,
    query: TextEdit,
    pub loading: usize,
    history: BTreeMap<PathBuf, History>,
    pub stop: Option<Value>,
    pub status: String,
    armed: bool,
    pub scanning: bool,
    refreshing: Option<Vec<Disk>>,
    removed_during_scan: Vec<PathBuf>,
    active: Option<PathBuf>,
    success: Option<(String, std::time::Instant)>,
    pub notice: String,
    pub busy: bool,
    pub tx: mpsc::Sender<Update>,
    rx: mpsc::Receiver<Update>,
    pub tab: usize,
    details: Option<PathBuf>,
    trash: Option<Vec<storage::TrashItem>>,
    trash_confirm: bool,
    pub chart: Option<(usize, f32)>,
    segment: Option<usize>,
    auto: bool,
    old_only: bool,
    auto_report: String,
    breakdown: Option<Vec<(String, u64)>>,
}
impl Dashboard {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            page: 0,
            hovered: false,
            expanded: String::new(),
            show_all: false,
            disks: vec![],
            pending: vec![],
            selected: Default::default(),
            delete_branch: Default::default(),
            query: TextEdit::new(""),
            loading: 0,
            history: Default::default(),
            stop: None,
            status: String::new(),
            armed: false,
            scanning: false,
            refreshing: None,
            removed_during_scan: vec![],
            active: None,
            success: None,
            notice: String::new(),
            busy: false,
            tx,
            rx,
            tab: 0,
            details: None,
            trash: None,
            trash_confirm: false,
            chart: None,
            segment: None,
            auto: cleanup::enabled(),
            old_only: false,
            auto_report: String::new(),
            breakdown: None,
        }
    }
    pub fn showing_success(&self) -> bool {
        self.success.is_some()
    }
    fn load_trash(&mut self, empty: bool) {
        if self.busy || (empty && !self.trash_confirm) {
            return;
        }
        self.trash_confirm = false;
        let entries = if empty {
            self.trash.take().unwrap_or_default()
        } else {
            vec![]
        };
        self.busy = true;
        self.notice = if empty {
            "Emptying Trash…"
        } else {
            "Checking Trash…"
        }
        .into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let error = if empty {
                storage::empty_trash(&entries).err()
            } else {
                None
            };
            let _ = tx.send(Update::Trash(storage::trash_items(), error));
        });
    }
    pub fn scan(&mut self) {
        if self.busy || self.scanning {
            return;
        }
        self.scanning = true;
        self.details = None;
        self.success = None;
        self.refreshing = (!self.disks.is_empty()).then(Vec::new);
        self.removed_during_scan.clear();
        self.pending.clear();
        let tx = self.tx.clone();
        let auto = self.auto;
        thread::spawn(move || {
            storage::scan(|d| {
                let _ = tx.send(Update::Item(d));
            });
            let _ = tx.send(Update::Scan(auto));
        });
    }
    fn remeasure(&mut self, paths: &[PathBuf]) {
        let parents: Vec<_> = self
            .disks
            .iter()
            .filter(|d| paths.iter().any(|path| path.starts_with(&d.path)))
            .map(|d| (d.path.clone(), d.identity))
            .collect();
        if parents.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        self.loading += 1;
        thread::spawn(move || {
            for (path, id) in parents {
                if let Some((size, partial, changed, age)) = storage::measure(&path) {
                    let _ = tx.send(Update::Measured(path, id, size, partial, changed, age));
                }
            }
            let _ = tx.send(Update::MeasuredAll);
        });
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if self
            .success
            .as_ref()
            .is_some_and(|(_, start)| start.elapsed().as_secs() >= 4)
        {
            self.success = None;
            changed = true;
        }
        while let Ok(update) = self.rx.try_recv() {
            changed = true;
            match update {
                Update::Item(d) => {
                    if !self
                        .removed_during_scan
                        .iter()
                        .any(|p| d.path.starts_with(p))
                    {
                        if let Some(batch) = &mut self.refreshing {
                            batch.push(d);
                        } else {
                            self.disks.push(d);
                        }
                    }
                }
                Update::Measured(path, id, bytes, partial, last_changed, age) => {
                    if let Some(d) = self
                        .disks
                        .iter_mut()
                        .find(|d| d.path == path && d.identity == id)
                    {
                        d.bytes = bytes;
                        d.partial = partial;
                        d.last_changed = last_changed;
                        d.age = age;
                    }
                }
                Update::MeasuredAll => self.loading = self.loading.saturating_sub(1),
                Update::Progress(path, message) => {
                    self.active = Some(path);
                    self.notice = message;
                }
                Update::Removed(path) => {
                    self.selected.remove(&path);
                    self.history.remove(&path);
                    self.disks.retain(|d| !d.path.starts_with(&path));
                    if let Some(batch) = &mut self.refreshing {
                        batch.retain(|d| !d.path.starts_with(&path));
                    }
                    if self.scanning {
                        self.removed_during_scan.push(path);
                    }
                }
                Update::History(path, head, message) => {
                    self.loading = self.loading.saturating_sub(1);
                    if self.disks.iter().any(|d| d.path == path && d.head == head) {
                        self.history.insert(path, message);
                    }
                }
                Update::Signal(message) => {
                    self.loading = self.loading.saturating_sub(1);
                    self.status = message;
                }
                Update::Trash(result, error) => {
                    self.busy = false;
                    self.notice = error
                        .or_else(|| result.as_ref().err().copied())
                        .unwrap_or_default()
                        .into();
                    self.trash = result.ok();
                }
                Update::Breakdown(path, rows) => {
                    self.loading = self.loading.saturating_sub(1);
                    if self.details.as_ref() == Some(&path) {
                        self.breakdown = Some(rows);
                    }
                }
                Update::AutoDone(done, skipped, paths) => {
                    self.active = None;
                    self.busy = false;
                    self.notice.clear();
                    self.auto_report =
                        format!("Last scan · {done} moved to Trash · {skipped} skipped");
                    self.remeasure(&paths);
                    if self.tab == 4 {
                        self.load_trash(false);
                    }
                }
                Update::Scan(auto) => {
                    self.scanning = false;
                    if let Some(batch) = self.refreshing.take() {
                        self.history.retain(|path, _| {
                            batch.iter().any(|d| {
                                &d.path == path
                                    && self.disks.iter().any(|old| {
                                        old.path == d.path
                                            && old.head == d.head
                                            && old.kind == d.kind
                                    })
                            })
                        });
                        self.selected
                            .retain(|path| batch.iter().any(|d| &d.path == path));
                        self.disks = batch;
                    }
                    let paths = std::mem::take(&mut self.removed_during_scan);
                    if !paths.is_empty() {
                        self.remeasure(&paths);
                    }
                    if auto
                        && self.auto
                        && !self.busy
                        && !self.reviewing()
                        && self.selected.is_empty()
                    {
                        self.auto_clean();
                    }
                }
                Update::Review(result) => {
                    self.active = None;
                    self.busy = false;
                    self.armed = false;
                    self.delete_branch.clear();
                    if self.page == 1 {
                        match result {
                            Ok((plans, blocked)) => {
                                self.details = None;
                                self.delete_branch.extend(plans.iter().filter_map(|plan| {
                                    matches!(
                                        plan.action,
                                        Action::Checkout {
                                            protected: false,
                                            ..
                                        }
                                    )
                                    .then(|| plan.disk.path.clone())
                                }));
                                self.pending = plans;
                                self.notice = blocked.join("\n");
                            }
                            Err(error) => {
                                let n = error.lines().count();
                                self.notice = if n > 1 {
                                    format!(
                                        "Skipped {n} folders. {}",
                                        error
                                            .lines()
                                            .next()
                                            .unwrap_or_default()
                                            .split(" — ")
                                            .last()
                                            .unwrap_or_default()
                                    )
                                } else {
                                    error
                                };
                            }
                        }
                    }
                }
                Update::Done(message, errors, paths) => {
                    if !self.scanning {
                        self.remeasure(&paths);
                    }
                    self.busy = false;
                    self.active = None;
                    self.notice = errors;
                    if !message.is_empty() {
                        self.success = Some((message, std::time::Instant::now()));
                    }
                }
            }
        }
        if changed {
            self.disks.sort_by_key(|d| std::cmp::Reverse(d.bytes))
        }
        changed
    }
    fn auto_clean(&mut self) {
        let items: Vec<_> = self
            .disks
            .iter()
            .filter(|d| cleanup::old(d))
            .cloned()
            .collect();
        if items.is_empty() {
            self.auto_report = "Last scan · No caches older than 30 days".into();
            return;
        }
        self.busy = true;
        self.notice = "Checking old caches…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let total = items.len();
            let mut moved = Vec::new();
            for (i, d) in items.into_iter().enumerate() {
                let path = d.path.clone();
                let _ = tx.send(Update::Progress(
                    path.clone(),
                    format!("Checking old cache {} of {total}", i + 1),
                ));
                if cleanup::automatic(d).is_ok() && matches!(path.try_exists(), Ok(false)) {
                    let _ = tx.send(Update::Removed(path.clone()));
                    moved.push(path);
                }
            }
            let _ = tx.send(Update::AutoDone(moved.len(), total - moved.len(), moved));
        });
    }
    fn review(&mut self, items: Vec<Disk>) {
        if self.busy || items.is_empty() {
            return;
        }
        self.busy = true;
        self.success = None;
        self.notice = "Checking folders…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut plans = Vec::new();
            let mut blocked = Vec::new();
            let total = items.len();
            for (i, d) in items.into_iter().enumerate() {
                let _ = tx.send(Update::Progress(
                    d.path.clone(),
                    format!("Checking folder {} of {total}", i + 1),
                ));
                let name = folder(&d);
                match Plan::inspect(d) {
                    Ok(plan) => plans.push(plan),
                    Err(e) => blocked.push(format!("{name} — {e}")),
                }
            }
            let plans = if plans.is_empty() {
                Err(blocked.join("\n"))
            } else {
                Ok((plans, blocked))
            };
            let _ = tx.send(Update::Review(plans));
        });
    }
    fn confirm(&mut self) {
        if self.pending.is_empty() || self.busy {
            return;
        }
        if !self.armed {
            self.armed = true;
            return;
        }
        let plans = std::mem::take(&mut self.pending);
        let delete = std::mem::take(&mut self.delete_branch);
        self.busy = true;
        self.notice = "Preparing cleanup…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let total = plans.len();
            let (verb, past) = match plans[0].action {
                Action::Trash => ("Moving to Trash", "Moved to Trash"),
                Action::Cache => ("Clearing cache", "Cleared"),
                Action::Checkout { .. } => ("Removing project copy", "Removed"),
            };
            let mut done = 0;
            let mut affected = vec![];
            let mut errors = vec![];
            for (i, plan) in plans.into_iter().enumerate() {
                let d = &plan.disk;
                let title = if d.subject.is_empty() {
                    d.kind.as_str()
                } else {
                    d.subject.as_str()
                };
                let _ = tx.send(Update::Progress(
                    d.path.clone(),
                    format!("{verb}  ·  {} of {total}  ·  {title}", i + 1),
                ));
                let result = plan.execute(delete.contains(&d.path));
                affected.push(d.path.clone());
                if matches!(d.path.try_exists(), Ok(false)) {
                    let _ = tx.send(Update::Removed(d.path.clone()));
                    if result.is_ok() {
                        done += 1;
                    }
                } else if result.is_ok() {
                    errors.push(format!("{} is still present or was recreated.", d.kind));
                }
                if let Err(e) = result {
                    errors.push(format!("{} — {e}", d.kind));
                }
            }
            let message = if done == 0 {
                String::new()
            } else {
                format!("{past}  ·  {}", count(done, "folder", "folders"))
            };
            let _ = tx.send(Update::Done(message, errors.join("\n"), affected));
        });
    }
    pub fn reviewing(&self) -> bool {
        !self.pending.is_empty() || self.stop.is_some() || self.trash_confirm
    }
    pub fn search(&self, width: f32) -> El {
        row()
            .w(width)
            .h(34.)
            .padding(7.)
            .gap(6.)
            .center_y()
            .radius(7.)
            .fill(Color::srgb(0x111214))
            .border(1., Color::srgb(LINE))
            .child(design::icon(
                "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21",
                FAINT,
                15.,
            ))
            .child(
                text_input(&self.query, TextStyle::new(13., 450.))
                    .key("search")
                    .label("Search")
                    .single_line()
                    .grow(1.)
                    .color(Color::srgb(INK))
                    .placeholder("Search", Color::srgb(FAINT))
                    .on_edit(|s: &mut State| &mut s.dash.query),
            )
    }
    pub fn matches(&self, haystack: &str) -> bool {
        let q = self.query.text.trim();
        if q.is_empty() {
            return true;
        }
        let lower = haystack.to_lowercase();
        q.to_lowercase()
            .split_whitespace()
            .all(|word| lower.contains(word))
    }
    pub fn matches_process(&self, p: &Value) -> bool {
        if let Some(port) = self
            .query
            .text
            .trim()
            .strip_prefix(':')
            .and_then(|v| v.parse::<u16>().ok())
        {
            return p["ports"]
                .as_array()
                .is_some_and(|ports| ports.iter().any(|n| n.as_u64() == Some(port as u64)));
        }
        self.query.text.trim().is_empty()
            || self.matches(
                &[
                    "name",
                    "folder",
                    "tool",
                    "project",
                    "project_name",
                    "app",
                    "workspace",
                    "pid",
                    "addresses",
                    "server",
                ]
                .iter()
                .filter_map(|k| p.get(k))
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            )
    }
    pub fn server_selected(&self, port: u64) -> bool {
        self.page == 0 && self.query.text == format!(":{port}")
    }
    pub fn toggle_server(&mut self, port: u64) {
        let clear = self.server_selected(port);
        self.switch(0);
        if !clear {
            self.query = TextEdit::new(format!(":{port}"));
        }
    }
    pub fn show_builds(&mut self, dir: &std::path::Path) {
        self.switch(1);
        self.tab = 1;
        self.details = None;
        self.selected.clear();
        let home = std::env::var_os("HOME").unwrap_or_default();
        let path = dir
            .strip_prefix(home)
            .map(|p| format!("~/{}", p.display()))
            .unwrap_or_else(|_| dir.display().to_string());
        self.query = TextEdit::new(format!("{path}/"));
    }
    pub fn switch(&mut self, page: usize) {
        self.query = TextEdit::new("");
        self.stop = None;
        self.status.clear();
        self.page = page;
        self.success = None;
        self.chart = None;
        self.segment = None;
        self.trash_confirm = false;
        self.hovered = false;
        self.pending.clear();
        if !self.busy {
            self.notice.clear()
        }
    }
}
pub(super) fn bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GiB", n as f64 / 1073741824.)
    } else if n >= 1 << 20 {
        format!("{:.1} MiB", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{n} B")
    }
}
pub fn nav(s: &State, compact: bool) -> El {
    let mut bar = row().gap(if compact { 2. } else { 6. }).center_y();
    let tabs = if compact {
        ["AI", "Disk", "All", "Win", "Apps"]
    } else {
        ["AI activity", "Storage", "Processes", "Windows", "Apps"]
    };
    for (i, name) in tabs.iter().enumerate() {
        bar = bar.child(
            design::tab(name, s.dash.page == i).on_press(move |s: &mut State| s.dash.switch(i)),
        );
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
fn folder_action(d: &Disk) -> impl Fn(&mut State) + 'static {
    let path = d.path.clone();
    move |_| {
        let path = path.clone();
        thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(path).status();
        });
    }
}
fn storage_action(title: &str, icon: &str) -> El {
    row()
        .center_y()
        .gap(6.)
        .padding(6.)
        .radius(5.)
        .child(design::icon(icon, SKY, 16.))
        .child(label(title, 13., 500., INK))
        .role("button")
        .label(title)
        .focusable(true)
        .hover_fill(Color::srgb(0x34363a))
        .press_brightness(0.85)
}
fn note(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .font(TextStyle::new(13., 450.))
        .color(Color::srgb(color))
}

fn count(n: u64, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

const RISK: u32 = 0xffafa1;

fn review_view(dash: &Dashboard, w: f32) -> El {
    let n = dash.pending.len() as u64;
    let branches = dash.delete_branch.len() as u64;
    let (title, warning, action) = match &dash.pending[0].action {
        Action::Cache => (
            "Clear saved downloads?",
            "These downloads are permanently deleted. You may need internet access to download packages or browsers again. Shared files may free less space than shown.",
            "Clear permanently",
        ),
        Action::Trash if dash.pending[0].disk.tool == "Cleanup" => (
            "Move these caches to Trash?",
            "Apps can download these files again. Chats and projects stay put. Empty Trash separately to free space.",
            "Move to Trash",
        ),
        Action::Trash => (
            "Move build files to Trash?",
            "Everything in these folders moves to Trash, including files you added. Space is freed when you empty the Trash.",
            "Move to Trash",
        ),
        Action::Checkout { .. } => (
            if n == 1 {
                "Remove this project copy?"
            } else {
                "Remove these project copies?"
            },
            if branches > 0 {
                "This permanently removes the selected copies, all their files and the checked local branches. Your main project and remote branches stay intact."
            } else {
                "This permanently removes the selected folders and all their files. All branches will be kept."
            },
            if branches > 0 {
                if branches == 1 {
                    "Delete files and branch"
                } else {
                    "Delete files and branches"
                }
            } else {
                "Delete permanently"
            },
        ),
    };
    let size = bytes(dash.pending.iter().map(|p| p.disk.bytes).sum());
    let mut folders = count(n, "folder", "folders");
    if branches > 0 {
        folders.push_str(&format!(
            " + {}",
            count(branches, "local branch", "local branches")
        ));
    }
    let mut body = col().w_full().gap(12.);
    if !dash.notice.is_empty() {
        body = body.child(note(
            format!("Skipped during review\n{}", dash.notice),
            RISK,
        ));
    }
    for plan in &dash.pending {
        let d = &plan.disk;
        let project = d
            .repo
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str());
        let mut card = col()
            .w_full()
            .padding(16.)
            .radius(12.)
            .gap(10.)
            .fill(Color::srgb(PANEL))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(12.)
                    .child(
                        label(project.unwrap_or(&d.kind), 16., 600., INK)
                            .grow(1.)
                            .w(0.),
                    )
                    .child(label(bytes(d.bytes), 13., 500., FAINT))
                    .child(button("Open folder", false).on_press(folder_action(d))),
            );
        if let Action::Checkout {
            head,
            changes,
            unique,
            unmerged,
            protected,
        } = &plan.action
        {
            if !d.subject.is_empty() {
                card = card.child(note(&d.subject, INK));
            }
            if let Some(history) = dash.history.get(&d.path) {
                card = card.child(history_view(history));
            }
            let status = String::from_utf8_lossy(changes);
            let paths: Vec<_> = status
                .split('\0')
                .filter_map(|v| Some((v.get(..2)?, v.get(3..)?)))
                .collect();
            let delete = dash.delete_branch.contains(&d.path);
            let expanded = dash.details.as_ref() == Some(&d.path);
            let path = d.path.clone();
            card = card
                .child(note(format!("Local branch   {}", d.kind), FAINT))
                .child(el().h(1.).w_full().fill(Color::srgb(LINE)));
            if paths.is_empty() {
                card = card.child(note("No local changes found.", INK));
            } else {
                let settings = paths.iter().find(|(_, p)| {
                    p.rsplit('/')
                        .next()
                        .is_some_and(|f| f == ".env" || f.starts_with(".env."))
                });
                card = card.child(label(
                    format!(
                        "{} to check before deleting",
                        count(paths.len() as u64, "item", "items")
                    ),
                    14.,
                    600.,
                    INK,
                ));
                if let Some((_, file)) = settings {
                    card = card.child(note(format!("{file} may contain private settings or keys. Save a copy if you need them."), RISK));
                }
                card = card.child(note("Some files or edits may exist only in this folder. Copy anything you need somewhere else.",FAINT));
            }
            if *protected {
                card = card.child(note("This branch is protected and will be kept.", INK));
            } else if dash.armed {
                card = card.child(note(
                    if delete {
                        "The local branch will be deleted."
                    } else {
                        "The local branch will be kept."
                    },
                    INK,
                ));
            } else {
                let branch_path = d.path.clone();
                card = card.child(
                    design::toggle("Delete this local branch too", delete).on_press(
                        move |s: &mut State| {
                            if !s.dash.delete_branch.remove(&branch_path) {
                                s.dash.delete_branch.insert(branch_path.clone());
                            }
                        },
                    ),
                );
            }
            if delete {
                card = card.child(if *unique == 0 {
                    note("No saved changes are unique to this branch.", FAINT)
                } else {
                    note(
                        format!(
                            "You may lose {} saved only on this branch.",
                            count(*unique, "change", "changes")
                        ),
                        RISK,
                    )
                });
            }
            card = card.child(
                row()
                    .center_y()
                    .gap(6.)
                    .h(28.)
                    .child(design::icon(
                        if expanded {
                            "M6 9L12 15L18 9"
                        } else {
                            "M9 6L15 12L9 18"
                        },
                        SKY,
                        16.,
                    ))
                    .child(label(
                        if expanded {
                            "Hide details"
                        } else {
                            "Show files and Git details"
                        },
                        13.,
                        550.,
                        INK,
                    ))
                    .on_press(move |s: &mut State| {
                        s.dash.details = if expanded { None } else { Some(path.clone()) }
                    }),
            );
            if expanded {
                let mut files = col()
                    .w_full()
                    .padding(12.)
                    .radius(8.)
                    .gap(8.)
                    .fill(Color::srgb(0x181a1d))
                    .child(note(folder(d), FAINT));
                for (code, file) in paths.iter().take(20) {
                    let kind = match *code {
                        "!!" => "Ignored by Git",
                        "??" => "New",
                        _ => "Changed",
                    };
                    files = files.child(
                        row()
                            .w_full()
                            .gap(8.)
                            .child(label(kind, 12., 500., FAINT).w(110.))
                            .child(note(file.to_string(), INK).w(0.).grow(1.)),
                    );
                }
                card = card.child(files);
                if paths.len() > 20 {
                    card = card.child(note(
                        format!("Open the folder to check {} more items.", paths.len() - 20),
                        FAINT,
                    ));
                }
                card = card.child(el().w_full().h(1.).fill(Color::srgb(LINE)))
                    .child(note(format!("Latest commit   {:.8}\nOutside the main checkout   {}\nOnly on this branch   {}",head,count(*unmerged,"commit","commits"),count(*unique,"commit","commits")),FAINT));
            }
        } else {
            card = card.child(note(folder(d), FAINT));
        }
        body = body.child(card);
    }
    let cancel = button("Cancel", false).on_press(|s: &mut State| {
        s.dash.pending.clear();
        s.dash.notice.clear();
        s.dash.details = None;
    });
    let proceed = button(if dash.armed { action } else { "Continue" }, false)
        .on_press(|s: &mut State| s.dash.confirm());
    let buttons = row().w_full().gap(10.).center_y();
    let buttons = if dash.armed {
        buttons
            .child(space())
            .child(proceed)
            .child(button("Back to review", false).on_press(|s: &mut State| s.dash.armed = false))
    } else {
        buttons.child(cancel).child(space()).child(proceed)
    };
    col()
        .w(w)
        .grow(1.)
        .min_h(0.)
        .gap(14.)
        .child(label(
            if dash.armed {
                if matches!(dash.pending[0].action, Action::Trash) {
                    "Move to Trash?"
                } else {
                    "Delete permanently?"
                }
            } else {
                title
            },
            20.,
            650.,
            INK,
        ))
        .child(label(format!("{folders}   ·   {size}"), 13., 500., FAINT))
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(body),
        )
        .child(el().w_full().h(1.).fill(Color::srgb(LINE)))
        .child(note(warning, if dash.armed { RISK } else { INK }))
        .child(buttons)
}
fn eligible(d: &Disk) -> bool {
    matches!(d.tool.as_str(), "Shared" | "Cleanup")
        || d.repo.is_some()
        || d.build && matches!(d.kind.as_str(), "target" | "node_modules" | ".next")
}
fn history_view(history: &History) -> El {
    let mut block = col().w_full().gap(6.).child(el().h(2.));
    for (name, url) in &history.links {
        let url = url.clone();
        block = block.child(
            row()
                .w_full()
                .gap(6.)
                .center_y()
                .padding(5.)
                .radius(5.)
                .child(design::icon("M5 19L19 5 M7 5H19V17", SKY, 16.))
                .child(label(name, 13., 550., INK).w(0.).grow(1.))
                .role("button")
                .focusable(true)
                .hover_fill(Color::srgb(0x34363a))
                .on_press(move |_: &mut State| {
                    let url = url.clone();
                    thread::spawn(move || {
                        let _ = Command::new("xdg-open").arg(url).status();
                    });
                }),
        );
    }
    block.child(note(&history.summary, FAINT))
}
fn progress(message: &str) -> El {
    row()
        .key("folder-progress")
        .w_full()
        .h(36.)
        .gap(10.)
        .center_y()
        .child(el().w(0.))
        .child(design::spinner(17.))
        .child(label(message, 13., 500., SILVER).w(0.).grow(1.))
}
fn storage_summary(
    dash: &Dashboard,
    w: f32,
    total: u64,
    caption: String,
    mut groups: Vec<(&str, u64)>,
    trash: bool,
) -> El {
    const COLORS: [u32; 5] = [0x83cbbd, 0x76a9b2, 0x708ba5, 0x767f9a, 0x505660];
    groups.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let mut segments = Vec::new();
    let mut rest = 0;
    for (name, n) in groups {
        if n == 0 {
            continue;
        }
        if segments.len() < 4 && n as f64 >= total as f64 * 0.04 {
            segments.push((name, n));
        } else {
            rest += n;
        }
    }
    if rest > 0 {
        segments.push(("Other", rest));
    }
    let hover = dash.segment.and_then(|i| segments.get(i));
    let (title, detail) = match hover {
        Some((name, n)) => (
            name.to_string(),
            format!(
                "{} · {:.1}%",
                bytes(*n),
                *n as f64 * 100. / total.max(1) as f64
            ),
        ),
        None => (bytes(total), caption),
    };
    let mut summary = row()
        .w_full()
        .h(36.)
        .center_y()
        .gap(12.)
        .child(label(title, 16., 600., INK).w(0.).grow(1.))
        .child(label(detail, 12., 500., FAINT));
    if !trash && dash.scanning && !dash.busy {
        summary = summary.child(
            row()
                .center_y()
                .gap(7.)
                .child(design::spinner(16.))
                .child(label("Scanning", 12., 500., FAINT)),
        );
    } else if !dash.trash_confirm && !dash.busy {
        summary = summary.child(
            storage_action(
                if w < 450. { "" } else { "Refresh" },
                "M20 10A8 8 0 1 0 19 16 M20 4V10H14",
            )
            .label("Refresh")
            .on_press(move |s: &mut State| {
                s.dash.segment = None;
                if trash {
                    s.dash.load_trash(false);
                } else {
                    s.dash.notice.clear();
                    s.dash.scan();
                }
            }),
        );
    }
    let mut bar = row().w_full().h(10.).radius(4.).fill(Color::srgb(LINE));
    let width = (w - 32.).max(1.);
    let mut edges = vec![];
    let mut x = 0.;
    for (i, (_, n)) in segments.iter().enumerate() {
        let end = if i + 1 == segments.len() {
            width
        } else {
            x + width * (*n as f32 / total as f32)
        };
        edges.push(end);
        let color = if dash.segment == Some(i) {
            0xb1e2d6
        } else {
            COLORS[i]
        };
        bar = bar.child(el().h(10.).w((end - x).max(0.)).fill(Color::srgb(color)));
        x = end;
    }
    let bar = bar
        .on_pointer_move_local(move |s: &mut State, p, tx| {
            let next = edges.iter().position(|end| p.x < *end);
            if next != s.dash.segment {
                tx.instant();
                s.dash.segment = next;
            }
        })
        .on_hover_change(|s: &mut State, inside, tx| {
            if !inside {
                tx.instant();
                s.dash.segment = None;
            }
        });
    col()
        .w_full()
        .padding(16.)
        .gap(10.)
        .radius(10.)
        .fill(Color::srgb(PANEL))
        .child(summary)
        .child(bar)
}
fn trash_view(dash: &Dashboard, mut content: El, w: f32) -> El {
    let mut actions = row().w_full().center_y().gap(8.);
    let n = dash.trash.as_ref().map_or(0, Vec::len);
    if let Some(entries) = &dash.trash {
        let total = entries.iter().filter_map(|e| e.size).sum();
        let groups = entries
            .iter()
            .filter_map(|e| Some((e.original().rsplit('/').next()?, e.size?)))
            .collect();
        let missing = entries.iter().filter(|e| e.size.is_none()).count();
        content = content.child(storage_summary(
            dash,
            w,
            total,
            count(n as u64, "item", "items"),
            groups,
            true,
        ));
        if missing > 0 {
            content = content.child(note(
                format!(
                    "Total excludes {} with unknown sizes.",
                    count(missing as u64, "item", "items")
                ),
                FAINT,
            ));
        }
    }
    if dash.trash_confirm {
        content = content.child(note(
            format!(
                "Empty Trash permanently? This removes {} from all apps. You cannot undo this.",
                count(n as u64, "item", "items")
            ),
            RISK,
        ));
        actions = actions
            .child(
                button("Delete permanently", false)
                    .on_press(|s: &mut State| s.dash.load_trash(true)),
            )
            .child(space())
            .child(button("Cancel", false).on_press(|s: &mut State| s.dash.trash_confirm = false));
    } else if !dash.busy {
        if dash.trash.is_none() {
            actions = actions
                .child(button("Retry", false).on_press(|s: &mut State| s.dash.load_trash(false)));
        }
        actions = actions
            .child(
                button(if w < 400. { "Open" } else { "Open Trash" }, false).on_press(
                    |_: &mut State| {
                        thread::spawn(|| {
                            let _ = Command::new("gio").args(["open", "trash:///"]).status();
                        });
                    },
                ),
            )
            .child(space());
        if n > 0 && dash.query.text.trim().is_empty() {
            actions = actions.child(
                button("Empty Trash", false).on_press(|s: &mut State| s.dash.trash_confirm = true),
            );
        }
    }
    content = content.child(if dash.busy {
        progress(&dash.notice)
    } else {
        actions
    });
    if !dash.busy && !dash.notice.is_empty() {
        content = content.child(note(&dash.notice, FAINT));
    }
    let mut list = col().w_full().gap(6.);
    if let Some(entries) = &dash.trash {
        if n == 0 {
            content = content.child(note("Trash is empty.", INK));
        } else if !dash.trash_confirm && !dash.query.text.trim().is_empty() {
            content = content.child(note("Clear the search to empty the entire Trash.", FAINT));
        }
        for entry in entries
            .iter()
            .filter(|v| dash.trash_confirm || dash.matches(v.original()))
        {
            let path = std::path::Path::new(entry.original());
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(entry.original());
            let parent = path.parent().unwrap_or(path);
            let location = std::env::var_os("HOME")
                .and_then(|home| parent.strip_prefix(home).ok())
                .map_or_else(
                    || parent.display().to_string(),
                    |p| format!("~/{}", p.display()),
                );
            list = list.child(
                row()
                    .w_full()
                    .center_y()
                    .padding(12.)
                    .gap(12.)
                    .radius(9.)
                    .fill(Color::srgb(PANEL))
                    .child(
                        col()
                            .w(0.)
                            .grow(1.)
                            .gap(5.)
                            .child(label(name, 14., 550., INK))
                            .child(label(location, 12., 450., FAINT)),
                    )
                    .child(label(
                        entry.size.map(bytes).unwrap_or_else(|| "Unknown".into()),
                        14.,
                        550.,
                        INK,
                    )),
            );
        }
    }
    content.grow(1.).min_h(0.).child(
        col()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}
fn disk_view(s: &State, w: f32) -> El {
    let dash = &s.dash;
    if !dash.pending.is_empty() {
        return review_view(dash, w);
    }
    let mut filters = row().gap(if w < 430. { 0. } else { 4. }).center_y();
    let tabs = if w < 430. {
        ["Tools", "Builds", "Copies", "Shared", "Trash", "Clean"]
    } else {
        ["Tools", "Builds", "Worktrees", "Shared", "Trash", "Cleanup"]
    };
    for (i, name) in tabs.into_iter().enumerate() {
        filters = filters.child(
            design::tab(name, dash.tab == i).on_press(move |s: &mut State| {
                if s.dash.busy {
                    return;
                }
                s.dash.trash_confirm = false;
                s.dash.segment = None;
                s.dash.tab = i;
                s.dash.details = None;
                s.dash.success = None;
                s.dash.query = TextEdit::new("");
                s.dash.selected.clear();
                s.dash.notice.clear();
                if i == 4 {
                    s.dash.load_trash(false);
                }
            }),
        );
    }
    let mut content = col().gap(12.).w_full().child(filters);
    if dash.tab == 4 {
        return trash_view(dash, content, w);
    }
    let items: Vec<_> = dash
        .disks
        .iter()
        .filter(|d| {
            dash.history
                .get(&d.path)
                .is_some_and(|h| h.links.iter().any(|(title, _)| dash.matches(title)))
                || ((d.build || d.tool == "Cleanup") && dash.matches(&d.last_changed))
                || dash.matches(&format!(
                    "{} {} {} {} {} {} {} {}",
                    d.subject,
                    folder(d),
                    d.tool,
                    d.kind,
                    d.commit_date.as_deref().unwrap_or(""),
                    d.head.as_deref().unwrap_or(""),
                    d.upstream.as_deref().unwrap_or(""),
                    dash.history
                        .get(&d.path)
                        .map(|h| h.summary.as_str())
                        .unwrap_or("")
                ))
        })
        .filter(|d| match dash.tab {
            1 => d.build,
            2 => d.repo.is_some(),
            3 => d.tool == "Shared",
            5 => d.tool == "Cleanup" && (!dash.old_only || cleanup::old(d)),
            _ => !d.build && d.repo.is_none() && !matches!(d.tool.as_str(), "Shared" | "Cleanup"),
        })
        .collect();
    let total: u64 = items.iter().map(|d| d.bytes).sum();
    let mut groups = BTreeMap::new();
    for d in &items {
        let name = if d.tool == "Cleanup" {
            d.kind.split(" · ").next().unwrap_or(&d.kind)
        } else if d.tool == "Shared" {
            d.kind.as_str()
        } else if let Some(repo) = &d.repo {
            repo.file_name().and_then(|n| n.to_str()).unwrap_or(&d.tool)
        } else if d.build {
            dash.disks
                .iter()
                .find(|tree| tree.repo.is_some() && Some(tree.path.as_path()) == d.path.parent())
                .and_then(|tree| tree.repo.as_deref())
                .or_else(|| d.path.parent())
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or(&d.tool)
        } else {
            &d.tool
        };
        *groups.entry(name).or_insert(0) += d.bytes;
    }
    content = content.child(storage_summary(
        dash,
        w,
        total,
        count(items.len() as u64, "folder", "folders"),
        groups.into_iter().collect(),
        false,
    ));
    let dated = matches!(dash.tab, 1 | 2 | 5) && w >= 420.;
    let date_width = if w >= 640. { 146. } else { 88. };
    if dash.tab == 5 && !dash.busy {
        let old: u64 = dash
            .disks
            .iter()
            .filter(|d| cleanup::old(d))
            .map(|d| d.bytes)
            .sum();
        let mut settings = row()
            .w_full()
            .center_y()
            .gap(8.)
            .child(
                design::toggle("Auto cleanup", dash.auto).on_press(|s: &mut State| {
                    let next = !s.dash.auto;
                    if cleanup::set_enabled(next).is_ok() {
                        s.dash.auto = next;
                        s.dash.auto_report.clear();
                        s.dash.notice.clear();
                    } else {
                        s.dash.notice = "Could not save the auto cleanup setting.".into();
                    }
                }),
            )
            .child(space());
        if w > 370. {
            settings = settings.child(label(
                format!("{} older than 30 days", bytes(old)),
                12.,
                500.,
                FAINT,
            ));
        }
        content = content.child(settings)
            .child(note("Move caches unchanged for 30 days to Trash on startup or refresh. Active profiles are skipped. You decide when to empty Trash.", FAINT));
        if dash.auto && !dash.auto_report.is_empty() {
            content = content.child(note(dash.auto_report.clone(), SILVER));
        }
    }
    if dash.busy {
        content = content.child(progress(&dash.notice));
    } else if dash.tab != 0 {
        let visible: Vec<_> = items
            .iter()
            .filter(|d| eligible(d))
            .map(|d| d.path.clone())
            .collect();
        let chosen: Vec<_> = items
            .iter()
            .filter(|d| eligible(d) && dash.selected.contains(&d.path))
            .map(|d| (*d).clone())
            .collect();
        let mut actions = row().w_full().h(30.).gap(8.).center_y().child(el().w(2.));
        let all = !visible.is_empty() && chosen.len() == visible.len();
        actions = actions.child(
            design::toggle(
                if all {
                    "Deselect visible"
                } else {
                    "Select visible"
                },
                all,
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.dash.success = None;
                for p in &visible {
                    if all {
                        s.dash.selected.remove(p);
                    } else {
                        s.dash.selected.insert(p.clone());
                    }
                }
            }),
        );
        if dash.tab == 5 && chosen.is_empty() && dash.success.is_none() {
            actions = actions.child(el().w(6.)).child(
                design::toggle("30+ days only", dash.old_only).on_press(|s: &mut State| {
                    s.dash.old_only = !s.dash.old_only;
                    s.dash.details = None;
                }),
            );
        }
        actions = actions.child(space());
        if let Some((message, _)) = &dash.success {
            actions = actions.child(
                row()
                    .key("cleanup-complete")
                    .center_y()
                    .gap(6.)
                    .child(design::icon("M5 12L10 17L19 7", MINT, 17.))
                    .child(label(message, 12., 550., MINT)),
            );
        } else if !chosen.is_empty() {
            let size = bytes(chosen.iter().map(|d| d.bytes).sum());
            if w > 420. {
                actions = actions.child(label(
                    format!("{} selected  ·  {size}", chosen.len()),
                    12.,
                    500.,
                    FAINT,
                ));
            }
            actions = actions.child(
                storage_action(
                    if w > 420. { "Review cleanup" } else { "Review" },
                    "M5 12H19 M13 6L19 12L13 18",
                )
                .on_press(move |s: &mut State| s.dash.review(chosen.clone())),
            );
        }
        content = content.child(actions);
    }
    let info = match dash.tab {
        1 | 2 | 5 => "",
        3 => "Clearing a cache deletes its contents permanently. Apps may download them again.",
        _ => "Includes sessions, models and app data. Open a folder to inspect it.",
    };
    if !info.is_empty() || (!dash.busy && !dash.notice.is_empty()) {
        content = content.child(
            text(if dash.busy || dash.notice.is_empty() {
                info.to_owned()
            } else {
                dash.notice.clone()
            })
            .w_full()
            .wrap()
            .font(TextStyle::new(13., 500.))
            .color(Color::srgb(if dash.busy || dash.notice.is_empty() {
                FAINT
            } else {
                GOLD
            })),
        );
    }
    if !items.is_empty() {
        let title = match dash.tab {
            1 => "Project",
            2 => "Worktree",
            3 => "Shared cache",
            5 => "App cache",
            _ => "Application",
        };
        let mut headings = row()
            .w_full()
            .center_y()
            .gap(12.)
            .child(el().w(if dash.tab == 0 { 0. } else { 26. }))
            .child(label(title, 12., 500., FAINT).w(0.).grow(1.));
        if dated {
            headings = headings.child(
                label(
                    if dash.tab == 2 {
                        "Last commit"
                    } else {
                        "Last changed"
                    },
                    12.,
                    500.,
                    FAINT,
                )
                .w(date_width),
            );
        }
        content = content.child(
            col()
                .w_full()
                .gap(9.)
                .child(
                    headings
                        .child(
                            row()
                                .w(82.)
                                .child(space())
                                .child(label("Size", 12., 500., FAINT)),
                        )
                        .child(el().w(25.)),
                )
                .child(el().w_full().h(1.).fill(Color::srgb(LINE))),
        );
    }
    let mut list = col().w_full().gap(2.);
    if items.is_empty() && !dash.scanning && !dash.busy {
        list = list.child(label(
            if dash.tab == 5 && dash.old_only && dash.query.text.is_empty() {
                "No caches older than 30 days"
            } else if !dash.query.text.is_empty() {
                "No matching folders"
            } else {
                "No folders in this category"
            },
            13.,
            450.,
            FAINT,
        ));
    }
    for d in items {
        let parent = if let Some(repo) = &d.repo {
            repo.file_name()
        } else if d.build {
            d.path.parent().and_then(|p| p.file_name())
        } else {
            None
        };
        let title = parent.and_then(|p| p.to_str()).unwrap_or(&d.tool);
        let mut desc = col().w(0.).grow(1.).gap(5.);
        if d.repo.is_some() {
            let branch = d.upstream.as_deref().unwrap_or(&d.kind);
            let subject = if d.subject.is_empty() {
                branch
            } else {
                &d.subject
            };
            let link = dash.history.get(&d.path).and_then(|h| h.links.first());
            let context = link.map_or_else(
                || {
                    if d.subject.is_empty() {
                        title.to_owned()
                    } else {
                        format!("{title}  ·  {branch}")
                    }
                },
                |(name, _)| format!("{title}  ·  {name}"),
            );
            desc = desc.child(label(subject, 14., 600., INK)).child(label(
                context,
                12.,
                450.,
                if link.is_some() { BLUE } else { FAINT },
            ));
        } else if d.build || d.tool == "Cleanup" {
            let (heading, subtitle) = if d.tool == "Cleanup" {
                let (app, kind) = d.kind.split_once(" · ").unwrap_or((&d.kind, ""));
                let profile = if d.path.starts_with(
                    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                        .join(".config/t3code"),
                ) {
                    "Original profile"
                } else {
                    "Desktop"
                };
                let (scope, cache) = kind.split_once(" · ").unwrap_or(("", kind));
                let context = if scope.is_empty() {
                    profile.to_owned()
                } else {
                    format!("{profile} · Project preview")
                };
                (format!("{app} · {cache}"), context)
            } else {
                let purpose = match d.kind.as_str() {
                    "target" => "Rust builds",
                    "node_modules" => "Installed packages",
                    ".next" => "Next.js builds",
                    ".venv" => "Python environment",
                    "dist" => "Build output",
                    _ => &d.kind,
                };
                let copy = dash.disks.iter().find(|other| {
                    other.repo.is_some() && d.path.parent() == Some(other.path.as_path())
                });
                if let Some(tree) = copy {
                    let repo = tree
                        .repo
                        .as_ref()
                        .and_then(|r| r.file_name())
                        .and_then(|v| v.to_str())
                        .unwrap_or(title);
                    (repo.to_owned(), format!("{purpose}  ·  {}", tree.kind))
                } else {
                    (title.to_owned(), format!("{purpose}  ·  {}", d.kind))
                }
            };
            desc = desc
                .child(label(heading, 14., 600., INK))
                .child(label(subtitle, 12., 450., FAINT));
        } else {
            desc = desc
                .child(label(format!("{title} · {}", d.kind), 14., 600., INK))
                .child(label(folder(d), 12., 450., FAINT));
        }
        let working = dash.active.as_ref() == Some(&d.path);
        let chosen = dash.selected.contains(&d.path);
        let expanded = dash.details.as_ref() == Some(&d.path);
        let mut item = col()
            .key(format!("folder-{}", d.path.display()))
            .transition(
                rune::Transition::asymmetric(
                    rune::Transition::identity(),
                    rune::Transition::offset(0., -5.).combined(rune::Transition::opacity()),
                )
                .hold_layout(),
            )
            .w_full()
            .padding(10.)
            .radius(9.)
            .clip_rounded(9.)
            .fill(Color::srgb(if working {
                0x212930
            } else if expanded {
                0x202327
            } else if chosen {
                PANEL
            } else {
                BG
            }));
        if expanded {
            item = item.border(1., Color::srgb(0x393e45));
        } else if !working {
            item = item.hover_fill(Color::srgb(if chosen { 0x282a2e } else { 0x202225 }));
        }
        let mut line = row().w_full().center_y().gap(12.);
        if working {
            line = line.child(design::icon(
                if dash.notice.starts_with("Checking") {
                    "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21"
                } else {
                    "M4 7H20 M9 7V4H15V7 M6 7L7 20H17L18 7 M10 11V16 M14 11V16"
                },
                BLUE,
                16.,
            ));
        } else if eligible(d) {
            let path = d.path.clone();
            line = line.child(
                design::toggle("", chosen)
                    .label(format!("Select {}", folder(d)))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if s.dash.busy {
                            return;
                        }
                        tx.instant();
                        s.dash.success = None;
                        if !s.dash.selected.remove(&path) {
                            s.dash.selected.insert(path.clone());
                        }
                    }),
            );
        }
        if !working && !eligible(d) && dash.tab != 0 {
            line = line.child(el().w(16.));
        }
        let path = d.path.clone();
        let tools = dash.tab == 0;
        let mut detail = row().h(40.).grow(1.).w(0.).center_y().gap(12.).child(desc);
        if dated {
            let date = if d.repo.is_some() {
                d.commit_date
                    .as_deref()
                    .and_then(|v| v.get(..10))
                    .unwrap_or("Unknown")
            } else if d.partial {
                "Unknown"
            } else if w >= 640. {
                &d.last_changed
            } else {
                d.last_changed.get(..10).unwrap_or("Unknown")
            };
            detail = detail.child(label(date, 12., 450., SILVER).w(date_width));
        }
        let detail = detail
            .child(row().w(82.).center_y().child(space()).child(label(
                format!("{}{}", if d.partial { "≥ " } else { "" }, bytes(d.bytes)),
                13.,
                550.,
                INK,
            )))
            .child(design::icon(
                if expanded {
                    "M5 9L12 16L19 9"
                } else {
                    "M9 5L16 12L9 19"
                },
                FAINT,
                15.,
            ))
            .focusable(true)
            .role("button")
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.dash.details = if expanded { None } else { Some(path.clone()) };
                if tools && !expanded {
                    s.dash.breakdown = None;
                    s.dash.loading += 1;
                    let tx = s.dash.tx.clone();
                    let path = path.clone();
                    thread::spawn(move || {
                        let rows = storage::breakdown(&path);
                        let _ = tx.send(Update::Breakdown(path, rows));
                    });
                }
            });
        item = item.child(line.child(detail));
        if !expanded {
            list = list.child(item);
            continue;
        }
        let mut details = col()
            .w_full()
            .padding(12.)
            .gap(7.)
            .radius(7.)
            .fill(Color::srgb(0x181a1d));
        if d.repo.is_some() {
            details = details
                .child(note(format!("Branch  {}", d.kind), INK))
                .child(note(
                    format!(
                        "Last change  {}   ·   Commit  {}",
                        d.last_changed,
                        d.head.as_deref().and_then(|v| v.get(..8)).unwrap_or("—")
                    ),
                    SILVER,
                ));
        } else if tools {
            details = details.child(label("Largest items", 13., 600., INK));
            match &dash.breakdown {
                None => details = details.child(progress("Checking folder sizes…")),
                Some(rows) if rows.is_empty() => {
                    details = details.child(note("No folder details available.", FAINT))
                }
                Some(rows) => {
                    for (name, size) in rows {
                        let share = (*size as f32 / d.bytes.max(1) as f32).min(1.);
                        let mut entry = row()
                            .w_full()
                            .center_y()
                            .gap(12.)
                            .h(21.)
                            .child(label(name.clone(), 13., 450., SILVER).w(0.).grow(1.));
                        if w > 480. {
                            entry = entry.child(
                                row()
                                    .w(110.)
                                    .h(4.)
                                    .radius(2.)
                                    .fill(Color::srgb(LINE))
                                    .child(
                                        el().w((110. * share).max(1.))
                                            .h(4.)
                                            .radius(2.)
                                            .fill(Color::srgb(0x83bcb6)),
                                    ),
                            );
                        }
                        details = details
                            .child(entry.child(label(bytes(*size), 12., 500., SILVER).w(80.)));
                    }
                }
            }
        } else {
            let hint = if d.tool == "Cleanup" {
                "Apps can rebuild this cache. Close the app first. Your chats and projects stay in place."
            } else if d.tool == "Shared" {
                "Clearing this permanently removes shared downloads. Other projects may need to download them again."
            } else if eligible(d) {
                "The whole folder moves to Trash. Your next build may take longer."
            } else {
                "Inspect only. This folder may contain files you need."
            };
            details = details.child(note(hint, SILVER));
        }
        if !dated
            && d.repo.is_some()
            && let Some(date) = d.commit_date.as_deref().and_then(|s| s.get(..10))
        {
            details = details.child(note(format!("Last commit  {date}"), SILVER));
        }
        if !dated && (d.build || d.tool == "Cleanup") {
            details = details.child(note(format!("Last changed  {}", d.last_changed), SILVER));
        }
        if !tools || folder(d).len() as f32 * 7.5 > w - 160. {
            details = details.child(note(folder(d), FAINT));
        }
        if let Some(history) = dash.history.get(&d.path) {
            details = details.child(history_view(history));
        }
        item = item.child(el().h(8.)).child(details);
        let narrow = w < 500.;
        let mut line = row().w_full().gap(6.).center_y();
        line = line.child(
            storage_action(
                if narrow { "Open" } else { "Open folder" },
                "M3 6Q3 4 5 4H10L13 7H19Q21 7 21 9V18Q21 20 19 20H5Q3 20 3 18ZM3 10H21",
            )
            .on_press(folder_action(d)),
        );
        if d.repo.is_some() {
            let disk = d.clone();
            line = line.child(storage_action(if narrow {"PRs"} else {"Check pull requests"}, "M6 8V16M4 5A2 2 0 1 0 8 5A2 2 0 1 0 4 5M4 19A2 2 0 1 0 8 19A2 2 0 1 0 4 19M16 19A2 2 0 1 0 20 19A2 2 0 1 0 16 19M18 16V9Q18 5 14 5H12M15 2L12 5L15 8").on_press(move |s: &mut State| {
                if s.dash
                    .history
                    .get(&disk.path)
                    .is_some_and(|v| v.summary == "Checking GitHub…")
                {
                    return;
                }
                let d = disk.clone();
                let tx = s.dash.tx.clone();
                s.dash.loading += 1;
                s.dash
                    .history
                    .insert(d.path.clone(), History::message("Checking GitHub…"));
                thread::spawn(move || {
                    let result = crate::github::history(&d)
                        .unwrap_or_else(|| History::message("Could not reach GitHub. Check your sign-in and project address."));
                    let _ = tx.send(Update::History(d.path, d.head, result));
                });
            }));
        }
        if !dash.busy && eligible(d) && !chosen {
            let disk = d.clone();
            line = line.child(space()).child(
                storage_action(
                    if narrow { "Review" } else { "Review cleanup" },
                    "M5 12H19 M13 6L19 12L13 18",
                )
                .on_press(move |s: &mut State| s.dash.review(vec![disk.clone()])),
            );
        }
        item = item.child(el().h(10.)).child(line);
        list = list.child(item);
    }
    content.grow(1.).min_h(0.).child(
        col()
            .key(format!("disk-{}", dash.tab))
            .clip_rounded(8.)
            .min_h(0.)
            .grow(1.)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

pub fn view(s: &State, w: f32, short: bool) -> El {
    if s.dash.page == 1 {
        return disk_view(s, w);
    }
    let mut groups: BTreeMap<&str, Vec<(&Value, &Value)>> = BTreeMap::new();
    let mut servers = vec![];
    for (p, rank) in ranked_processes(s) {
        if apps::matches_server(s, p) {
            servers.push(p);
        } else if !s.dash.matches_process(p) {
            continue;
        }
        if let Some(tool) = p["tool"].as_str() {
            groups.entry(tool).or_default().push((p, rank))
        }
    }
    let mut list = col().w_full();
    if !servers.is_empty() {
        list = list
            .child(label("Development servers", 14., 600., INK))
            .child(el().h(8.))
            .child(apps::server_list(s, servers, w))
            .child(el().h(18.));
    }
    let groups: Vec<_> = groups
        .into_iter()
        .map(|(name, rows)| {
            let mem: u64 = rows.iter().filter_map(|(p, _)| p["rss_kib"].as_u64()).sum();
            let cpu: f64 = rows
                .iter()
                .filter_map(|(p, _)| p["cpu_percent"].as_f64())
                .sum();
            (name, rows, mem, cpu)
        })
        .collect();
    let body = col()
        .gap(if short { 6. } else { 12. })
        .w_full()
        .grow(1.)
        .min_h(0.);
    let ai = &groups;
    let cpu: f64 = ai.iter().map(|g| g.3).sum();
    let mem = ai.iter().map(|g| g.2 * 1024).sum();
    let mut summary = row()
        .center_y()
        .gap(8.)
        .child(label(
            format!("Running tools ({})", ai.len()),
            15.,
            600.,
            INK,
        ))
        .child(space());
    if w > 540. {
        summary = summary.child(label(
            format!("{cpu:.1}% CPU     ·     {} memory", bytes(mem)),
            13.,
            500.,
            FAINT,
        ))
    }
    list = list.child(summary).child(el().h(6.));
    let mut columns = row()
        .h(32.)
        .center_y()
        .gap(8.)
        .child(label("Application", 12., 500., FAINT).w(0.).grow(1.));
    if w > 540. {
        columns = columns.child(label("Processes", 12., 500., FAINT).w(92.))
    }
    columns = columns
        .child(label("CPU", 12., 500., FAINT).w(64.))
        .child(label("Memory", 12., 500., FAINT).w(84.));
    if w > 540. {
        columns = columns.child(label("On disk", 12., 500., FAINT).w(88.))
    }
    list = list
        .child(inset_row(columns))
        .child(el().w_full().h(1.).fill(Color::srgb(LINE)));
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
        let mut head = row()
            .center_y()
            .h(if short { 44. } else { 56. })
            .w_full()
            .gap(8.)
            .child(design::icon(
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
            .child(label(format!("{cpu:.1}%"), 14., 500., INK).w(64.))
            .child(label(bytes(mem * 1024), 14., 500., INK).w(84.));
        if w > 540. {
            head = head.child(if disk == 0 && s.dash.scanning {
                row().w(88.).center_y().child(design::spinner(14.))
            } else {
                label(
                    if disk > 0 { bytes(disk) } else { "—".into() },
                    14.,
                    500.,
                    FAINT,
                )
                .w(88.)
            })
        }
        let head = if expanded {
            inset_row(head)
                .fill(Color::srgb(PANEL))
                .hover_fill(Color::srgb(0x26282c))
        } else {
            hover_row(inset_row(head))
        };
        let mut panel = col()
            .key(format!("tool-{name}"))
            .w_full()
            .radius(9.)
            .clip_rounded(9.)
            .child(
                head.role("button")
                    .focusable(true)
                    .label(format!(
                        "{} {name} processes",
                        if expanded { "Hide" } else { "Show" }
                    ))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        tx.instant();
                        s.dash.show_all = false;
                        s.dash.expanded = if s.dash.expanded == title {
                            String::new()
                        } else {
                            title.clone()
                        };
                    }),
            );
        if expanded {
            rows.sort_by(|(p, a), (q, b)| {
                b["cpu_percent"]
                    .as_f64()
                    .unwrap_or(-1.)
                    .total_cmp(&a["cpu_percent"].as_f64().unwrap_or(-1.))
                    .then_with(|| p["pid"].as_u64().cmp(&q["pid"].as_u64()))
            });
            rows.sort_by_key(|(p, _)| mapped(&s.data, p).is_none());
            let mut roles = BTreeMap::<String, (usize, f64, u64)>::new();
            let mut window = None;
            for (p, _) in &rows {
                let role = if let Some(win) = mapped(&s.data, p) {
                    window.get_or_insert(win);
                    "App windows".to_owned()
                } else if activity::can_stop(p) {
                    "Development servers".into()
                } else if let Some(project) =
                    p["workspace"].as_str().and_then(|v| v.rsplit('/').next())
                {
                    format!("Project · {project}")
                } else if matches!(
                    p["name"].as_str(),
                    Some("rustc" | "cargo" | "clang" | "cc1" | "esbuild")
                ) {
                    "Build tools".into()
                } else {
                    "Background processes".into()
                };
                let entry = roles.entry(role).or_default();
                entry.0 += 1;
                entry.1 += p["cpu_percent"].as_f64().unwrap_or_default();
                entry.2 += p["rss_kib"].as_u64().unwrap_or_default();
            }
            let mut inner = col().w_full().padding(10.).gap(4.);
            for (role, (count, cpu, size)) in roles {
                let mut r = row()
                    .w_full()
                    .center_y()
                    .h(30.)
                    .gap(8.)
                    .child(el().w(14.))
                    .child(label(role, 13., 450., SILVER).w(0.).grow(1.));
                if w > 540. {
                    r = r.child(label(count.to_string(), 13., 450., FAINT).w(92.));
                }
                r = r
                    .child(label(format!("{cpu:.1}%"), 13., 450., SILVER).w(64.))
                    .child(label(bytes(size * 1024), 13., 500., INK).w(84.));
                if w > 540. {
                    r = r.child(el().w(88.));
                }
                inner = inner.child(r);
            }
            let mut actions = row().w_full().center_y().gap(8.);
            if let Some(win) = window {
                actions = actions.child(
                    focus_row(
                        row()
                            .h(30.)
                            .gap(6.)
                            .center_y()
                            .child(label("Focus app", 12., 500., INK)),
                        Some(win),
                    )
                    .w(118.)
                    .fill(Color::srgb(PANEL))
                    .hover_fill(Color::srgb(0x303236)),
                );
            }
            if disk > 0 && w > 440. {
                let app = name.to_owned();
                actions = actions.child(
                    storage_action("Storage", "M3 13H21V19H3ZM3 13L6 5H18L21 13M6 16H8").on_press(
                        move |s: &mut State| {
                            s.dash.switch(1);
                            s.dash.tab = 0;
                            s.dash.details = None;
                            s.dash.selected.clear();
                            s.dash.query = TextEdit::new(app.clone());
                        },
                    ),
                );
            }
            actions = actions.child(space()).child(
                storage_action(
                    if s.dash.show_all {
                        "Hide processes"
                    } else {
                        "Processes"
                    },
                    if s.dash.show_all {
                        "M5 15L12 8L19 15"
                    } else {
                        "M5 9L12 16L19 9"
                    },
                )
                .on_press(|s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.dash.show_all = !s.dash.show_all;
                }),
            );
            inner = inner.child(el().h(4.)).child(actions);
            if s.dash.show_all {
                inner = inner.child(el().w_full().h(1.).fill(Color::srgb(LINE)));
                for (p, _) in rows {
                    let mut r = row()
                        .w_full()
                        .center_y()
                        .gap(8.)
                        .h(30.)
                        .child(
                            label(p["name"].as_str().unwrap_or("—"), 12., 500., SILVER)
                                .w(0.)
                                .grow(1.),
                        )
                        .child(label(format!("PID {}", p["pid"]), 12., 450., FAINT).w(92.))
                        .child(label(usage(p, "cpu_percent"), 12., 450., SILVER).w(64.))
                        .child(label(usage(p, "rss_kib"), 12., 450., SILVER).w(84.));
                    if w > 540. {
                        r = r.child(el().w(88.));
                    }
                    inner =
                        inner.child(r.key(format!("process-{}-{}", p["pid"], p["start_ticks"])));
                }
            }
            panel = panel
                .fill(Color::srgb(PANEL))
                .child(el().h(1.).w_full().fill(Color::srgb(LINE)))
                .child(inner);
        }
        list = list.child(el().key(format!("gap-{name}")).h(4.)).child(panel);
    }
    body.child(
        col()
            .key("activity")
            .on_hover_change(hold_order)
            .clip_rounded(8.)
            .min_h(0.)
            .grow(1.)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}
