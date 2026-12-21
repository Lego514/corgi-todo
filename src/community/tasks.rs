use crate::clock::Clock;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub enum Repeat {
    #[default]
    Once,
    Days([bool; 7]),
}
pub const EVERY: Repeat = Repeat::Days([true; 7]);
pub const WEEK: Repeat = Repeat::Days([true, true, true, true, true, false, false]);

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    pub title: String,
    pub time: String,
    pub repeat: Repeat,
}
impl Entry {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.title.trim().is_empty() {
            return Err(tr!("請輸入任務名稱。", "Enter a task name."));
        }
        if self.title.contains("lcc_") && self.title.split("lcc_").skip(1).any(|s| s.len() >= 30) {
            return Err(tr!(
                "請到 LeetCoach 分頁貼上金鑰。",
                "Paste Coach keys only in the LeetCoach tab."
            ));
        }
        if self.repeat == Repeat::Days([false; 7]) {
            return Err(tr!("至少選一天。", "Choose at least one day."));
        }
        if !self.time.is_empty()
            && (self.time.len() != 5
                || chrono::NaiveTime::parse_from_str(&self.time, "%H:%M").is_err())
        {
            return Err(tr!(
                "時間請用 24 小時制，例如 09:30。",
                "Use 24-hour time, for example 09:30."
            ));
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Task {
    pub entry: Entry,
    pub start: String,
    pub done: BTreeSet<String>,
}
impl Task {
    pub fn active(&self, day: NaiveDate) -> bool {
        let date = day.to_string();
        match self.entry.repeat {
            Repeat::Once => self.start == date,
            Repeat::Days(days) => {
                self.start <= date && days[day.weekday().num_days_from_monday() as usize]
            }
        }
    }
    pub fn toggle(&mut self, day: NaiveDate) {
        let date = day.to_string();
        if self.active(day) && !self.done.remove(&date) {
            self.done.insert(date);
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Data {
    pub tasks: Vec<Task>,
    pub english: bool,
    pub clock: Clock,
}
impl Data {
    pub fn save_entry(
        &mut self,
        index: Option<usize>,
        day: NaiveDate,
        mut entry: Entry,
    ) -> Result<(), &'static str> {
        entry.title = entry.title.trim().to_owned();
        entry.time = entry.time.trim().to_owned();
        entry.validate()?;
        if let Some(i) = index {
            let task = &mut self.tasks[i];
            if entry.repeat == Repeat::Once && task.entry.repeat != Repeat::Once {
                task.start = day.to_string();
            }
            task.entry = entry;
        } else {
            self.tasks.push(Task {
                entry,
                start: day.to_string(),
                done: BTreeSet::new(),
            });
        }
        Ok(())
    }
    pub fn rows(&self, day: NaiveDate, all: bool) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.tasks.len())
            .filter(|&i| all || self.tasks[i].active(day))
            .collect();
        ids.sort_by(|a, b| {
            let time = |i: usize| {
                let t = self.tasks[i].entry.time.as_str();
                if t.is_empty() {
                    "99:99"
                } else {
                    t
                }
            };
            time(*a).cmp(time(*b))
        });
        ids
    }
}
pub struct Store {
    dir: PathBuf,
    _lock: File,
}
impl Store {
    pub fn open(dir: &Path) -> io::Result<(Self, Data)> {
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("session.lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let path = dir.join("tasks-v1.json");
        let mut data: Data = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Data {
                english: true,
                ..Default::default()
            },
            Err(e) => return Err(e),
        };
        data.clock = data.clock.sanitized();
        Ok((
            Self {
                dir: dir.to_owned(),
                _lock: lock,
            },
            data,
        ))
    }
    pub fn save(&self, data: &Data) -> io::Result<()> {
        let temp = self.dir.join("tasks-v1.tmp");
        let mut file = File::create(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(data)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, self.dir.join("tasks-v1.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monday() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
    }
    fn entry(repeat: Repeat, time: &str) -> Entry {
        Entry {
            title: "Review".into(),
            time: time.into(),
            repeat,
        }
    }
    #[test]
    fn schedule_dates_order_and_midnight() {
        let mut d = Data::default();
        let day = monday();
        for e in [
            entry(Repeat::Once, ""),
            entry(WEEK, "13:30"),
            entry(EVERY, "10:00"),
            entry(
                Repeat::Days([false, false, false, false, false, true, false]),
                "09:00",
            ),
        ] {
            d.save_entry(None, day, e).unwrap()
        }
        assert!(d.rows(day.pred_opt().unwrap(), false).is_empty());
        assert_eq!(d.rows(day, false), vec![2, 1, 0]);
        assert_eq!(d.rows(day + chrono::Duration::days(5), false), vec![3, 2]);
        d.tasks[2].toggle(day);
        assert!(d.tasks[2].done.contains(&day.to_string()));
        assert!(!d.tasks[2]
            .done
            .contains(&day.succ_opt().unwrap().to_string()));
        d.tasks[2].toggle(day);
        assert!(d.tasks[2].done.is_empty());
        assert!(entry(WEEK, "25:30").validate().is_err());
        assert!(entry(Repeat::Days([false; 7]), "").validate().is_err());
    }
    #[test]
    fn profiles_restart_edits_and_no_private_discovery() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("unrelated.md"), "private").unwrap();
        let a = tmp.path().join("a");
        let (db, mut d) = Store::open(&a).unwrap();
        assert!(d.tasks.is_empty() && d.english);
        assert!(Store::open(&a).is_err());
        d.save_entry(None, monday(), entry(EVERY, "")).unwrap();
        d.tasks[0].toggle(monday());
        d.save_entry(Some(0), monday(), entry(WEEK, "14:00"))
            .unwrap();
        d.english = false;
        db.save(&d).unwrap();
        drop(db);
        let (db, mut d) = Store::open(&a).unwrap();
        assert!(!d.english && d.tasks[0].done.len() == 1 && d.tasks[0].entry.time == "14:00");
        assert!(Store::open(&tmp.path().join("b"))
            .unwrap()
            .1
            .tasks
            .is_empty());
        d.tasks.remove(0);
        db.save(&d).unwrap();
        drop(db);
        assert!(Store::open(&a).unwrap().1.tasks.is_empty());
        fs::write(a.join("tasks-v1.json"), b"broken").unwrap();
        assert!(Store::open(&a).is_err());
        assert_eq!(fs::read(a.join("tasks-v1.json")).unwrap(), b"broken");
    }
}
