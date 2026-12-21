use super::*;
use crate::theme::{self, bold, soft};
use egui::Ui;

pub(crate) fn custom_server() -> bool {
    false
}
#[derive(Default)]
pub(super) struct Setup {
    pub(super) open: bool,
    stored: bool,
    confirm: bool,
    draft: String,
    generation: u64,
    error: Option<String>,
    pending: Option<Receiver<Verification>>,
}
#[derive(Deserialize)]
struct Verification {
    #[serde(default)]
    verified: bool,
    error: Option<String>,
    retry: Option<u64>,
}
impl Setup {
    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn reset_input(&mut self) {
        self.draft.clear();
        self.generation += 1;
        self.confirm = false;
        self.error = None;
    }
    fn verify(&mut self, root: PathBuf) {
        let key = self.draft.trim().to_owned();
        self.reset_input();
        if !credential::valid(&key) {
            self.error = Some("invalid_token".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            // The desktop only passes the candidate to the local reader process. No command-line secret.
            let result = node(&root)
                .arg("--verify")
                .env_remove("LEETCODE_COACH_BASE_URL")
                .env("LEETCODE_COACH_KEY", &key)
                .output();
            let mut check = result
                .ok()
                .filter(|r| r.status.success())
                .and_then(|r| serde_json::from_slice::<Verification>(&r.stdout).ok())
                .unwrap_or(Verification {
                    verified: false,
                    error: Some("node".into()),
                    retry: None,
                });
            if check.verified
                && check.error.is_none()
                && credential::save(credential::TARGET, &key).is_err()
            {
                check.error = Some("credential".into());
            }
            let _ = tx.send(check);
        });
    }
}
impl Coach {
    fn forget_local(&self) -> std::io::Result<()> {
        if crate::COMMUNITY {
            let dir = std::env::var_os("LOCALAPPDATA").ok_or(std::io::ErrorKind::NotFound)?;
            let file = PathBuf::from(dir).join("CorgiTodo").join("coach-v2.bin");
            match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        credential::forget(credential::TARGET)
    }
    fn switched(&mut self) {
        self.setup = Setup::default();
        self.session = None;
        self.error = None;
        self.partial = false;
        self.failures = 0;
        self.page = 0;
        self.next = Some(now_ms());
    }
    pub(super) fn poll_setup(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.setup.pending else {
            return;
        };
        let check = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            Err(_) => Verification {
                verified: false,
                error: Some("node".into()),
                retry: None,
            },
        };
        self.setup.pending = None;
        if check.verified && check.error.is_none() {
            self.switched();
        } else {
            self.setup.error = Some(check.error.unwrap_or_else(|| "format".into()));
            if let Some(s) = check.retry.filter(|n| *n > 0) {
                self.blocked_until =
                    now_ms().saturating_add((s.min(i64::MAX as u64 / 1000) * 1000) as i64);
            }
        }
    }
    pub(super) fn connection_button(&mut self, ui: &mut Ui) {
        if custom_server() {
            return;
        }
        let label = if self.setup.open {
            tr!("收起設定", "Close setup")
        } else if self.session.is_some() {
            tr!("管理連線", "Manage key")
        } else {
            tr!("連接 Coach", "Connect Coach")
        };
        if ui
            .add_enabled(!self.setup.busy(), egui::Button::new(label))
            .clicked()
        {
            self.setup.reset_input();
            self.setup.open = !self.setup.open;
            if self.setup.open {
                match credential::read(credential::TARGET) {
                    Ok(value) => self.setup.stored = value.is_some(),
                    Err(_) => self.setup.error = Some("credential".into()),
                }
            }
        }
    }
    pub fn close_setup(&mut self) {
        if self.setup.open && !self.setup.busy() {
            self.setup.open = false;
            self.setup.reset_input();
        }
    }
    pub(super) fn connection_panel(&mut self, ui: &mut Ui) {
        if !self.setup.open {
            return;
        }
        let ready = self.pending.is_none() && !self.setup.busy() && self.blocked_until <= now_ms();
        super::view::card().show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(bold(tr!("連接 LeetCode Coach","Connect LeetCode Coach"),16.));
            ui.hyperlink_to(tr!("前往帳號建立金鑰","Create a key in your account"),"https://coach.legoli.dev/#/account");
            ui.label(soft(tr!("在 Personal API keys 選 today:read 讀題單，另選 attempts:read 看練習紀錄。","In Personal API keys, select today:read for your plan and attempts:read for your history."),13.));
            if self.setup.busy(){
                ui.spinner();
                ui.label(tr!("正在驗證，最多需要 90 秒。","Verifying your key. Allow up to 90 seconds."));
                return;
            }
            if self.setup.confirm{
                ui.label(tr!("移除這台電腦上的金鑰及練習快取？Coach 上的金鑰與紀錄會保留。","Remove the local key and practice cache? Your Coach account and records will stay intact."));
                ui.horizontal(|ui|{
                    if ui.add_enabled(ready,egui::Button::new(tr!("確認移除","Remove key"))).clicked(){
                        if self.forget_local().is_ok(){self.switched();}
                        else{self.setup.error=Some("credential".into());self.setup.confirm=false;}
                    }
                    if ui.button(tr!("取消","Cancel")).clicked(){self.setup.confirm=false;}
                });
                return;
            }
            ui.label(soft(if self.setup.stored{tr!("目前使用 To-Do 儲存的金鑰。","Using the key saved by To-Do.")}else{tr!("只需貼上金鑰，不含 Bearer。","Paste just the key, without Bearer.")},13.));
            let input=ui.add(egui::TextEdit::singleline(&mut self.setup.draft).id_salt(("coach-secret",self.setup.generation)).password(true).char_limit(90).desired_width(f32::INFINITY).hint_text(tr!("貼上新金鑰","Paste a new key")));
            ui.label(soft(tr!("驗證後儲存至 Windows 認證管理員。只有這個 Windows 使用者的公開版會使用這把金鑰。","After verification, this edition saves the key in Windows Credential Manager for your Windows profile."),12.5));
            ui.horizontal_wrapped(|ui|{
                let enabled=ready&&!self.setup.draft.trim().is_empty();
                let enter=input.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter));
                if ui.add_enabled(enabled,egui::Button::new(tr!("驗證並儲存","Verify and save"))).clicked() || (enabled&&enter){
                    if let Some(root)=self.root.clone(){self.setup.verify(root)}
                }
                if self.setup.stored && ui.add_enabled(ready,egui::Button::new(tr!("移除儲存的金鑰","Remove saved key"))).clicked(){self.setup.reset_input();self.setup.confirm=true;}
            });
            if let Some(err)=&self.setup.error{
                ui.label(soft(if err=="credential"{tr!("無法存取 Windows 認證管理員。","Windows Credential Manager is unavailable.")}else if err=="invalid_token"{tr!("金鑰無效，請複製完整金鑰。","Invalid key. Copy the complete key.")}else{super::view::status(err,false)},13.).color(theme::SEAL));
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masked_entry_fits_both_languages_and_is_forgotten_when_closed() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let dummy = "visible-only-to-this-test";
        for en in [false, true] {
            crate::language::set(en);
            let mut c = Coach::default();
            c.setup.open = true;
            c.setup.stored = true;
            c.setup.draft = dummy.into();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400., 920.),
                )),
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().inner_margin(22.))
                    .show(ctx, |ui| {
                        let right = ui.max_rect().right();
                        c.connection_panel(ui);
                        assert!(ui.min_rect().right() <= right + 1.);
                    });
            });
            let mut save = false;
            for shape in frame.shapes {
                if let egui::Shape::Text(t) = shape.shape {
                    assert!(!t.galley.job.text.contains(dummy));
                    save |= t.galley.job.text == tr!("驗證並儲存", "Verify and save");
                }
            }
            assert!(save);
            c.close_setup();
            assert!(!c.setup.open && c.setup.draft.is_empty());
        }
        crate::language::set(false)
    }
    #[test]
    fn bad_key_does_not_clear_original_session() {
        let mut c = Coach::default();
        c.session = Some(serde_json::from_str(include_str!("example.json")).unwrap());
        c.setup.draft = "bad".into();
        c.setup.verify(PathBuf::new());
        assert_eq!(c.setup.error.as_deref(), Some("invalid_token"));
        assert!(c.session.is_some() && c.setup.draft.is_empty() && !c.setup.busy());
    }
}
