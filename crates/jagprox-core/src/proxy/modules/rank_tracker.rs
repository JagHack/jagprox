//! Prequeue ranks: Hypixel hides the players you're queued against behind an
//! obfuscated (`§k`) name, but sorts them into a scoreboard team named by their rank
//! colour. This announces each one's rank once ("One of your opponents is a
//! §6MVP§c++").
//!
//! Follows Jaglient's player directory (agent/core/src/player_directory.cpp), which
//! was checked live. Unlike the old JS rank tracker:
//! - players are not forgotten when Hypixel removes them from the tab list (it does
//!   that almost immediately: add → team → remove);
//! - there is no wait for a "has joined (x/y)!" line before announcing;
//! - the rank comes from the team name's colour, mapped to a tier label.

use std::time::Duration;

use mcproto::packets::clientbound::PlayerListAction;

use super::{ChatMessage, ServerPacket, State};
use crate::log::log;
use crate::proxy::session::Session;

#[derive(Debug, Clone)]
struct Hidden {
    uuid: Option<u128>,
    /// "§r" + the obfuscated profile name (how teams list the player).
    ign: String,
    /// The scoreboard team name; its colour is the rank tier.
    rank: String,
    announced: bool,
}

#[derive(Default)]
pub struct RankTracker {
    players: Vec<Hidden>,
    /// One auto-dodge per prequeue; cleared when the prequeue resets.
    dodged: bool,
}

impl RankTracker {
    pub fn reset(&mut self) {
        self.players.clear();
        self.dodged = false;
    }

    fn by_ign(&mut self, ign: &str) -> Option<&mut Hidden> {
        self.players.iter_mut().find(|p| p.ign == ign)
    }

    fn by_uuid(&mut self, uuid: u128) -> Option<&mut Hidden> {
        self.players.iter_mut().find(|p| p.uuid == Some(uuid))
    }
}

/// The first colour code (0-9, a-f) in `text`, skipping format codes like `§k`.
fn first_colour(text: &str) -> Option<char> {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            let code = chars.next()?.to_ascii_lowercase();
            if code.is_ascii_hexdigit() {
                return Some(code);
            }
        }
    }
    None
}

/// The rank label for a team name's colour, or `None` if it isn't a rank colour.
/// The colour can't tell VIP from VIP+ or MVP from MVP+, so those say both. Hypixel
/// sorts nicked opponents into a team literally named `nick`.
pub fn rank_label(team: &str) -> Option<&'static str> {
    if team == "nick" {
        return Some("§cNicked");
    }
    Some(match first_colour(team)? {
        '7' | '8' => "§7Non",
        'a' => "§aVIP/VIP§6+",
        'b' => "§bMVP/MVP§c+",
        '6' => "§6MVP§c++",
        'c' => "§cYT",
        _ => return None,
    })
}

/// The auto-dodge config key for a prequeue team (`non`/`vip`/`mvp`/`mvppp`/`yt`/`nick`),
/// matching Lilith's rank buckets, or `None` for a colour that isn't one.
fn dodge_key(team: &str) -> Option<&'static str> {
    if team == "nick" {
        return Some("nick");
    }
    Some(match first_colour(team)? {
        '7' | '8' => "non",
        'a' => "vip",
        'b' => "mvp",
        '6' => "mvppp",
        'c' => "yt",
        _ => return None,
    })
}

/// Lilith's Duels rank/nick auto-dodge, ported: if a resolved prequeue opponent has a
/// blacklisted network rank, or is nicked, leave to the lobby (and optionally re-queue).
/// Reads the rank from the scoreboard team colour, so there is no stats fetch.
///
/// Config: `auto_dodge: { ranks: [mvppp, yt, …], nicks: true, requeue: true }`.
fn check_dodge(ranks: &mut RankTracker, last_play: &Option<String>, s: &Session) {
    if ranks.dodged {
        return;
    }
    let cfg = s.proxy().config().get("auto_dodge").unwrap_or_default();
    let dodge_ranks: Vec<String> = cfg
        .get("ranks")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let dodge_nicks = cfg.get("nicks").and_then(|v| v.as_bool()).unwrap_or(false);
    if dodge_ranks.is_empty() && !dodge_nicks {
        return;
    }

    // Only act on a confirmed opponent: seen in the tab (uuid) and given a rank team.
    let reason = ranks.players.iter().find_map(|p| {
        if p.uuid.is_none() || p.rank.is_empty() {
            return None;
        }
        let key = dodge_key(&p.rank)?;
        let matched = if key == "nick" {
            dodge_nicks
        } else {
            dodge_ranks.iter().any(|r| r == key)
        };
        matched.then(|| rank_label(&p.rank).unwrap_or("§c?"))
    });
    let Some(reason) = reason else {
        return;
    };

    ranks.dodged = true;
    let requeue = cfg
        .get("requeue")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    do_dodge(s, reason, requeue, last_play.clone());
}

