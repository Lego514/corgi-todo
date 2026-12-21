//! Portable build. Only imports generic UI, timer and Coach modules.
//! No discovery of workspace files, job plans, profiles, assistants or private credentials.
#![windows_subsystem = "windows"]
const COMMUNITY: bool = true;
#[macro_use]
mod language {
    use std::cell::Cell;
    thread_local! {static EN:Cell<bool>=const{Cell::new(true)};}
    pub fn english() -> bool {
        EN.get()
    }
    pub fn set(value: bool) {
        EN.set(value)
    }
    macro_rules! tr {
        ($zh:expr,$en:expr $(,)?) => {
            if $crate::language::english() {
                $en
            } else {
                $zh
            }
        };
    }
    macro_rules! tf {($zh:literal,$en:literal $(,$arg:expr)* $(,)?)=>{if $crate::language::english(){format!($en $(,$arg)*)}else{format!($zh $(,$arg)*)}};}
}
mod clock;
#[allow(dead_code)]
mod coach;
mod corgi;
#[path = "community/tasks.rs"]
mod tasks;
#[allow(dead_code)]
mod theme;
use chrono::{Datelike, Local, NaiveDate, Utc};
use clock::Phase;
use corgi::Mood;
use eframe::egui::{self, *};
use std::{io, path::PathBuf, time::Duration};
use tasks::{Data, Entry, Repeat, Store, EVERY, WEEK};
use theme::{bold, soft};
fn main() -> eframe::Result {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("icon");
    let viewport = ViewportBuilder::default()
        .with_title("Corgi To-Do")
        .with_inner_size([486., 790.])
        .with_min_inner_size([400., 490.])
        .with_icon(icon);
    eframe::run_native(
        "Corgi To-Do",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            cc.egui_ctx
                .style_mut(|s| s.interaction.selectable_labels = false);
            let app: Box<dyn eframe::App> = match App::open() {
                Ok(app) => Box::new(app),
                Err(err) => Box::new(Problem(err.kind())),
            };
            Ok(app)
        }),
    )
}
struct Problem(io::ErrorKind);
impl eframe::App for Problem {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        CentralPanel::default().show(ctx,|ui|{
            ui.heading("Corgi To-Do");
            ui.label(if self.0==io::ErrorKind::WouldBlock{"Already open. Switch to your other Corgi To-Do window.\n已經在執行，請切回原視窗。"}else{"Cannot open local tasks. Check %LOCALAPPDATA%\\CorgiTodo. Existing data was not replaced.\n無法讀取本機任務，原資料未覆寫。"});
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Today,
    All,
    Coach,
}
struct App {
    store: Store,
    data: Data,
    tab: Tab,
    today: NaiveDate,
    date: NaiveDate,
    draft: Entry,
    edit: Option<usize>,
    delete: Option<usize>,
    show_form: bool,
    focus_input: bool,
    show_clock: bool,
    pinned: bool,
    error: Option<String>,
    dirty: bool,
    coach: coach::Coach,
}
fn card() -> Frame {
    Frame::none()
        .fill(theme::SHEET)
        .inner_margin(Margin::same(14.))
        .rounding(15.)
}
fn primary(label: &str) -> Button<'_> {
    Button::new(bold(label, 14.).color(Color32::WHITE))
        .fill(theme::INK)
        .min_size(vec2(0., 31.))
}
fn weekday(index: usize) -> &'static str {
    tr!(
        ["一", "二", "三", "四", "五", "六", "日"],
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    )[index]
}
fn date_label(d: NaiveDate) -> String {
    tr!(
        format!(
            "{}月{}日  週{}",
            d.month(),
            d.day(),
            weekday(d.weekday().num_days_from_monday() as usize)
        ),
        d.format("%a, %b %-d").to_string()
    )
}
fn repeat_label(r: &Repeat) -> String {
    match *r {
        Repeat::Once => tr!("單次", "Once").into(),
        EVERY => tr!("每天", "Daily").into(),
        WEEK => tr!("週一至五", "Weekdays").into(),
        Repeat::Days(mask) => mask
            .iter()
            .enumerate()
            .filter(|(_, v)| **v)
            .map(|(i, _)| weekday(i))
            .collect::<Vec<_>>()
            .join(" "),
    }
}
impl App {
    fn open() -> io::Result<Self> {
        let folder =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?)
                .join("CorgiTodo");
        let (store, data) = Store::open(&folder)?;
        let exe = std::env::current_exe()?;
        Ok(Self::new(
            store,
            data,
            coach::Coach::open(exe.parent().ok_or(io::ErrorKind::NotFound)?),
        ))
    }
    fn new(store: Store, data: Data, coach: coach::Coach) -> Self {
        let today = Local::now().date_naive();
        language::set(data.english);
        Self {
            store,
            data,
            tab: Tab::Today,
            today,
            date: today,
            draft: Entry::default(),
            edit: None,
            delete: None,
            show_form: false,
            focus_input: false,
            show_clock: false,
            pinned: false,
            error: None,
            dirty: false,
            coach,
        }
    }
    fn persist(&mut self) {
        self.dirty = self.store.save(&self.data).is_err()
    }
    fn switch(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.delete = None;
            self.coach.close_setup();
            if tab != Tab::Coach && !self.show_form {
                self.date = self.today
            }
        }
    }
    fn change_day(&mut self, today: NaiveDate) {
        if today != self.today {
            if self.date == self.today && !self.show_form {
                self.date = today
            }
            self.today = today;
        }
    }
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(42., 45.), Sense::hover());
            corgi::paint(ui.painter(), r.center(), 37., Mood::Idle);
            ui.label(bold("Corgi To-Do", 22.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                ui.spacing_mut().button_padding = vec2(9., 5.);
                if ui
                    .add(
                        Button::new(bold(tr!("EN", "中"), 14.).color(theme::TEAL))
                            .fill(theme::SHEET),
                    )
                    .on_hover_text(tr!("Switch to English", "切換繁體中文"))
                    .clicked()
                {
                    self.data.english = !self.data.english;
                    language::set(self.data.english);
                    self.persist();
                    ui.ctx().request_repaint();
                }
                if ui
                    .checkbox(&mut self.pinned, soft(tr!("置頂", "Pin"), 13.))
                    .changed()
                {
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned {
                            WindowLevel::AlwaysOnTop
                        } else {
                            WindowLevel::Normal
                        }));
                }
                self.timer_toggle(ui);
            });
        });
        if self.show_clock || self.data.clock.phase != Phase::Idle {
            self.timer(ui)
        }
        ui.add_space(9.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            for (tab, name) in [
                (Tab::Today, tr!("今天", "Today")),
                (Tab::All, tr!("所有任務", "All tasks")),
                (Tab::Coach, "LeetCoach"),
            ] {
                let chosen = self.tab == tab;
                let response = ui
                    .add(
                        Label::new(bold(name, 16.).color(if chosen {
                            theme::INK
                        } else {
                            theme::INK_SOFT
                        }))
                        .sense(Sense::click()),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if chosen {
                    let y = response.rect.bottom() + 5.;
                    ui.painter().line_segment(
                        [
                            pos2(response.rect.left(), y),
                            pos2(response.rect.right(), y),
                        ],
                        Stroke::new(3_f32, theme::FUR),
                    );
                }
                if response.clicked() {
                    self.switch(tab);
                }
            }
        });
        ui.add_space(6.);
        ui.separator();
        ui.add_space(8.);
    }
    fn timer_toggle(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(34., 30.), Sense::click());
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr!("柯基鐘", "Corgi timer"));
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                true,
                self.show_clock,
                tr!("柯基鐘", "Corgi timer"),
            )
        });
        if response.clicked() {
            self.show_clock = !self.show_clock;
        }
        let p = ui.painter();
        if response.hovered() || self.show_clock {
            p.rect_filled(rect, 9., theme::PAPER_DEEP);
        }
        let c = rect.center() + Vec2::new(0., 1.);
        let at = |x, y| c + Vec2::new(x, y);
        let ink = if self.show_clock {
            theme::TEAL
        } else {
            theme::INK
        };
        for sign in [-1., 1.] {
            p.add(Shape::convex_polygon(
                vec![
                    at(sign * 3., -7.),
                    at(sign * 9., -12.),
                    at(sign * 10., -10.),
                    at(sign * 10., -3.),
                ],
                theme::FUR,
                Stroke::new(1.0_f32, theme::FUR_DEEP),
            ));
            p.line_segment(
                [at(sign * 5., 7.), at(sign * 7., 10.)],
                Stroke::new(2.0_f32, ink),
            );
        }
        p.circle(c, 8.6, theme::SHEET, Stroke::new(1.7_f32, ink));
        p.line_segment([at(0., -5.), c], Stroke::new(1.6_f32, ink));
        p.line_segment([c, at(4., 2.)], Stroke::new(1.6_f32, ink));
        p.circle_filled(c, 1.65, theme::FUR);
    }

    fn timer(&mut self, ui: &mut Ui) {
        let now = Utc::now().timestamp_millis();
        let c = &mut self.data.clock;
        let mut changed = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(81., 84.), Sense::hover());
                let sec = (c.remaining(now) + 999) / 1000;
                ui.painter()
                    .circle_stroke(r.center(), 37., Stroke::new(4_f32, theme::PAPER_DEEP));
                theme::paint_ring(
                    ui.painter(),
                    r.center(),
                    37.,
                    c.remaining(now) as f32 / c.total_ms() as f32,
                    Stroke::new(4_f32, theme::TEAL),
                );
                corgi::paint(
                    ui.painter(),
                    r.center(),
                    50.,
                    match (c.phase, c.running) {
                        (Phase::Idle, _) => Mood::Idle,
                        (Phase::Focus, true) => Mood::Focus,
                        (Phase::Focus, false) => Mood::Paused,
                        (Phase::Break, _) => Mood::Break,
                    },
                );
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(format!("{:02}:{:02}", sec / 60, sec % 60), 25.));
                        ui.label(soft(
                            tf!(
                                "今日 {} 輪",
                                "{} rounds today",
                                c.rounds_today(&self.today.to_string())
                            ),
                            12.,
                        ));
                    });
                    ui.horizontal_wrapped(|ui| {
                        let main = match (c.phase, c.running) {
                            (Phase::Break, _) => tr!("跳過休息", "Skip break"),
                            (_, true) => tr!("暫停", "Pause"),
                            (Phase::Focus, false) => tr!("繼續", "Resume"),
                            _ => tr!("開始專心", "Start focus"),
                        };
                        if ui.add(primary(main)).clicked() {
                            c.press_main(now);
                            changed = true;
                        }
                        if c.phase == Phase::Focus && ui.button(tr!("重設", "Reset")).clicked() {
                            c.reset();
                            changed = true;
                        }
                    });
                    if c.phase == Phase::Idle {
                        ui.horizontal(|ui| {
                            for min in clock::FOCUS_LENGTHS_MIN {
                                if ui
                                    .selectable_label(c.focus_min == min, format!("{min} min"))
                                    .clicked()
                                {
                                    c.set_length(min);
                                    changed = true;
                                }
                            }
                        });
                    }
                });
            });
        });
        if changed {
            self.persist()
        }
    }
    fn start_form(&mut self, id: Option<usize>) {
        self.draft = id
            .map(|i| self.data.tasks[i].entry.clone())
            .unwrap_or(Entry {
                repeat: EVERY,
                ..Default::default()
            });
        self.edit = id;
        self.delete = None;
        self.error = None;
        self.focus_input = true;
        self.show_form = true;
    }
    fn form(&mut self, ui: &mut Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(
                if self.edit.is_some() {
                    tr!("編輯任務", "Edit task")
                } else {
                    tr!("新增任務", "New task")
                },
                18.,
            ));
            ui.add_space(4.);
            let field = ui.add(
                TextEdit::singleline(&mut self.draft.title)
                    .char_limit(160)
                    .hint_text(tr!("要做什麼？", "What do you want to do?"))
                    .desired_width(f32::INFINITY)
                    .margin(vec2(8., 8.)),
            );
            if self.focus_input {
                field.request_focus();
                self.focus_input = false;
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = vec2(8., 6.);
                ui.spacing_mut().item_spacing.x = 4.;
                ui.selectable_value(&mut self.draft.repeat, Repeat::Once, tr!("單次", "Once"));
                ui.selectable_value(&mut self.draft.repeat, EVERY, tr!("每天", "Daily"));
                ui.selectable_value(&mut self.draft.repeat, WEEK, tr!("平日", "Weekdays"));
                let custom = !matches!(self.draft.repeat, Repeat::Once | EVERY | WEEK);
                if ui.selectable_label(custom, tr!("自訂", "Custom")).clicked() {
                    self.draft.repeat = Repeat::Days([false; 7]);
                }
            });
            if let Repeat::Days(mask) = &mut self.draft.repeat {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    ui.spacing_mut().button_padding = vec2(7., 5.);
                    for (i, enabled) in mask.iter_mut().enumerate() {
                        ui.toggle_value(enabled, weekday(i));
                    }
                });
            }
            let start = self
                .edit
                .map(|i| &self.data.tasks[i])
                .filter(|t| !(t.entry.repeat != Repeat::Once && self.draft.repeat == Repeat::Once))
                .map(|t| t.start.clone())
                .unwrap_or(self.date.to_string());
            ui.horizontal_wrapped(|ui| {
                ui.label(soft(
                    if self.draft.repeat == Repeat::Once {
                        start
                    } else {
                        tf!("從 {start} 起", "From {start}")
                    },
                    13.,
                ));
                ui.label(soft(tr!("時間（選填）", "Time (optional)"), 13.));
                ui.add(
                    TextEdit::singleline(&mut self.draft.time)
                        .desired_width(64.)
                        .char_limit(5)
                        .hint_text("09:30"),
                );
            });
            if let Some(error) = &self.error {
                ui.label(soft(error, 13.).color(theme::SEAL));
            }
            ui.add_space(6.);
            ui.horizontal(|ui| {
                if ui.add(primary(tr!("儲存", "Save task"))).clicked() || enter {
                    match self
                        .data
                        .save_entry(self.edit, self.date, self.draft.clone())
                    {
                        Err(e) => self.error = Some(e.into()),
                        Ok(()) => {
                            self.show_form = false;
                            self.edit = None;
                            self.persist();
                        }
                    }
                }
                if ui.button(tr!("取消", "Cancel")).clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    self.show_form = false;
                    self.edit = None;
                }
            });
        });
    }
    fn agenda(&mut self, ui: &mut Ui) {
        let all = self.tab == Tab::All;
        if !all {
            ui.horizontal(|ui| {
                ui.spacing_mut().button_padding = vec2(10., 5.);
                ui.add_enabled_ui(!self.show_form, |ui| {
                    if ui
                        .button("<")
                        .on_hover_text(tr!("前一天", "Previous day"))
                        .clicked()
                    {
                        self.date = self.date.pred_opt().unwrap_or(self.date);
                        self.delete = None;
                    }
                    ui.label(bold(date_label(self.date), 17.));
                    if ui
                        .button(">")
                        .on_hover_text(tr!("後一天", "Next day"))
                        .clicked()
                    {
                        self.date = self.date.succ_opt().unwrap_or(self.date);
                        self.delete = None;
                    }
                    if self.date != self.today && ui.small_button(tr!("回今天", "Today")).clicked()
                    {
                        self.date = self.today;
                        self.delete = None;
                    }
                });
            });
        }
        let rows = self.data.rows(self.date, all);
        let day = self.date.to_string();
        let done = rows
            .iter()
            .filter(|&&i| self.data.tasks[i].done.contains(&day))
            .count();
        ui.add_space(5.);
        if self.show_form {
            self.form(ui);
            return;
        }
        if self.data.tasks.is_empty() {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(8.);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(82., 78.), Sense::hover());
                    corgi::paint(ui.painter(), r.center(), 72., Mood::Idle);
                    ui.add_space(4.);
                    ui.label(bold(tr!("從第一件事開始", "Plan your first task"), 21.));
                    ui.label(soft(
                        tr!(
                            "只排一天，或選擇每週要重複的日子。",
                            "Choose one day or build a weekly routine."
                        ),
                        14.,
                    ));
                    ui.add_space(11.);
                    if ui
                        .add(primary(tr!("＋ 新增任務", "+ Add a task")))
                        .clicked()
                    {
                        self.start_form(None);
                    }
                    ui.add_space(9.);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if all {
                    ui.label(bold(tf!("全部 {} 項", "All tasks ({})", rows.len()), 17.));
                } else {
                    ui.label(bold(
                        tf!("完成 {done} / {} 項", "{done} / {} done", rows.len()),
                        17.,
                    ));
                    if done > 0 && done == rows.len() {
                        theme::paint_paw(
                            ui.painter(),
                            ui.cursor().min + vec2(10., 12.),
                            20.,
                            theme::FUR,
                        );
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(primary(tr!("＋ 新增任務", "+ Add task"))).clicked() {
                        self.start_form(None);
                    }
                });
            });
            if !all && !rows.is_empty() {
                ui.add(
                    ProgressBar::new(done as f32 / rows.len() as f32)
                        .desired_height(6.)
                        .fill(theme::TEAL),
                );
            }
            if rows.is_empty() {
                ui.label(soft(
                    tr!("這天還沒有任務。", "Nothing scheduled for this day."),
                    14.,
                ));
            }
            ui.add_space(6.);
            for id in rows {
                let mut remove = false;
                ui.push_id(id, |ui| {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let task = &self.data.tasks[id];
                        let mut checked = task.done.contains(&day) && !all;
                        let mut meta = repeat_label(&task.entry.repeat);
                        if all {
                            meta.push_str(&format!(" · {}", task.start));
                        }
                        if !task.entry.time.is_empty() {
                            meta = format!("{} · {meta}", task.entry.time);
                        }
                        let title = if checked {
                            bold(&task.entry.title, 16.)
                                .strikethrough()
                                .color(theme::INK_FADED)
                        } else {
                            bold(&task.entry.title, 16.)
                        };
                        let mut toggle = false;
                        let mut edit = false;
                        ui.horizontal_top(|ui| {
                            if !all {
                                toggle = ui.checkbox(&mut checked, "").changed();
                            }
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 98.).max(90.));
                                ui.add(Label::new(title).wrap());
                                ui.label(soft(meta, 12.5).color(theme::TEAL));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if ui
                                    .small_button("×")
                                    .on_hover_text(tr!("刪除任務", "Delete task"))
                                    .clicked()
                                {
                                    self.delete = Some(id);
                                }
                                edit = ui.small_button(tr!("編輯", "Edit")).clicked();
                            });
                        });
                        if toggle {
                            self.data.tasks[id].toggle(self.date);
                            self.persist();
                        }
                        if edit {
                            self.start_form(Some(id));
                        }
                        if self.delete == Some(id) {
                            ui.label(
                                soft(
                                    tr!(
                                        "刪除這項任務及所有勾選紀錄？",
                                        "Delete this task and all its checkmarks?"
                                    ),
                                    13.,
                                )
                                .color(theme::SEAL),
                            );
                            ui.horizontal(|ui| {
                                remove = ui.button(tr!("刪除", "Delete")).clicked();
                                if ui.button(tr!("取消", "Cancel")).clicked() {
                                    self.delete = None;
                                }
                            });
                        }
                    });
                });
                ui.add_space(3.);
                if remove {
                    self.data.tasks.remove(id);
                    self.delete = None;
                    self.persist();
                    break;
                }
            }
        }
        if !all && self.date == self.today {
            ui.add_space(12.);
            if let Some(summary) = self.coach.assistant_hint(self.today) {
                ui.label(soft(summary, 14.));
                if ui.link(tr!("查看練習題", "View practice plan")).clicked() {
                    self.switch(Tab::Coach);
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .link(tr!("連接 LeetCoach", "Connect LeetCoach"))
                        .clicked()
                    {
                        self.switch(Tab::Coach);
                    }
                    ui.label(soft(
                        tr!(
                            "選用 · 顯示每日複習與新題",
                            "Optional · Daily reviews and new problems"
                        ),
                        13.,
                    ));
                });
            }
        }
    }
    fn body(&mut self, ui: &mut Ui) {
        self.header(ui);
        if self.dirty {
            ui.label(
                soft(
                    tr!(
                        "本機儲存失敗，請先重試再關閉。",
                        "Changes not saved. Retry before closing."
                    ),
                    14.,
                )
                .color(theme::SEAL),
            );
            if ui.button(tr!("重試", "Retry")).clicked() {
                self.persist();
            }
        }
        if self.tab == Tab::Coach {
            self.coach.show(ui, self.today)
        } else {
            self.agenda(ui)
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.change_day(Local::now().date_naive());
        self.coach.poll(ctx);
        if self
            .data
            .clock
            .tick(Utc::now().timestamp_millis(), &self.today.to_string())
            .is_some()
        {
            self.persist();
        }
        CentralPanel::default()
            .frame(Frame::none().fill(theme::PAPER))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt(self.tab as usize)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::none()
                            .inner_margin(Margin::same(20.))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.body(ui)
                            });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(if self.data.clock.running {
            250
        } else {
            1500
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_reader_ignores_legacy_environment_and_uses_only_its_own_executable() {
        let dir = tempfile::tempdir().unwrap();
        let cmd = coach::node(dir.path());
        assert_eq!(cmd.get_program(), dir.path().join("runtime/node.exe"));
        assert!(cmd.get_envs().all(|(name, _)| [
            "SystemRoot",
            "WINDIR",
            "LOCALAPPDATA",
            "TEMP",
            "TMP"
        ]
        .contains(&name.to_str().unwrap())));
        assert!(!coach::setup::custom_server());
        assert_eq!(coach::credential::TARGET, "CorgiTodo/LeetCoach/v1");
    }
    #[test]
    fn bilingual_window_fits_and_day_rolls_without_filling_in_tasks() {
        let dir = tempfile::tempdir().unwrap();
        let (store, data) = Store::open(dir.path()).unwrap();
        let mut app = App::new(store, data, coach::Coach::default());
        let ctx = Context::default();
        theme::install(&ctx);
        for en in [true, false] {
            language::set(en);
            for width in [400., 486.] {
                for state in 0..6 {
                    app.data.tasks.clear();
                    app.show_form = state == 1;
                    app.tab = match state {
                        3 => Tab::All,
                        4 => Tab::Coach,
                        _ => Tab::Today,
                    };
                    app.show_clock = state == 5;
                    if state >= 2 {
                        app.data
                            .save_entry(
                                None,
                                app.today,
                                Entry {
                                    title: "Read one chapter ".repeat(5),
                                    time: "09:30".into(),
                                    repeat: EVERY,
                                },
                            )
                            .unwrap();
                    }
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1600.))),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| {
                        CentralPanel::default()
                            .frame(Frame::none().inner_margin(20.))
                            .show(ctx, |ui| {
                                let right = ui.max_rect().right();
                                app.body(ui);
                                assert!(
                                    ui.min_rect().right() <= right + 1.,
                                    "state={state} en={en} width={width} actual={} right={right}",
                                    ui.min_rect().right()
                                );
                            });
                    });
                    if state == 0 {
                        assert!(output.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.job.text.contains(tr!("新增任務","Add a task")))))
                    }
                }
            }
        }
        app.data.tasks[0].toggle(app.today);
        app.change_day(app.today.succ_opt().unwrap());
        assert_eq!(app.date, app.today);
        assert!(!app.data.tasks[0].done.contains(&app.today.to_string()));
        assert_eq!(app.data.rows(app.today, false), vec![0]);
    }
}
