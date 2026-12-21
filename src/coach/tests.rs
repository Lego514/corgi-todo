use super::*;
fn fixture() -> Session {
    let mut s: Session = serde_json::from_str(include_str!("example.json")).unwrap();
    s.today.end = now_ms() + 3_600_000;
    s
}
fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 18).unwrap()
}

#[test]
fn automatic_refresh_at_start_midnight_or_ten_minutes_without_looping() {
    let mut c = Coach::open(Path::new("."));
    assert_eq!(c.next, Some(0));
    let mut s = fixture();
    let end = 1797656400000;
    s.today.end = end;
    assert!(s.current(date(), end - 1));
    assert!(!s.current(date(), end));
    assert!(!s.current(date().succ_opt().unwrap(), end - 1));
    c.session = Some(s);
    c.schedule(end - 900_000, 0);
    assert_eq!(c.next, Some(end - 300_000));
    c.schedule(end - 5_000, 0);
    assert_eq!(c.next, Some(end));
    c.schedule(end + 1, 0);
    assert_eq!(c.next, Some(end + 600_001));
}
#[test]
fn retry_after_stop_and_backoff() {
    let mut c = Coach::default();
    for code in [
        "missing",
        "unauthorized",
        "invalid_token",
        "token_expired",
        "insufficient_scope",
    ] {
        c.error = Some(code.into());
        c.schedule(1000, 0);
        assert!(c.next.is_none());
    }
    c.partial = true;
    c.schedule(1000, 0);
    assert_eq!(c.next, Some(601_000));
    for code in ["rate_limited", "unavailable"] {
        c.error = Some(code.into());
        c.schedule(1000, 37);
        assert_eq!(c.next, Some(38_000));
        assert_eq!(c.blocked_until, 38_000);
    }
    for (i, code) in ["offline", "timeout", "server_error"].iter().enumerate() {
        c.error = Some(code.to_string());
        c.schedule(1000, 0);
        assert_eq!(c.next, Some(1000 + (30_000 << i)));
    }
}
#[test]
fn active_practice_only_and_coach_links() {
    let mut s = fixture();
    assert_eq!(
        view::practiced_ids(&s, s.history.as_ref().unwrap()),
        vec![49]
    );
    s.history.as_mut().unwrap().rows[0].counts = false;
    assert!(view::practiced_ids(&s, s.history.as_ref().unwrap()).is_empty());
    let c = Coach {
        session: Some(s),
        ..Default::default()
    };
    assert_eq!(
        c.planned_link(date(), 1),
        Some("https://coach.legoli.dev/#/review?problem=1")
    );
    assert_eq!(
        c.planned_link(date(), 217),
        Some("https://coach.legoli.dev/#/practice/217")
    );
    assert_eq!(c.planned_link(date(), 49), None);
}
#[test]
fn preview_then_offline_and_stale_cache_is_not_today() {
    let mut c = Coach::default();
    let mut msg: Reply = serde_json::from_str(&format!(
        r#"{{"final":false,"session":{}}}"#,
        include_str!("example.json")
    ))
    .unwrap();
    msg.session.as_mut().unwrap().today.end = now_ms() + 1000;
    c.accept(msg, now_ms());
    assert!(c.current(date()).is_some());
    c.accept(
        Reply {
            finished: true,
            session: Some(fixture()),
            error: Some("offline".into()),
            retry: None,
            partial: false,
        },
        now_ms(),
    );
    assert!(c
        .assistant_hint(date())
        .unwrap()
        .contains(tr!("上次同步", "cached")));
    c.session.as_mut().unwrap().today.end = now_ms() - 1;
    assert!(c.current(date()).is_none());
    assert!(c.session.is_some());
}

#[test]
fn desktop_layout_fits() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    for width in [400., 480.] {
        for (linked, stale) in [(false, false), (true, false), (true, true)] {
            let mut c = Coach {
                session: linked.then(fixture),
                ..Coach::default()
            };
            if stale {
                c.session.as_mut().unwrap().today.end = now_ms() - 1;
                c.error = Some("offline".into());
            }
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 2400.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().inner_margin(22.))
                    .show(ctx, |ui| {
                        let max = ui.max_rect().right();
                        c.show(ui, date());
                        assert!(
                            ui.min_rect().right() <= max + 1.,
                            "overflow {} vs {max}, linked={linked}",
                            ui.min_rect().right()
                        );
                    });
            });
        }
    }
}
