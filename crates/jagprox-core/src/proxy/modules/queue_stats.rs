//! Port of `queueStatsHandler.js`: works out the current game from the sidebar title,
//! and at game start sends `/wtfmap` and (after the teleport) `/who`, then stat-checks
//! everyone in the game. Duels opponents are checked from the "Opponent:" line.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

use super::{ServerPacket, State};
use crate::chat_parsers::{parse_online_line, parse_team_line};
use crate::constants::{GAME_MODES, GAME_START_MESSAGES, game_mode};
use crate::formatter::strip_colors;
use crate::log::{debug, log};
use crate::proxy::lookups;
use crate::proxy::session::Session;

const GAME_OVER_KEYWORDS: &[&str] = &[
    "VICTORY!",
    "GAME END",
    "You died!",
    "You have been eliminated!",
    "You won!",
    "Draw!",
];
const WHO_CAPTURE_TIMEOUT: Duration = Duration::from_secs(5);

/// Sidebar title → game key. When several keys share a display name the last one
/// wins ("BED WARS" → "bw", "SKYWARS" → "sw"); gametrack modes depend on these keys.
fn title_to_key() -> &'static HashMap<String, &'static str> {
    static MAP: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        GAME_MODES
            .iter()
            .map(|(key, info)| (info.display_name.to_uppercase(), *key))
            .collect()
    })
}

#[derive(Default)]
pub struct QueueStats {
    pub current_game_key: Option<String>,
    pub has_triggered: bool,
    pub awaiting_teleport: bool,
    pub current_map: Option<String>,
    /// Players collected from `/who` while capturing, with a capture id.
    who: Option<(u64, Vec<String>)>,
    next_capture: u64,
    /// Some while in a Bed Wars pre-game lobby: names already auto-checked there.
    pregame: Option<HashSet<String>>,
}

impl QueueStats {
    /// Game over: allow the next game to trigger again.
    pub fn reset_trigger(&mut self) {
        if self.has_triggered {
            log("Game over detected. Re-arming queue stats trigger for the next game.");
            self.has_triggered = false;
            self.awaiting_teleport = false;
            self.current_map = None;
        }
    }

    fn start_who_capture(&mut self) -> u64 {
        self.next_capture += 1;
        self.who = Some((self.next_capture, Vec::new()));
        self.next_capture
    }

    fn capturing(&self) -> bool {
        self.who.is_some()
    }
}

/// Fire the one-time `/who` for Bed Wars / SkyWars once we're confirmed in the game.
/// Triggered by the post-banner teleport, or by the `/wtfmap` map line — whichever
/// comes first: Bed Wars Duels sends the teleport *before* the start banner, so the
/// Position packet alone misses it, but the map line always arrives after `/wtfmap`.
fn trigger_who(st: &mut State, s: &Session) {
    if !st.queue.awaiting_teleport {
        return;
    }
    st.queue.awaiting_teleport = false;
    // The start banner only fires for Bed Wars/SkyWars games (including their Duels
    // variants), which always want /who. Plain Duels send no banner and never arm
    // this, so they never reach here — they stat-check off the "Opponent:" line.
    log("In game confirmed. Executing /who after a short safety delay.");
    let session = s.clone();
    s.spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let id = session.state().queue.start_who_capture();
        session.send_server_chat("/who");
        tokio::time::sleep(WHO_CAPTURE_TIMEOUT).await;
        // If Hypixel never answers, stop capturing instead of swallowing chat.
        let players = {
            let mut st = session.state();
            match &st.queue.who {
                Some((capture, _)) if *capture == id => st.queue.who.take().map(|(_, p)| p),
                _ => None,
            }
        };
        if let Some(players) = players {
            let key = session.state().queue.current_game_key.clone();
            finish_who(&session, players, key);
        }
    });
}

/// queue_stats can be keyed by any alias of the game ("skywars" or "sw").
fn is_enabled_for(s: &Session, key: &str) -> bool {
    let Some(info) = game_mode(key) else {
        return false;
    };
    let settings = s.proxy().config().get("queue_stats").unwrap_or_default();
    GAME_MODES.iter().any(|(alias, other)| {
        other.display_name == info.display_name && crate::js::truthy(settings.get(*alias))
    })
}