/// Leave the current prequeue the way Lilith does — `/limbo` then `/lobby`, which drops
/// a Duels prequeue cleanly where a bare `/play` would not — then optionally `/play` the
/// last game from the lobby.
fn do_dodge(s: &Session, reason: &str, requeue: bool, play: Option<String>) {
    log(format!(
        "Auto-dodging opponent: {}",
        crate::formatter::strip_colors(reason)
    ));
    s.chat(&format!(
        "§c§lDodging §r§7an opponent §8(§r{reason}§8) §7- leaving…"
    ));
    s.send_server_chat("/limbo");
    s.send_server_chat("/lobby");
    if !requeue {
        return;
    }
    let Some(play) = play else {
        s.chat("§7(no last game to re-queue)");
        return;
    };
    let session = s.clone();
    s.spawn(async move {
        // shortcut: fixed wait to reach the lobby before re-queuing; Lilith waits for the
        // lobby event instead. Make it event-driven if this ever fires too early.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        session.chat(&format!("§dRe-queuing §8» §f{play}"));
        session.send_server_chat(&play);
    });
}

/// A nicked player's "X has joined (n/m)!" line carries the name in an obfuscated
/// (§k) component; real players' names are plain. This is the only nick signal in
/// Bed Wars Duels, which has no rank-coloured prequeue teams to read.
fn is_nick_join(chat: &ChatMessage) -> bool {
    chat.clean
        .as_deref()
        .is_some_and(|c| c.contains(" has joined ("))
        && has_obfuscated_name(chat.json.as_ref())
}

/// True if any component carries non-empty obfuscated (§k) text — the nick marker.
fn has_obfuscated_name(json: Option<&serde_json::Value>) -> bool {
    json.and_then(|j| j.get("extra"))
        .and_then(|e| e.as_array())
        .is_some_and(|extra| {
            extra.iter().any(|c| {
                c.get("obfuscated").and_then(|o| o.as_bool()) == Some(true)
                    && c.get("text")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| !t.is_empty())
            })
        })
}

/// A nick joined the prequeue: dodge if nick-dodging is on, once per prequeue.
fn check_nick_join(ranks: &mut RankTracker, last_play: &Option<String>, s: &Session) {
    if ranks.dodged {
        return;
    }
    let cfg = s.proxy().config().get("auto_dodge").unwrap_or_default();
    if !cfg.get("nicks").and_then(|v| v.as_bool()).unwrap_or(false) {
        return;
    }
    ranks.dodged = true;
    let requeue = cfg
        .get("requeue")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    do_dodge(s, "§cNicked", requeue, last_play.clone());
}

fn announce_pending(ranks: &mut RankTracker, s: &Session) {
    // Off: keep tracking, so turning it back on mid-prequeue announces everyone.
    if !s.proxy().config().flag("rank_tracker", true) {
        return;
    }
    for p in &mut ranks.players {
        if p.announced || p.uuid.is_none() || p.rank.is_empty() {
            continue;
        }
        let Some(label) = rank_label(&p.rank) else {
            continue;
        };
        p.announced = true;
        log(format!(
            "Prequeue rank: {} is {}",
            p.ign,
            crate::formatter::strip_colors(label)
        ));
        s.chat(&format!("§eOne of your opponents is a {label}"));
    }
}

