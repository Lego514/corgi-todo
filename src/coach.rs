//! 桌面只收已篩選的資料。金鑰、HTTP 與游標由本機 Node 讀取端負責。
pub(crate) mod credential;
pub(crate) mod setup;
#[cfg(test)]
mod tests;
mod view;
use chrono::{Local, NaiveDate, Utc};
use eframe::egui;
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

#[derive(Deserialize)]
struct Problem {
    id: u32,
    title: String,
    url: String,
    difficulty: String,
    premium: bool,
    tag: String,
    rewrite: bool,
    overdue: u32,
}
#[derive(Deserialize)]
struct Today {
    date: String,
    end: i64,
    interview: Option<String>,
    streak: u32,
    freezes: u32,
    makeup: String,
    practiced: bool,
    coding: bool,
    problems: u32,
    solo: u32,
    hint: u32,
    solution: u32,
    fail: u32,
    recalled: u32,
    cards: u32,
    explanations: u32,
    behavioral: u32,
    mocks: u32,
    reviews: Vec<Problem>,
    due: u32,
    later: u32,
    done: u32,
    fresh: Vec<Problem>,
    started: u32,
    goal: u32,
    easier: bool,
}
#[derive(Deserialize)]
struct Attempt {
    counts: bool,
    day: String,
    id: u32,
    title: String,
    mode: String,
    coding: bool,
    recalled: bool,
    minutes: Option<u32>,
    rating: String,
    hints: u32,
    saw: bool,
    stuck: Vec<String>,
}
#[derive(Deserialize)]
struct History {
    rows: Vec<Attempt>,
    complete: bool,
}

#[derive(Deserialize)]
struct Session {
    today: Today,
    checked: i64,
    history: Option<History>,
}
impl Session {
    fn current(&self, date: NaiveDate, now: i64) -> bool {
        self.today.date == date.to_string() && self.today.end > now
    }
}
#[derive(Deserialize)]
struct Reply {
    #[serde(rename = "final")]
    finished: bool,
    session: Option<Session>,
    error: Option<String>,
    retry: Option<u64>,
    #[serde(default)]
    partial: bool,
}
pub(crate) fn node(root: &Path) -> Command {
    let dir = root.join("runtime");
    let mut cmd = Command::new(dir.join("node.exe"));
    cmd.env_clear()
        .current_dir(&dir)
        .arg(dir.join("reader.ts"))
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for name in ["SystemRoot", "WINDIR", "LOCALAPPDATA", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
    cmd
}
fn fetch(root: &Path, tx: mpsc::Sender<Reply>) -> std::io::Result<()> {
    let mut cmd = node(root);
    if !setup::custom_server() {
        if let Some(key) = credential::read(credential::TARGET)? {
            cmd.env("LEETCODE_COACH_KEY", key)
                .env_remove("LEETCODE_COACH_BASE_URL");
        } else if crate::COMMUNITY {
            let _ = tx.send(Reply {
                finished: true,
                session: None,
                error: None,
                retry: None,
                partial: false,
            });
            return Ok(());
        }
    }
    let mut child = cmd.spawn()?;
    let stream = BufReader::new(child.stdout.take().unwrap());
    for line in stream.lines() {
        let Some(msg) = line
            .ok()
            .and_then(|line| serde_json::from_str::<Reply>(&line).ok())
        else {
            break;
        };
        if tx.send(msg).is_err() {
            break;
        }
    }
    child.wait()?;
    Ok(())
}

#[derive(Default)]
pub struct Coach {
    setup: setup::Setup,
    root: Option<PathBuf>,
    session: Option<Session>,
    pending: Option<Receiver<Reply>>,
    next: Option<i64>,
    blocked_until: i64,
    failures: u32,
    error: Option<String>,
    partial: bool,
    page: usize,
    code_only: bool,
}
fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}
impl Coach {
    pub fn open(root: &Path) -> Self {
        Self {
            root: Some(root.to_owned()),
            next: Some(0),
            ..Self::default()
        }
    }
    fn run(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.pending.is_some() || self.setup.busy() || self.blocked_until > now_ms() {
            return;
        }
        self.next = None;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = fetch(&root, tx);
        });
    }
    fn schedule(&mut self, now: i64, retry: u64) {
        self.blocked_until = 0;
        let end = self
            .session
            .as_ref()
            .map(|s| s.today.end)
            .filter(|end| *end > now);
        let code = self.error.as_deref().unwrap_or("");
        let normal = || end.map_or(now + 600_000, |end| end.min(now + 600_000));
        self.next = match code {
            "missing" | "invalid_token" | "unauthorized" | "token_expired" | "config"
            | "invalid_request" | "not_implemented" | "not_found" => None,
            "insufficient_scope" if !self.partial => None,
            "rate_limited" | "unavailable" => {
                let seconds = if retry == 0 { 30 } else { retry };
                self.blocked_until = now.saturating_add(
                    i64::try_from(seconds)
                        .unwrap_or(i64::MAX)
                        .saturating_mul(1000),
                );
                Some(self.blocked_until)
            }
            "" | "insufficient_scope" => {
                self.failures = 0;
                Some(normal())
            }
            _ => {
                let delay = (30_000i64 << self.failures.min(6)).min(1_800_000);
                self.failures = self.failures.saturating_add(1);
                Some(end.map_or(now + delay, |end| end.min(now + delay)))
            }
        };
    }
    fn accept(&mut self, reply: Reply, now: i64) {
        self.session = reply.session;
        if reply.finished {
            self.pending = None;
            self.error = reply.error;
            self.partial = reply.partial;
            self.schedule(now, reply.retry.unwrap_or_default());
        }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        let now = now_ms();
        self.poll_setup(ctx);
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(msg) => self.accept(msg, now),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(_) => {
                    self.pending = None;
                    self.error = Some("node".into());
                    self.schedule(now, 0);
                }
            }
        }
        if self.next.is_some_and(|n| n <= now) {
            self.run()
        }
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250))
        }
    }
    fn current(&self, date: NaiveDate) -> Option<&Today> {
        let s = self.session.as_ref()?;
        s.current(date, now_ms()).then_some(&s.today)
    }
}