/// The game changed: new gametrack session, and per-game state starts over.
fn reset_for_new_game(st: &mut State, s: &Session, key: &str) {
    log(format!("Game context set to: \"{key}\"."));
    st.queue.current_game_key = Some(key.to_string());
    st.queue.has_triggered = false;
    // Keep an armed /who across this key change: Bed Wars Duels fires the start
    // banner while still keyed "duels", then the "BED WARS" board changes the key
    // here. Disarming would lose the /who and skip the opponent stat-check.
    st.queue.current_map = None;
    // JS `proxy.onGameChanged`. Team/tab state is cleared on the server-switch respawn.
    super::gametrack::on_game_changed(st, s, key);
    st.queue.reset_trigger();
    st.alerter.reset();
    st.auto_gg.reset();
}

pub fn handle(st: &mut State, s: &Session, packet: &mut ServerPacket) -> bool {
    match packet {
        ServerPacket::Kick(_) => {
            crate::proxy::replay::stop(s);
            st.queue.current_game_key = None;
            st.queue.has_triggered = false;
            st.queue.awaiting_teleport = false;
            st.queue.who = None;
            st.queue.pregame = None;
        }
        // A server switch: the map belongs to the server just left, and the
        // recorded game is over.
        ServerPacket::JoinGame(_) | ServerPacket::Respawn(_) => {
            crate::proxy::replay::stop(s);
            st.queue.current_map = None;
            st.queue.pregame = None;
        }
        ServerPacket::Position(_) if st.queue.awaiting_teleport => trigger_who(st, s),
        ServerPacket::Objective(objective) if objective.mode == 0 => {
            if let Some((display, _)) = &objective.display {
                let title = strip_colors(display).trim().to_uppercase();
                if let Some(key) = title_to_key().get(&title).copied() {
                    if st.queue.current_game_key.as_deref() != Some(key) {
                        reset_for_new_game(st, s, key);
                    }
                    st.queue.has_triggered = false;
                    // Lobby and game share a title ("BED WARS"), so the key alone can't re-arm.
                    st.auto_gg.reset();
                }
            }
        }
        ServerPacket::Chat(chat) => {
            if let Some(clean) = chat.clean.clone() {
                handle_chat(st, s, &clean);
            }
        }
        _ => {}
    }
    false
}

/// The end of the first `needle` that starts a line (only whitespace before it), so
/// player chat ("Bob: Opponent: X") can't pass for Hypixel's own lines.
fn after_line_start(clean: &str, needle: &str) -> Option<usize> {
    clean
        .match_indices(needle)
        .map(|(i, _)| i)
        .find(|&i| {
            clean[..i]
                .rsplit(['\n', '\r'])
                .next()
                .unwrap_or("")
                .trim()
                .is_empty()
        })
        .map(|i| i + needle.len())
}

/// JS `/You are currently playing on (?:map: )?(.+)/`.
pub(crate) fn map_name(clean: &str) -> Option<String> {
    let start = after_line_start(clean, "You are currently playing on ")?;
    let rest = &clean[start..];
    let rest = rest
        .strip_prefix("map: ")
        .filter(|r| !r.is_empty() && !r.starts_with('\n'))
        .unwrap_or(rest);
    let line = rest.split(['\n', '\r']).next().unwrap_or("");
    (!line.is_empty()).then(|| line.trim().to_string())
}

/// The opponent's name from a Duels "Opponent: …" line. Hypixel prefixes it with the
/// opponent's rank ("Opponent: [MVP+] Name"), and in Bed Wars Duels can append a count
/// ("[MVP++] Name (2)"); keep just the username, or the Mojang lookup fails.
fn opponent(clean: &str) -> Option<String> {
    let start = after_line_start(clean, "Opponent: ")?;
    let line = clean[start..].split(['\n', '\r']).next().unwrap_or("");
    let name = crate::reports::clean_rank_prefix(line.trim());
    let name = name.split_whitespace().next().unwrap_or("");
    (!name.is_empty()).then(|| name.to_string())
}

