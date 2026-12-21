use super::*;
use crate::theme::{self, bold, soft};
use egui::{Frame, Label, Margin, Ui};
const HOME: &str = "https://coach.legoli.dev/";
const PAGE: usize = 12;
pub(super) fn card() -> Frame {
    Frame::none()
        .fill(theme::SHEET)
        .rounding(12.)
        .inner_margin(Margin::same(12.))
}
pub(super) fn status(code: &str, partial: bool) -> &'static str {
    match code {
        "missing" => {
            tr!(
                "按「連接 Coach」即可設定每日題單。",
                "Connect Coach to see your daily plan."
            )
        }
        "unauthorized" | "invalid_token" => {
            tr!(
                "金鑰無效或已撤銷。請重新連接 Coach。",
                "Invalid or revoked key. Add a new key to resume updates."
            )
        }
        "token_expired" => tr!(
            "金鑰已到期。請使用新金鑰重新連線。",
            "Key expired. Connect with a new key."
        ),
        "insufficient_scope" if partial => {
            tr!(
                "目前只讀今日清單。查看練習明細需要 attempts:read 權限。",
                "Daily plan only. Add attempts:read to view history."
            )
        }
        "insufficient_scope" => tr!(
            "這把金鑰缺少 today:read 權限。請重新建立並設定。",
            "Create a key with today:read access."
        ),
        "rate_limited" => tr!(
            "請求過於頻繁，將按伺服器指定的時間重試。",
            "Rate limited. Retrying when the server allows."
        ),
        "unavailable" => tr!(
            "Coach 暫時無法使用，將按伺服器指定的時間重試。",
            "Coach is temporarily unavailable. Retrying shortly."
        ),
        "server_error" => tr!(
            "伺服器發生錯誤，稍後自動重試。",
            "Server error. Retrying later."
        ),
        "timeout" => tr!(
            "連線已超過 90 秒，稍後自動重試。",
            "Timed out after 90 seconds. Retrying later."
        ),
        "node" => tr!(
            "無法執行本機讀取程式，請確認 Node.js 24。",
            "Check that Node.js 24 is installed."
        ),
        "cache" => tr!(
            "讀寫本機快取失敗，請確認使用者資料夾權限。",
            "Cannot access the local cache. Check folder permissions."
        ),
        "format" => tr!(
            "回應資料格式不符，請確認 Coach 版本。",
            "Unexpected response. Check the Coach version."
        ),
        "invalid_request" => tr!(
            "請檢查系統時區與 API 設定。",
            "Check your time zone and API settings."
        ),
        "not_implemented" | "not_found" | "config" => {
            tr!(
                "請檢查 LEETCODE_COACH_BASE_URL。正式站可留空。",
                "Check LEETCODE_COACH_BASE_URL. Leave it blank for the default server."
            )
        }
        _ => tr!("連線中斷，稍後自動重試。", "Offline. Retrying later."),
    }
}
fn problem(ui: &mut Ui, p: &Problem, review: bool) {
    let name = format!("#{}  {}", p.id, p.title);
    if p.url
        == format!(
            "{HOME}#/{}{}",
            if review {
                "review?problem="
            } else {
                "practice/"
            },
            p.id
        )
    {
        ui.add(egui::Hyperlink::from_label_and_url(
            bold(name, 14.5).color(theme::TEAL),
            &p.url,
        ));
    } else {
        ui.add(Label::new(bold(name, 14.5)).wrap());
    }
    let detail = match p.tag.as_str() {
        "overdue" => tf!("逾期 {} 天", "{} days overdue", p.overdue),
        "sprintEarly" => tr!("衝刺提前複習", "Early sprint review").into(),
        "confirm" => tr!("提前確認", "Early check").into(),
        "due" => tr!("當日到期", "Due that day").into(),
        "reinforce" => tr!("弱點加強", "Weak area").into(),
        "mix" => tr!("穿插練習", "Mixed practice").into(),
        "focus" => tr!("專攻練習", "Focused practice").into(),
        "topUp" => tr!("補充練習", "Extra practice").into(),
        _ => tr!("順序練習", "In order").into(),
    };
    let rewrite = if review && p.rewrite {
        tr!(" · 不看筆記重寫", " · Rewrite from memory")
    } else {
        ""
    };
    let premium = if p.premium { " · Premium" } else { "" };
    ui.label(soft(
        format!("{} · {detail}{rewrite}{premium}", p.difficulty),
        12.5,
    ));
}
pub(super) fn practiced_ids(s: &Session, h: &History) -> Vec<u32> {
    let mut ids = Vec::new();
    if h.complete {
        for r in h.rows.iter().filter(|r| r.day == s.today.date && r.counts) {
            if !ids.contains(&r.id) {
                ids.push(r.id);
            }
        }
    }
    ids
}
impl Today {
    fn summary(&self, stale: bool) -> String {
        let check = if self.practiced {
            tr!("已打卡", "Practiced")
        } else if stale {
            tr!("當日未打卡", "No practice")
        } else {
            tr!("尚未打卡", "Not yet practiced")
        };
        let coding = if self.coding {
            tf!("已寫 {} 題", "Coded {}", self.problems)
        } else {
            tr!("未寫程式", "No coding").into()
        };
        tf!(
            "連續 {} 天{} · {check} · {coding}",
            "Streak {}d{} · {check} · {coding}",
            self.streak,
            if !self.practiced && !stale {
                tr!("（截至昨天）", " (to yesterday)")
            } else {
                ""
            }
        )
    }
    fn details(&self, ui: &mut Ui, stale: bool, practiced: &str) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(self.summary(stale), 16.).color(theme::TEAL));
            ui.label(soft(
                tf!(
                    "獨立 {} 次 · 提示 {} 次 · 看解答 {} 次 · 未解 {} 次",
                    "Solo {} · Hints {} · Solution {} · Unsolved {}",
                    self.solo,
                    self.hint,
                    self.solution,
                    self.fail
                ),
                13.5,
            ));
            ui.label(soft(
                tf!(
                    "回想 {} · 卡片 {} · 講解 {} · 模擬 {} · 行為面試 {}",
                    "Recall {} · Cards {} · Explanations {} · Mocks {} · Behavioral {}",
                    self.recalled,
                    self.cards,
                    self.explanations,
                    self.mocks,
                    self.behavioral
                ),
                13.,
            ));
            if !practiced.is_empty() {
                ui.label(soft(
                    tf!("已有練習紀錄  {practiced}", "Practiced  {practiced}"),
                    13.,
                ));
            }
            if let Some(day) = &self.interview {
                ui.label(soft(
                    tf!("面試衝刺 · {day}", "Interview sprint · {day}"),
                    13.,
                ));
            }
            if !self.makeup.is_empty() {
                ui.label(soft(
                    tf!(
                        "補簽期限 {} · 剩餘保護 {} 次",
                        "Make up by {} · {} freezes left",
                        self.makeup,
                        self.freezes
                    ),
                    13.,
                ));
            }
        });
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                tf!(
                    "複習  ·  剩 {} 題",
                    "Review  ·  {} left",
                    self.reviews.len()
                ),
                16.,
            ));
            ui.label(soft(
                tf!(
                    "已複習 {} · 共到期 {} · 延後 {}",
                    "{} reviewed · {} due · {} deferred",
                    self.done,
                    self.due,
                    self.later
                ),
                13.,
            ));
        });
        for p in &self.reviews {
            problem(ui, p, true);
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                tf!("新題  ·  剩 {} 題", "New  ·  {} left", self.fresh.len()),
                16.,
            ));
            ui.label(soft(
                tf!(
                    "已開始 {} / {} 題",
                    "Started {} / {}",
                    self.started,
                    self.goal
                ),
                13.,
            ));
        });
        if self.easier {
            ui.label(soft(
                tr!("Coach 已調低難度。", "Coach lowered the difficulty."),
                13.,
            ));
        }
        for p in &self.fresh {
            problem(ui, p, false);
        }
    }
}
impl Coach {
    pub fn assistant_hint(&self, date: NaiveDate) -> Option<String> {
        self.session.as_ref()?;
        Some(match self.current(date) {
            Some(t) => tf!(
                "Coach{} · {} · 待複習 {} 題 · 新題 {} 題",
                "Coach{} · {} · {} reviews · {} new",
                if self.error.is_some() || self.pending.is_some() {
                    tr!(" 上次同步", " cached")
                } else {
                    ""
                },
                t.summary(false),
                t.reviews.len(),
                t.fresh.len()
            ),
            None => tr!(
                "Coach 尚未取得今日題單，請到刷題頁重新整理。",
                "Refresh Practice to get your daily plan."
            )
            .into(),
        })
    }
    pub fn planned_link(&self, date: NaiveDate, id: u32) -> Option<&str> {
        let t = self.current(date)?;
        t.reviews
            .iter()
            .chain(&t.fresh)
            .find(|p| p.id == id)
            .map(|p| p.url.as_str())
    }
    fn history(&mut self, ui: &mut Ui) {
        let Some(h) = self.session.as_ref().and_then(|s| s.history.as_ref()) else {
            return;
        };
        let last = Local::now().date_naive();
        let first = (last - chrono::Duration::days(6)).to_string();
        let end = last.to_string();
        let week: Vec<_> = h
            .rows
            .iter()
            .filter(|r| r.coding && r.day >= first && r.day <= end)
            .collect();
        ui.add_space(8.);
        ui.label(bold(tr!("練習紀錄", "History"), 17.));
        if !h.complete {
            ui.label(
                soft(
                    tr!(
                        "部分紀錄尚未更新，請稍後重新整理。",
                        "History incomplete. Refresh later."
                    ),
                    13.,
                )
                .color(theme::SEAL),
            );
        }
        ui.label(soft(
            tf!(
                "近 7 天實作 {} 次 · 自己解出 {} 次 · 用提示 {} 次",
                "7 days · {} attempts · {} solo · {} with hints",
                week.len(),
                week.iter().filter(|r| r.rating == "solo").count(),
                week.iter()
                    .filter(|r| r.hints > 0 || r.rating == "hint")
                    .count()
            ),
            13.5,
        ));
        if ui
            .checkbox(&mut self.code_only, tr!("只看實際寫程式", "Coding only"))
            .changed()
        {
            self.page = 0;
        }
        let rows: Vec<_> = h
            .rows
            .iter()
            .filter(|r| !self.code_only || r.coding)
            .collect();
        if rows.is_empty() {
            ui.label(soft(
                tr!("沒有符合條件的紀錄。", "No matching attempts."),
                13.,
            ));
            return;
        }
        let pages = rows.len().div_ceil(PAGE);
        self.page = self.page.min(pages - 1);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.page > 0, egui::Button::new(tr!("上一頁", "Prev")))
                .clicked()
            {
                self.page -= 1;
            }
            ui.label(soft(
                tf!(
                    "{} / {} 頁 · {} 筆",
                    "{} / {} · {} attempts",
                    self.page + 1,
                    pages,
                    rows.len()
                ),
                13.,
            ));
            if ui
                .add_enabled(
                    self.page + 1 < pages,
                    egui::Button::new(tr!("下一頁", "Next")),
                )
                .clicked()
            {
                self.page += 1;
            }
        });
        for row in rows.into_iter().skip(self.page * PAGE).take(PAGE) {
            ui.separator();
            ui.add(Label::new(bold(format!("#{}  {}", row.id, row.title), 14.)).wrap());
            let kind = match row.mode.as_str() {
                "import" => tr!("匯入", "Imported"),
                "explain" => tr!("講解", "Explanation"),
                _ if row.recalled => tr!("只回想", "Recall"),
                "mock" => tr!("模擬", "Mock"),
                "review" => tr!("複習", "Review"),
                _ => tr!("新練習", "Practice"),
            };
            let result = if !row.coding {
                ""
            } else {
                match row.rating.as_str() {
                    "solo" => tr!(" · 獨立解出", " · Solo"),
                    "hint" => tr!(" · 用提示", " · Hints"),
                    "solution" => tr!(" · 看解答", " · Solution"),
                    _ => tr!(" · 未解", " · Unsolved"),
                }
            };
            let minutes = row
                .minutes
                .map(|n| tf!(" · {n} 分", " · {n} min"))
                .unwrap_or_default();
            ui.label(soft(format!("{} · {kind}{result}{minutes}", row.day), 13.));
            if row.hints > 0 || row.saw || !row.stuck.is_empty() {
                ui.label(soft(
                    tf!(
                        "提示 {} 層{}  {}",
                        "Hints {}{}  {}",
                        row.hints,
                        if row.saw {
                            tr!(" · 看過解答", " · Viewed solution")
                        } else {
                            ""
                        },
                        row.stuck.join("、")
                    ),
                    12.5,
                ));
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, date: NaiveDate) {
        let now = now_ms();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("LeetCode Coach", 20.));
            self.connection_button(ui);
            if ui
                .add_enabled(
                    self.pending.is_none() && !self.setup.busy() && now >= self.blocked_until,
                    egui::Button::new(tr!("重新整理", "Refresh")),
                )
                .clicked()
            {
                self.run();
            }
        });
        self.connection_panel(ui);
        if let Some(code) = self.error.as_deref() {
            ui.label(soft(status(code, self.partial), 13.5).color(theme::SEAL));
            if let Some(next) = self.next {
                if let Some(time) = chrono::DateTime::from_timestamp_millis(next) {
                    ui.label(soft(
                        tf!(
                            "下次更新 {}",
                            "Next update {}",
                            time.with_timezone(&Local).format("%H:%M:%S")
                        ),
                        12.5,
                    ));
                }
            }
        }
        if self.pending.is_some() {
            ui.label(soft(
                tr!(
                    "正在背景更新，服務喚醒可能需要一分鐘。",
                    "Updating in the background. Coach may take a minute to wake up."
                ),
                13.,
            ));
        }
        let Some(s) = self.session.as_ref() else {
            if crate::COMMUNITY
                && !self.setup.open
                && self.pending.is_none()
                && self.error.is_none()
            {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold(tr!("使用自己的題單","Your practice plan"), 17.));
                    ui.label(soft(tr!("連接自己的 LeetCoach 帳號，即可查看每日複習、新題和連續天數。這是選用功能，任務清單不會傳給 Coach。","Connect your LeetCoach account to see daily reviews, new problems and your streak. This is optional. Your tasks stay on this device."), 14.));
                });
            }
            return;
        };
        let stale = !s.current(date, now);
        if stale {
            let label = if date
                .pred_opt()
                .is_some_and(|d| d.to_string() == s.today.date)
            {
                tr!("昨天的資料", "Yesterday")
            } else {
                tr!("舊資料", "Past data")
            };
            ui.label(
                bold(
                    tf!(
                        "{label} · {}，不列入今天",
                        "{label} · {} · Not counted today",
                        s.today.date
                    ),
                    15.,
                )
                .color(theme::SEAL),
            );
        }
        if let Some(time) = chrono::DateTime::from_timestamp_millis(s.checked) {
            let prefix = if self.error.is_some() || self.pending.is_some() || stale {
                tr!("快取", "Cached")
            } else {
                tr!("已同步", "Synced")
            };
            ui.label(soft(
                tf!(
                    "{prefix} {} · 每 10 分鐘更新",
                    "{prefix} {} · Every 10 min",
                    time.with_timezone(&Local).format("%m/%d %H:%M")
                ),
                13.,
            ));
        }
        ui.hyperlink_to(tr!("開啟 Coach", "Open Coach"), HOME);
        ui.label(soft(
            tr!(
                "點題名到 Coach 練習。To-Do 打勾只影響本機計畫。",
                "Open a problem to practice in Coach. Checkboxes only update To-Do."
            ),
            13.,
        ));
        let ids = s
            .history
            .as_ref()
            .map(|h| practiced_ids(s, h))
            .unwrap_or_default()
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join("、");
        s.today.details(ui, stale, &ids);
        self.history(ui);
    }
}
