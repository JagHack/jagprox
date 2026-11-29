//! `/daily`, `/weekly`, `/monthly`: Hypixel only reports lifetime totals, so your own
//! stats are saved the first time they are seen in each day/week/month, and the
//! report is the difference between now and that snapshot.

use std::sync::Mutex;

use chrono::{Datelike, Local, NaiveDate};
use serde_json::{Map, Value, json};

use crate::stat_format::ModeStats;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window {
    Daily,
    Weekly,
    Monthly,
}

const WINDOWS: [Window; 3] = [Window::Daily, Window::Weekly, Window::Monthly];

impl Window {
    fn key(self) -> &'static str {
        match self {
            Window::Daily => "daily",
            Window::Weekly => "weekly",
            Window::Monthly => "monthly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Window::Daily => "Today",
            Window::Weekly => "This Week",
            Window::Monthly => "This Month",
        }
    }

    /// Which day/week (Monday-based)/month `date` falls in, in local time.
    fn id(self, date: NaiveDate) -> String {
        match self {
            Window::Daily => date.format("%Y-%m-%d").to_string(),
            Window::Weekly => {
                let w = date.iso_week();
                format!("{}-W{:02}", w.year(), w.week())
            }
            Window::Monthly => date.format("%Y-%m").to_string(),
        }
    }
}

/// Load/modify/save of the one file, serialised (login and a command can overlap).
static FILE_LOCK: Mutex<()> = Mutex::new(());

fn path() -> Result<std::path::PathBuf, String> {
    Ok(crate::account::data_dir()?.join("stat_snapshots.json"))
}

/// Starts every window that has no snapshot for its current period from `player`,
/// and returns the snapshot `window` started from (`None` if it starts right now).
pub fn baseline(uuid: &str, player: &Value, window: Window) -> Option<Value> {
    let _lock = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(path) = path() else { return None };
    let mut all: Map<String, Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let (result, changed) = update(&mut all, uuid, player, window, Local::now().date_naive());
    if changed {
        let text = serde_json::to_string(&all).unwrap_or_default();
        if let Err(e) = crate::file_util::write_file_atomic(&path, &text) {
            crate::log::log(format!("[Stats] Could not save stat snapshot: {e}"));
        }
    }
    result
}

/// The file-free part of [`baseline`]; also reports whether `all` changed.
fn update(
    all: &mut Map<String, Value>,
    uuid: &str,
    player: &Value,
    window: Window,
    today: NaiveDate,
) -> (Option<Value>, bool) {
    let mine = all.entry(uuid).or_insert_with(|| json!({})).as_object_mut();
    let Some(mine) = mine else {
        return (None, false);
    };
    let mut result = None;
    let mut changed = false;
    for w in WINDOWS {
        let id = w.id(today);
        let current = mine
            .get(w.key())
            .filter(|snap| snap.get("id").and_then(Value::as_str) == Some(id.as_str()));
        match current {
            Some(snap) if w == window => result = Some(snap.clone()),
            Some(_) => {}
            None => {
                // Only what get_mode_stats reads: the full player object is much larger.
                let snap = json!({
                    "id": id,
                    "stats": player.get("stats").cloned().unwrap_or(Value::Null),
                    "achievements": player.get("achievements").cloned().unwrap_or(Value::Null),
                });
                mine.insert(w.key().into(), snap);
                changed = true;
            }
        }
    }
    (result, changed)
}

/// What changed between `then` and `now`. Winstreaks are current values; `level`
/// becomes the levels gained.
pub fn since(now: &ModeStats, then: &ModeStats) -> ModeStats {
    let d = |a: f64, b: f64| (a - b).max(0.0);
    ModeStats {
        has_stats: now.has_stats,
        wins: d(now.wins, then.wins),
        losses: d(now.losses, then.losses),
        kills: d(now.kills, then.kills),
        deaths: d(now.deaths, then.deaths),
        final_kills: d(now.final_kills, then.final_kills),
        final_deaths: d(now.final_deaths, then.final_deaths),
        beds_broken: d(now.beds_broken, then.beds_broken),
        beds_lost: d(now.beds_lost, then.beds_lost),
        games: d(now.games, then.games),
        score: d(now.score, then.score),
        assists: d(now.assists, then.assists),
        winstreak: now.winstreak,
        best_winstreak: now.best_winstreak,
        level: now.level.zip(then.level).map(|(a, b)| d(a, b)),
        level_text: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(wins: u32) -> Value {
        json!({ "stats": { "Bedwars": { "wins_bedwars": wins } } })
    }

    #[test]
    fn windows_start_once_per_period_and_roll_over() {
        let mut all = Map::new();
        let day1 = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(); // a Sunday
        let (first, changed) = update(&mut all, "u", &player(10), Window::Daily, day1);
        assert!(first.is_none() && changed, "first sight starts the window");

        let (again, changed) = update(&mut all, "u", &player(15), Window::Daily, day1);
        assert!(!changed);
        assert_eq!(again.unwrap()["stats"]["Bedwars"]["wins_bedwars"], 10);

        // Monday: a new day and a new ISO week, same month.
        let day2 = day1.succ_opt().unwrap();
        let (daily, _) = update(&mut all, "u", &player(20), Window::Daily, day2);
        assert!(daily.is_none(), "new day starts over");
        let (monthly, changed) = update(&mut all, "u", &player(25), Window::Monthly, day2);
        assert!(!changed);
        assert_eq!(monthly.unwrap()["stats"]["Bedwars"]["wins_bedwars"], 10);
        let (weekly, _) = update(&mut all, "u", &player(25), Window::Weekly, day2);
        assert_eq!(weekly.unwrap()["stats"]["Bedwars"]["wins_bedwars"], 20);
    }

    #[test]
    fn since_subtracts_counts_and_keeps_streaks() {
        let now = ModeStats {
            wins: 12.0,
            final_kills: 40.0,
            winstreak: 3.0,
            level: Some(101.0),
            ..ModeStats::default()
        };
        let then = ModeStats {
            wins: 10.0,
            final_kills: 30.0,
            winstreak: 9.0,
            level: Some(100.0),
            ..ModeStats::default()
        };
        let d = since(&now, &then);
        assert_eq!((d.wins, d.final_kills, d.winstreak), (2.0, 10.0, 3.0));
        assert_eq!(d.level, Some(1.0));
    }
}