fn handle_chat(st: &mut State, s: &Session, clean: &str) {
    if GAME_OVER_KEYWORDS.iter().any(|k| clean.contains(k)) {
        st.queue.reset_trigger();
    }

    if let Some(map) = map_name(clean) {
        log(format!("Captured map name: \"{map}\""));
        st.queue.current_map = Some(map);
        // The /wtfmap reply confirms we're in the game: fire /who if the teleport
        // packet didn't already (Bed Wars Duels sends it before the start banner).
        trigger_who(st, s);
        return;
    }

    if let Some(name) = opponent(clean) {
        start_recording(st, s);
        let game = st.queue.current_game_key.clone();
        debug(format!(
            "Opponent line: \"{clean}\" -> \"{name}\" (game \"{game:?}\")"
        ));
        if !name.is_empty() && name != s.username() {
            log(format!("Auto-checking Duels stats for {name}..."));
            let session = s.clone();
            s.spawn(async move {
                lookups::statcheck(&session, game.as_deref().unwrap_or(""), &name).await;
            });
        }
    }

    if let Some(players) = parse_online_line(clean) {
        if let Some((_, captured)) = &mut st.queue.who {
            captured.extend(players);
            let players = st.queue.who.take().map(|(_, p)| p).unwrap_or_default();
            finish_who(s, players, st.queue.current_game_key.clone());
        } else if st.queue.current_game_key.as_deref() == Some("bw") && !players.is_empty() {
            log(format!(
                "ONLINE: update received, refreshing tab display for {} players.",
                players.len()
            ));
            let session = s.clone();
            s.spawn(async move {
                super::tab_manager::update_player_tags(&session, players, "bw").await
            });
        }
        return;
    }

    if st.queue.capturing() {
        if let Some(players) = parse_team_line(clean) {
            if let Some((_, captured)) = &mut st.queue.who {
                captured.extend(players);
            }
            return;
        }
        if clean.is_empty() && st.queue.who.as_ref().is_some_and(|(_, p)| !p.is_empty()) {
            let players = st.queue.who.take().map(|(_, p)| p).unwrap_or_default();
            finish_who(s, players, st.queue.current_game_key.clone());
            return;
        }
    }

    pregame_chat(st, s, clean);

    // Only Hypixel's own line: player chat ("Bob: Protect your bed…") starts with a name.
    if GAME_START_MESSAGES
        .iter()
        .any(|m| after_line_start(clean, m).is_some())
    {
        start_recording(st, s);
    }

    if !st.queue.has_triggered
        && let Some(key) = st.queue.current_game_key.clone()
        && GAME_START_MESSAGES.iter().any(|m| clean.contains(m))
        && is_enabled_for(s, &key)
    {
        st.queue.has_triggered = true;
        st.queue.awaiting_teleport = true;
        st.queue.pregame = None;
        log(format!(
            "Game start message detected for '{key}'. Awaiting teleport to execute /who."
        ));
        let session = s.clone();
        s.spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            session.send_server_chat("/wtfmap");
            log("Game start detected. Sending /wtfmap to capture map name.");
        });
    }
}

/// The game just started: record it, if Record Games is on.
fn start_recording(st: &State, s: &Session) {
    let Some(key) = st.queue.current_game_key.as_deref() else {
        return;
    };
    let game = game_mode(key).map_or(key, |g| g.display_name);
    let mode = st
        .last_play_command
        .as_deref()
        .and_then(|c| c.strip_prefix("/play "))
        .unwrap_or(key);
    crate::proxy::replay::start(s, game, mode);
}

/// Bed Wars pre-game lobby: the first time someone chats, show their `/sc bw`.
fn pregame_chat(st: &mut State, s: &Session, clean: &str) {
    if st.queue.current_game_key.as_deref() != Some("bw") || st.queue.has_triggered {
        return;
    }
    // "X has joined (n/m)!" only appears in a pre-game lobby, never the main lobby.
    if chat_sender(clean).is_none() && clean.contains(" has joined (") && clean.ends_with(")!") {
        st.queue.pregame.get_or_insert_with(HashSet::new);
        return;
    }
    let Some(checked) = &mut st.queue.pregame else {
        return;
    };
    let Some(name) = chat_sender(clean) else {
        return;
    };
    if name.eq_ignore_ascii_case(s.username())
        || !is_enabled_for(s, "bw")
        || !checked.insert(name.to_lowercase())
    {
        return;
    }
    log(format!(
        "Pre-game chat from {name}, auto-checking Bed Wars stats."
    ));
    let session = s.clone();
    s.spawn(async move {
        if let Some(sc) = lookups::statcheck(&session, "bw", &name).await {
            auto_dodge(&session, &name, &sc.data.player);
        }
    });
}