pub fn handle(st: &mut State, s: &Session, packet: &ServerPacket) {
    // Cloned before borrowing ranks, so check_dodge can read it (state is already locked).
    let last_play = st.last_play_command.clone();
    let ranks = &mut st.ranks;
    match packet {
        // A server switch: its hidden players and teams arrive after this packet.
        ServerPacket::JoinGame(_) | ServerPacket::Respawn(_) => ranks.reset(),
        ServerPacket::PlayerList(list) => {
            // Removals are ignored on purpose: Hypixel drops hidden opponents from the
            // tab list right away, but they're still in the game.
            let PlayerListAction::Add(players) = &list.action else {
                return;
            };
            for p in players.iter().filter(|p| p.name.starts_with("§k")) {
                let ign = format!("§r{}", p.name);
                if let Some(existing) = ranks.by_ign(&ign) {
                    existing.uuid = Some(p.uuid);
                } else if let Some(existing) = ranks.by_uuid(p.uuid) {
                    existing.ign = ign;
                } else {
                    ranks.players.push(Hidden {
                        uuid: Some(p.uuid),
                        ign,
                        rank: String::new(),
                        announced: false,
                    });
                }
            }
            announce_pending(ranks, s);
            check_dodge(ranks, &last_play, s);
        }
        ServerPacket::Teams(teams) => {
            let Some(members) = teams.players.as_ref().filter(|p| !p.is_empty()) else {
                return;
            };
            // Rank teams are named by a colour code; nicked opponents go in a team
            // literally named "nick".
            if !teams.team.starts_with('§') && teams.team != "nick" {
                return;
            }
            for ign in members.iter().filter(|i| i.starts_with("§r§k")) {
                match ranks.by_ign(ign) {
                    Some(p) => p.rank = teams.team.clone(),
                    None => ranks.players.push(Hidden {
                        uuid: None,
                        ign: ign.clone(),
                        rank: teams.team.clone(),
                        announced: false,
                    }),
                }
            }
            announce_pending(ranks, s);
            check_dodge(ranks, &last_play, s);
        }
        // Nick dodge via the obfuscated join line — the only nick signal in Bed Wars
        // Duels and Bed Rush, which carry no rank-coloured prequeue teams.
        ServerPacket::Chat(chat) if is_nick_join(chat) => {
            check_nick_join(ranks, &last_play, s);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_labels_from_team_colours() {
        assert_eq!(rank_label("§6[MVP§c++§6]"), Some("§6MVP§c++"));
        assert_eq!(rank_label("§b"), Some("§bMVP/MVP§c+"));
        assert_eq!(
            rank_label("§l§aVIP"),
            Some("§aVIP/VIP§6+"),
            "format codes are skipped"
        );
        assert_eq!(rank_label("§7"), Some("§7Non"));
        assert_eq!(rank_label("§8zzz"), Some("§7Non"));
        assert_eq!(rank_label("§9blue"), None);
        assert_eq!(rank_label("plain"), None);
    }

    #[test]
    fn obfuscated_join_is_a_nick() {
        // Captured from Hypixel: a real player's name run is plain, a nick's is §k.
        let real = serde_json::json!({"extra":[
            {"color":"yellow","text":""},
            {"color":"gray","text":"Dorthko"},
            {"color":"yellow","text":" has joined ("},
            {"color":"aqua","text":"1"},{"color":"yellow","text":")!"}]});
        let nick = serde_json::json!({"extra":[
            {"obfuscated":true,"color":"gray","text":""},
            {"obfuscated":true,"text":"slGP6AkqXiws"},
            {"color":"yellow","text":" has joined ("},
            {"color":"aqua","text":"2"},{"color":"yellow","text":")!"}]});
        assert!(!has_obfuscated_name(Some(&real)));
        assert!(has_obfuscated_name(Some(&nick)));
    }

    #[test]
    fn dodge_keys_cover_ranks_and_nick() {
        assert_eq!(dodge_key("§6[MVP§c++§6]"), Some("mvppp"));
        assert_eq!(dodge_key("§b"), Some("mvp"));
        assert_eq!(dodge_key("§l§aVIP"), Some("vip"));
        assert_eq!(dodge_key("§7"), Some("non"));
        assert_eq!(dodge_key("§c"), Some("yt"));
        assert_eq!(dodge_key("nick"), Some("nick"));
        assert_eq!(rank_label("nick"), Some("§cNicked"));
        assert_eq!(dodge_key("§9"), None);
        // Every dodge key a team resolves to must also have a label for the chat line.
        for team in ["§7", "§a", "§b", "§6", "§c", "nick"] {
            assert!(dodge_key(team).is_some() && rank_label(team).is_some());
        }
    }
}
