//! Port of `autoGGHandler.js`: says "gg" (or your message) once when a game-over
//! title appears.

use std::time::Duration;

use mcproto::packets::clientbound::Title;
use serde_json::Value;

use super::{ServerPacket, State};
use crate::formatter::{extract_text, strip_colors};
use crate::log::log;
use crate::proxy::session::Session;

const GAME_OVER_KEYWORDS: &[&str] = &[
    "VICTORY!",
    "YOU WIN!",
    "GAME OVER",
    "GAMEOVER!",
    "DRAW!",
    "1ST PLACE",
    "#1 VICTORY",
    "WINNER",
    "DEFEAT",
];

#[derive(Default)]
pub struct AutoGg {
    sent_this_game: bool,
    /// Server switches so far; auto requeue skips if one happened while it waited.
    switches: u64,
}

impl AutoGg {
    pub fn reset(&mut self) {
        self.sent_this_game = false;
    }
}

/// Once per game, on a game-over title: Auto GG and auto requeue.
pub fn handle(st: &mut State, s: &Session, packet: &ServerPacket) {
    if let ServerPacket::JoinGame(_) | ServerPacket::Respawn(_) = packet {
        st.auto_gg.switches += 1;
        return;
    }
    let ServerPacket::Title(Title::Title(text)) = packet else {
        return;
    };
    if st.auto_gg.sent_this_game {
        return;
    }
    let clean = match serde_json::from_str::<Value>(text) {
        Ok(v) => strip_colors(&extract_text(&v)),
        Err(_) => strip_colors(text),
    };
    let upper = clean.trim().to_uppercase();
    if !GAME_OVER_KEYWORDS.iter().any(|k| upper.contains(k)) {
        return;
    }
    // Win/loss recording is gametrack's job; this only sends the message.
    st.auto_gg.sent_this_game = true;
    let millis = |v: &Value, default: f64| {
        v.get("delay")
            .and_then(Value::as_f64)
            .unwrap_or(default)
            .max(0.0) as u64
    };

    let gg = s.proxy().config().get("auto_gg").unwrap_or_default();
    if gg.get("enabled").and_then(Value::as_bool) == Some(true) {
        let delay = millis(&gg, 1500.0);
        let message = gg
            .get("message")
            .and_then(Value::as_str)
            .filter(|m| !m.is_empty())
            .unwrap_or("gg")
            .to_string();
        let session = s.clone();
        s.spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            session.send_server_chat(&format!("/ac {message}"));
            log(format!("AutoGG (Title) sent: \"{message}\""));
        });
    }

    let requeue = s.proxy().config().get("auto_requeue").unwrap_or_default();
    if requeue.get("enabled").and_then(Value::as_bool) == Some(true)
        && let Some(play) = st.last_play_command.clone()
    {
        let delay = millis(&requeue, 3000.0);
        let switches = st.auto_gg.switches;
        let session = s.clone();
        s.spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            // Already left (Play Again, /l…): don't queue on top of that.
            if session.state().auto_gg.switches != switches {
                return;
            }
            session.chat(&format!("§dAuto requeue §8» §f{play}"));
            session.send_server_chat(&play);
        });
    }
}