/// Auto-dodge: requeue out of a Bed Wars prequeue with a player over your limits
/// (`auto_dodge: { enabled, fkdr, stars }`, 0 = no limit).
fn auto_dodge(s: &Session, name: &str, player: &serde_json::Value) {
    let config = s.proxy().config().get("auto_dodge").unwrap_or_default();
    if config.get("enabled").and_then(|v| v.as_bool()) != Some(true) {
        return;
    }
    let limit = |key: &str| {
        config
            .get(key)
            .and_then(|v| v.as_f64())
            .filter(|v| *v > 0.0)
    };
    let Some(game) = game_mode("bw") else { return };
    let stats = crate::stat_format::get_mode_stats(Some(player), game);
    let fkdr = crate::stat_format::ratio(stats.final_kills, stats.final_deaths);
    let stars = stats.level.unwrap_or(0.0);
    let reason = if limit("fkdr").is_some_and(|max| fkdr >= max) {
        format!("{} FKDR", crate::js::to_fixed(fkdr, 2))
    } else if limit("stars").is_some_and(|max| stars >= max) {
        format!("{stars}✫")
    } else {
        return;
    };
    let play = {
        let mut st = s.state();
        // Still in that prequeue, and only one dodge per prequeue.
        if st.queue.has_triggered || st.queue.pregame.take().is_none() {
            return;
        }
        st.last_play_command.clone()
    };
    match play {
        Some(play) => {
            s.chat(&format!(
                "§c§lDodging §r§f{name} §8(§c{reason}§8) §7- requeuing…"
            ));
            s.send_server_chat(&play);
        }
        None => s.chat(&format!(
            "§c{name} is over your dodge limit ({reason}), but there's no game to requeue."
        )),
    }
}

/// `"[MVP+] Name: hi"` / `"Name: hi"` → `"Name"`, for a single-line player chat message.
pub(super) fn chat_sender(clean: &str) -> Option<String> {
    if clean.contains(['\n', '\r']) {
        return None;
    }
    let (head, _) = clean.split_once(": ")?;
    // Any number of leading tags: "[1✫] [MVP+] Name".
    let mut name = head;
    while let Some(rest) = name.strip_prefix('[') {
        name = rest.split_once("] ")?.1;
    }
    let valid = (1..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then(|| name.to_string())
}

/// Called with the state locked, so it must not lock it again.
fn finish_who(s: &Session, players: Vec<String>, key: Option<String>) {
    log(format!("Captured {} players from /who.", players.len()));
    if players.is_empty() {
        return;
    }
    let session = s.clone();
    s.spawn(async move { lookups::queue_bulk(&session, players, key).await });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_map_to_the_last_alias() {
        assert_eq!(title_to_key().get("BED WARS"), Some(&"bw"));
        assert_eq!(title_to_key().get("SKYWARS"), Some(&"sw"));
        assert_eq!(title_to_key().get("DUELS"), Some(&"duels"));
    }

    #[test]
    fn map_and_opponent_lines() {
        assert_eq!(
            map_name("You are currently playing on Lighthouse").as_deref(),
            Some("Lighthouse")
        );
        assert_eq!(
            map_name("You are currently playing on map: Aquarium ").as_deref(),
            Some("Aquarium")
        );
        assert_eq!(map_name("nothing here"), None);
        // The rank prefix is stripped so the name reaches Mojang; Bed Wars Duels can
        // also append a "(2)" that must be dropped.
        assert_eq!(opponent("Opponent: [MVP+] Notch").as_deref(), Some("Notch"));
        assert_eq!(
            opponent("Opponent: Ryosan0306").as_deref(),
            Some("Ryosan0306")
        );
        assert_eq!(
            opponent("Opponent: [MVP++] Velkri (2)").as_deref(),
            Some("Velkri")
        );
        assert_eq!(opponent("Opponent: [VIP] uuhc").as_deref(), Some("uuhc"));
        assert_eq!(opponent("Opponent: "), None);
    }

    #[test]
    fn pregame_chat_senders() {
        assert_eq!(chat_sender("[MVP+] Notch: gl").as_deref(), Some("Notch"));
        assert_eq!(chat_sender("jeb_: hi: there").as_deref(), Some("jeb_"));
        assert_eq!(chat_sender("[12✫] [VIP+] Bob: gl").as_deref(), Some("Bob"));
        assert_eq!(chat_sender("Party > [VIP] Bob: hi"), None);
        assert_eq!(chat_sender("From [VIP] Bob: hi"), None);
        assert_eq!(chat_sender("Bob has joined (3/8)!"), None);
        assert_eq!(chat_sender("[VIP] Bob: a\nEve: b"), None);
    }

    #[test]
    fn only_hypixels_own_lines_match() {
        let banner = "▬▬▬▬▬▬▬▬▬▬▬▬\n                 Bed Wars Duel\n\n         Opponent: [MVP+] Notch\n▬▬▬▬▬▬▬▬▬▬▬▬";
        assert_eq!(opponent(banner).as_deref(), Some("Notch"));
        assert_eq!(opponent("[VIP] Bob: Opponent: Technoblade"), None);
        assert_eq!(
            map_name("Bob: You are currently playing on §kLOL"),
            None,
            "player chat must not set the map"
        );
    }
}
