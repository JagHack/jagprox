//! `/divisions`: the "My Top Divisions" list Hypixel removed, as a chest menu. Titles come
//! from the player's wins. The position (#) isn't in Hypixel's API, only in front of the
//! player's name in chat while they show it, so it is read there and kept in their
//! JagProx account.

use chrono::{Local, TimeZone};
use serde_json::Value;

use super::session::Session;
use super::settings_menu::{self, item};
use crate::constants::{DUELS_DIVISIONS, DUELS_TITLE_MODES, DuelsTitle, OVERALL};
use crate::js::to_locale;
use crate::log::log;
use crate::reports;

/// How many titles the menu shows, in the slots from [`FIRST_SLOT`].
const TOP: usize = 5;
const FIRST_SLOT: i16 = 29;
const SUMMARY_SLOT: i16 = 13;

/// Saves the position from the player's own chat line, if it shows one.
pub fn on_chat(s: &Session, clean: &str) {
    let Some(found) = own_position(clean, s.username()) else {
        return;
    };
    let Some(backend) = s.backend() else { return };
    if s.state().division_position.replace(found) == Some(found) {
        return;
    }
    let session = s.clone();
    s.spawn(async move {
        let (mode, position) = found;
        if let Err(e) = backend
            .save_division_position(session.uuid(), mode, position)
            .await
        {
            log(format!(
                "[Divisions] Could not save #{position} for {mode}: {e}"
            ));
            // Try again on the next message.
            session.state().division_position = None;
        }
    });
}

/// `"#2970 Bridge Grandmaster IV [MVP++] Name: hi"` → `("Bridge", 2970)`, for `username` only.
fn own_position(clean: &str, username: &str) -> Option<(&'static str, u32)> {
    let (head, _) = clean.split_once(": ")?;
    let head = head.strip_prefix("[SPECTATOR] ").unwrap_or(head);
    let (position, rest) = head.strip_prefix('#')?.split_once(' ')?;
    let position = position.replace(',', "").parse().ok().filter(|p| *p > 0)?;
    let mut title = rest.strip_suffix(username)?.strip_suffix(' ')?;
    if title.ends_with(']') {
        title = title.rsplit_once(" [")?.0;
    }
    // "<game> <tier> [numeral]"; season titles like "(S10) Sumo Top 1000" have no tier.
    let is_tier = |word: &str| DUELS_DIVISIONS.iter().any(|d| d.name == word);
    let (before, last) = title.rsplit_once(' ').unwrap_or(("", title));
    let game = if is_tier(last) {
        before
    } else {
        let (game, tier) = before.rsplit_once(' ').unwrap_or(("", before));
        if !is_tier(tier) {
            return None;
        }
        game
    };
    let name = if game.is_empty() { OVERALL } else { game };
    let mode = DUELS_TITLE_MODES.iter().find(|m| m.name == name)?;
    Some((mode.name, position))
}

pub async fn open(s: &Session) {
    let saved = async {
        match s.backend() {
            Some(backend) => backend.division_positions(s.uuid()).await.map(Some),
            None => Ok(None),
        }
    };
    let (titles, saved) = tokio::join!(
        reports::duels_titles(s.hypixel(), s.uuid(), s.username()),
        saved
    );
    let titles = match titles {
        Ok(titles) => titles,
        Err(e) => return s.chat(&e.line),
    };
    let saved = saved.unwrap_or_else(|e| {
        s.chat(&format!("§cCould not load your saved positions: {e}"));
        None
    });
    let items = items(&titles, &saved.unwrap_or_default());
    settings_menu::open_page(s, "§5§lMy Top Divisions", items);
}

