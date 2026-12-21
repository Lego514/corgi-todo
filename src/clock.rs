//! 柯基鐘：專心 25 或 50 分鐘，結束後自動休息 5 或 10 分鐘。
//! 時間一律由呼叫端傳入（毫秒），這裡不讀系統時鐘，方便測試。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FOCUS_LENGTHS_MIN: [i64; 2] = [25, 50];
const MS_PER_MIN: i64 = 60_000;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Focus,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finished {
    Focus { focus_min: i64, break_min: i64 },
    Break,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Clock {
    pub phase: Phase,
    pub running: bool,
    pub end_at_ms: i64,
    pub remaining_ms: i64,
    pub focus_min: i64,
    pub rounds: BTreeMap<String, u32>,
}

impl Default for Clock {
    fn default() -> Self {
        let focus_min = FOCUS_LENGTHS_MIN[0];
        Self {
            phase: Phase::Idle,
            running: false,
            end_at_ms: 0,
            remaining_ms: focus_min * MS_PER_MIN,
            focus_min,
            rounds: BTreeMap::new(),
        }
    }
}

impl Clock {
    /// 存檔內容不合理（例如手動改壞）就回到預設值。
    pub fn sanitized(self) -> Self {
        if FOCUS_LENGTHS_MIN.contains(&self.focus_min) && self.remaining_ms >= 0 {
            self
        } else {
            Self::default()
        }
    }

    pub fn break_min(&self) -> i64 {
        self.focus_min / 5
    }

    pub fn total_ms(&self) -> i64 {
        let minutes = if self.phase == Phase::Break { self.break_min() } else { self.focus_min };
        minutes * MS_PER_MIN
    }

    pub fn remaining(&self, now_ms: i64) -> i64 {
        if self.running {
            (self.end_at_ms - now_ms).max(0)
        } else {
            self.remaining_ms
        }
    }

    pub fn rounds_today(&self, today: &str) -> u32 {
        self.rounds.get(today).copied().unwrap_or(0)
    }

    /// 主按鈕：開始 → 暫停 → 繼續；休息中按下去是跳過休息。
    pub fn press_main(&mut self, now_ms: i64) {
        match (self.phase, self.running) {
            (Phase::Break, _) => self.reset(),
            (_, true) => {
                self.remaining_ms = self.remaining(now_ms);
                self.running = false;
            }
            (Phase::Idle, false) => self.start(Phase::Focus, self.focus_min * MS_PER_MIN, now_ms),
            (Phase::Focus, false) => self.start(Phase::Focus, self.remaining_ms, now_ms),
        }
    }

    pub fn reset(&mut self) {
        self.phase = Phase::Idle;
        self.running = false;
        self.remaining_ms = self.focus_min * MS_PER_MIN;
    }

    pub fn set_length(&mut self, minutes: i64) {
        if self.phase == Phase::Idle && FOCUS_LENGTHS_MIN.contains(&minutes) {
            self.focus_min = minutes;
            self.remaining_ms = minutes * MS_PER_MIN;
        }
    }

    /// 時間到了就換階段，並回報剛結束的是哪一段。
    pub fn tick(&mut self, now_ms: i64, today: &str) -> Option<Finished> {
        if !self.running || self.remaining(now_ms) > 0 {
            return None;
        }
        match self.phase {
            Phase::Focus => {
                let count = self.rounds_today(today) + 1;
                self.rounds = BTreeMap::from([(today.to_string(), count)]);
                let (focus_min, break_min) = (self.focus_min, self.break_min());
                self.start(Phase::Break, break_min * MS_PER_MIN, now_ms);
                Some(Finished::Focus { focus_min, break_min })
            }
            Phase::Break => {
                self.reset();
                Some(Finished::Break)
            }
            Phase::Idle => None,
        }
    }

    fn start(&mut self, phase: Phase, duration_ms: i64, now_ms: i64) {
        self.phase = phase;
        self.running = true;
        self.remaining_ms = duration_ms;
        self.end_at_ms = now_ms + duration_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: &str = "2026-11-17";

    #[test]
    fn start_pause_resume_keeps_remaining_time() {
        let mut clock = Clock::default();
        clock.press_main(0);
        assert_eq!((clock.phase, clock.running), (Phase::Focus, true));
        clock.press_main(10 * MS_PER_MIN);
        assert!(!clock.running);
        assert_eq!(clock.remaining(99 * MS_PER_MIN), 15 * MS_PER_MIN);
        clock.press_main(100 * MS_PER_MIN);
        assert_eq!(clock.remaining(105 * MS_PER_MIN), 10 * MS_PER_MIN);
    }

    #[test]
    fn finishing_focus_counts_a_round_and_starts_the_break() {
        let mut clock = Clock::default();
        clock.press_main(0);
        assert_eq!(clock.tick(24 * MS_PER_MIN, TODAY), None);
        let finished = clock.tick(25 * MS_PER_MIN, TODAY);
        assert_eq!(finished, Some(Finished::Focus { focus_min: 25, break_min: 5 }));
        assert_eq!((clock.phase, clock.running), (Phase::Break, true));
        assert_eq!(clock.rounds_today(TODAY), 1);
        assert_eq!(clock.tick(30 * MS_PER_MIN, TODAY), Some(Finished::Break));
        assert_eq!(clock.phase, Phase::Idle);
    }

    #[test]
    fn fifty_minute_focus_gets_a_ten_minute_break() {
        let mut clock = Clock::default();
        clock.set_length(50);
        clock.press_main(0);
        clock.tick(50 * MS_PER_MIN, TODAY);
        assert_eq!(clock.total_ms(), 10 * MS_PER_MIN);
    }

    #[test]
    fn length_cannot_change_mid_session_and_break_can_be_skipped() {
        let mut clock = Clock::default();
        clock.press_main(0);
        clock.set_length(50);
        assert_eq!(clock.focus_min, 25);
        clock.tick(25 * MS_PER_MIN, TODAY);
        clock.press_main(26 * MS_PER_MIN);
        assert_eq!((clock.phase, clock.running), (Phase::Idle, false));
    }

    #[test]
    fn rounds_from_an_earlier_day_are_dropped() {
        let mut clock = Clock::default();
        clock.rounds.insert("2026-11-16".to_string(), 4);
        clock.press_main(0);
        clock.tick(25 * MS_PER_MIN, TODAY);
        assert_eq!(clock.rounds, BTreeMap::from([(TODAY.to_string(), 1)]));
    }

    #[test]
    fn sanitized_rejects_a_corrupt_save() {
        let broken = Clock { focus_min: 7, ..Clock::default() };
        assert_eq!(broken.sanitized(), Clock::default());
    }
}