fn items(titles: &[DuelsTitle], saved: &Value) -> Vec<(i16, Vec<u8>)> {
    let mut summary = Vec::new();
    let mut items = Vec::new();
    for (i, title) in titles.iter().take(TOP).enumerate() {
        let entry = &saved["positions"][title.mode.name];
        let position = entry["position"].as_u64();
        let number = position.map_or("?".into(), |p| to_locale(p as f64));
        let color = &title.division.color[.."§0".len()];
        let line = format!("§a{}. {color}#{number} {}", i + 1, title.full());

        let mut lore = vec![format!("§7Wins: §f{}", to_locale(title.wins))];
        match entry["seen_at"]
            .as_i64()
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        {
            Some(seen) => lore.push(format!("§7# seen: §f{}", seen.format("%Y-%m-%d %H:%M"))),
            None => lore.extend([
                String::new(),
                "§eTo save your #§7, select this title".into(),
                "§7with its # shown and chat once.".into(),
            ]),
        }
        let (id, damage) = title.mode.item;
        items.push((
            FIRST_SLOT + i as i16,
            item(id, damage, &line, &lore, false, None),
        ));
        summary.push(line);
    }
    items.push((
        SUMMARY_SLOT,
        item(340, 0, "§eMy Top Divisions:", &summary, true, None), // book
    ));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_only_the_players_own_position() {
        let me = |line: &str| own_position(line, "Steve");
        assert_eq!(
            me("#2970 Bridge Grandmaster IV [MVP++] Steve: hi: there"),
            Some(("Bridge", 2970))
        );
        assert_eq!(me("#8 UHC Grandmaster III Steve: gg"), Some(("UHC", 8)));
        assert_eq!(
            me("#50 Classic DIVINE [VIP] Steve: gg"),
            Some(("Classic", 50))
        );
        assert_eq!(
            me("[SPECTATOR] #2344 Godlike [MVP++] Steve: gg"),
            Some((OVERALL, 2344))
        );
        assert_eq!(me("#28 DIVINE III Steve: gg"), Some((OVERALL, 28)));
        assert_eq!(
            me("#4,678,810 Bed Wars Rookie Steve: gg"),
            Some(("Bed Wars", 4_678_810))
        );
        for other in [
            "#5 Sumo Godlike [MVP+] Alex: #1 Sumo Godlike Steve: hi",
            "#5 Sumo Godlike NotSteve: hi",
            "#3 (S10) Sumo Top 1000 [MVP+] Steve: hi",
            "#5 [MVP+] Steve: hi",
            "#0 Sumo Godlike Steve: hi",
            "#5 TNT Godlike Steve: hi",
            "[MVP+] Steve: #5 Sumo Godlike",
            "#5 Sumo Godlike Steve",
        ] {
            assert_eq!(me(other), None, "{other}");
        }
    }

    #[test]
    fn menu_shows_the_top_five_with_saved_positions() {
        let titles: Vec<DuelsTitle> = DUELS_TITLE_MODES
            .iter()
            .take(7)
            .filter_map(|m| DuelsTitle::new(m, 60_000.0))
            .collect();
        let saved = json!({ "positions": { "Blitz": { "position": 1234, "seen_at": 1_798_880_000_000_i64 } } });
        let items = items(&titles, &saved);
        assert_eq!(items.len(), TOP + 1);
        let text: Vec<String> = items
            .iter()
            .map(|(slot, bytes)| {
                assert!(
                    (0..settings_menu::SIZE).contains(slot) && *slot != settings_menu::CLOSE_SLOT
                );
                String::from_utf8_lossy(bytes).into_owned()
            })
            .collect();
        assert!(text[0].contains("§a1. §b#? §b§lCELESTIAL"), "{}", text[0]);
        assert!(
            text[2].contains("§a3. §d#1,234 §d§lBlitz DIVINE II"),
            "{}",
            text[2]
        );
        assert!(text[2].contains("# seen") && !text[2].contains("To save"));
        assert!(text[TOP].contains("#1,234"), "the book lists them all");
    }

    #[tokio::test]
    async fn the_page_gives_way_to_the_settings() {
        let (s, _rx) = Session::for_test("Steve");
        settings_menu::open_page(&s, "x", Vec::new());
        assert!(s.state().page.is_some());
        settings_menu::open(&s);
        assert!(s.state().page.is_none());
    }
}
