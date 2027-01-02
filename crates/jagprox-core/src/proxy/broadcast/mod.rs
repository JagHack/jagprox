//! Live game broadcasting: let a friend spectate your Hypixel game through your
//! proxy, with Hypixel only ever seeing you.
//!
//! The proxy tracks your whole world as Hypixel sends it ([`state::GameState`]).
//! A spectator's proxy finds yours through the JagProx rendezvous server
//! ([`compass`]), is relayed a connection to it, is given a snapshot of the world
//! and then the live stream ([`host`]), and swaps its Minecraft client over from
//! Hypixel to that feed ([`spectator`]). The [`Broadcast`] manager below owns the
//! rendezvous control connection and fans the live stream out to every spectator.

pub mod compass;
pub mod host;
pub mod spectator;
pub mod state;
pub mod transform;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use mcproto::packets::{Packet, clientbound as cb};
use serde_json::json;
use tokio::sync::{mpsc, watch};

use compass::{ClientMsg, ServerMsg};
pub use state::GameState;

use super::session::Session;
use crate::log::log;

/// The default rendezvous server.
///
/// A raw IP rather than a hostname: the compass broker speaks plain TCP on
/// 7676, and `jagprox.jaghack.com` is Cloudflare-proxied (HTTP/HTTPS only), so
/// that name can't carry this port. Override it with a `compass:` line in
/// `config.yml` if you run your own broker.
pub const DEFAULT_COMPASS: &str = "77.42.31.200:7676";

/// Who a feed subscriber is: a broadcast's spectator or the game recorder. Stopping
/// a broadcast disconnects its spectators but keeps recording.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    Spectator,
    Recorder,
}

/// The session's world as a spectator sees it: the tracked world plus everyone it
/// is streamed to (broadcast spectators, the game recorder). Always fed, so a
/// broadcast or recording started mid-game already has the loaded world.
pub struct Feed {
    /// One channel per subscriber, carrying ready-to-send payloads.
    subs: Mutex<Vec<(Sub, mpsc::Sender<Vec<u8>>)>>,
    game: Mutex<GameState>,
    /// The broadcaster's (recorder's) UUID, for their player model.
    uuid: u128,
    /// Set by a Respawn: the next position from Hypixel re-places the spectators and
    /// respawns the broadcaster model (the client dropped both).
    respawned: AtomicBool,
    /// The model couldn't be spawned yet: a 1.8 client drops a Spawn Player whose
    /// uuid isn't in its tab list, and after a world change Hypixel re-adds the
    /// broadcaster's entry only after the first position. Spawned once it's back.
    model_pending: AtomicBool,
}

impl Feed {
    pub fn new(uuid: u128) -> Arc<Self> {
        Arc::new(Self {
            subs: Mutex::new(Vec::new()),
            game: Mutex::new(GameState::new()),
            uuid,
            respawned: AtomicBool::new(false),
            model_pending: AtomicBool::new(false),
        })
    }

    fn subs(&self) -> std::sync::MutexGuard<'_, Vec<(Sub, mpsc::Sender<Vec<u8>>)>> {
        self.subs.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn game(&self) -> std::sync::MutexGuard<'_, GameState> {
        self.game.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sends a payload to every subscriber, dropping any whose connection has closed
    /// or who fell too far behind: a skipped packet would desync their world for
    /// good, so they rejoin fresh instead, and the broadcaster never blocks.
    fn fanout(&self, payload: &[u8]) {
        self.subs()
            .retain(|(_, tx)| tx.try_send(payload.to_vec()).is_ok());
    }

    /// Feeds one clientbound payload from Hypixel: track it, then forward to subscribers.
    ///
    /// The world lock is held across the fan-out so [`add_sub`](Self::add_sub)
    /// can't snapshot and register between the two and miss or duplicate a packet.
    pub fn observe(&self, payload: &[u8]) {
        let mut game = self.game();
        game.observe(payload);
        if self.subs().is_empty() {
            return;
        }
        // The broadcaster's own inventory packets are dropped for spectators, so when
        // their armor/held item changes, fan out synthesised EntityEquipment instead.
        let mut after = if changes_self_equipment(payload) {
            game.self_equipment_packets()
        } else {
            Vec::new()
        };
        match leading_id(payload) {
            Some(cb::Respawn::ID) => self.respawned.store(true, Ordering::Relaxed),
            // Hypixel sends a fresh JoinGame on every server switch, but spectators
            // keep their own: a respawn into another dimension and back unloads the
            // old world instead, then the next position re-places them like a Respawn.
            Some(cb::JoinGame::ID) => {
                self.respawned.store(true, Ordering::Relaxed);
                let dimension = game.dimension;
                for dimension in [if dimension == 0 { -1 } else { 0 }, dimension] {
                    let respawn = cb::Respawn {
                        dimension,
                        difficulty: 2,
                        game_mode: 2,
                        level_type: "flat".into(),
                    };
                    self.fanout(&respawn.to_payload());
                }
            }
            Some(cb::PlayerPositionAndLook::ID)
                if self.respawned.swap(false, Ordering::Relaxed) =>
            {
                after.push(host::abilities());
                after.extend(self.model_packets(&game));
            }
            Some(cb::PlayerListItem::ID)
                if game.in_tab(self.uuid) && self.model_pending.swap(false, Ordering::Relaxed) =>
            {
                after.extend(self.model_spawn(&game));
            }
            // Change Game State "change gamemode" resets the spectator's flight.
            Some(mcproto::world::id::CHANGE_GAME_STATE) if payload.get(1) == Some(&3) => {
                after.push(host::abilities());
            }
            _ => {}
        }
        if let Some(forward) = transform::for_spectator(payload) {
            self.fanout(&forward);
        }
        for p in &after {
            self.fanout(p);
        }
    }

    /// The broadcaster model (spawned + dressed) and a position for the spectator a
    /// couple of blocks above it.
    fn model_packets(&self, game: &GameState) -> Vec<Vec<u8>> {
        let pos = game.position.unwrap_or((0.0, 64.0, 0.0, 0.0, 0.0));
        let mut out = if game.in_tab(self.uuid) {
            self.model_spawn(game)
        } else {
            self.model_pending.store(true, Ordering::Relaxed);
            Vec::new()
        };
        out.push(host::position(pos.0, pos.1 + 2.0, pos.2, pos.3, pos.4));
        out
    }

    /// The broadcaster model, spawned and dressed.
    fn model_spawn(&self, game: &GameState) -> Vec<Vec<u8>> {
        let pos = game.position.unwrap_or((0.0, 64.0, 0.0, 0.0, 0.0));
        let mut out = vec![transform::spawn_broadcaster(
            game.self_eid,
            self.uuid,
            pos.0,
            pos.1,
            pos.2,
            pos.3,
            pos.4,
        )];
        // Dress the model: Hypixel never sends equipment for the player themselves,
        // so synthesise it from the broadcaster's tracked inventory.
        out.extend(game.self_equipment_packets());
        out
    }

    /// The broadcaster moved and/or turned; move their model for every subscriber.
    /// Either part may be absent (the three serverbound movement packets carry
    /// position only, look only, or both).
    pub fn broadcaster_move(&self, pos: Option<(f64, f64, f64)>, look: Option<(f32, f32)>) {
        let mut game = self.game();
        let cur = game.position.unwrap_or((0.0, 64.0, 0.0, 0.0, 0.0));
        let (x, y, z) = pos.unwrap_or((cur.0, cur.1, cur.2));
        let (yaw, pitch) = look.unwrap_or((cur.3, cur.4));
        game.position = Some((x, y, z, yaw, pitch));
        if self.subs().is_empty() {
            return;
        }
        for p in transform::move_broadcaster(game.self_eid, x, y, z, yaw, pitch) {
            self.fanout(&p);
        }
    }

    /// The broadcaster swung their arm.
    pub fn broadcaster_swung(&self) {
        let game = self.game();
        if !self.subs().is_empty() {
            self.fanout(&transform::swing_broadcaster(game.self_eid));
        }
    }

    /// The broadcaster selected a different hotbar slot (serverbound); update the
    /// held item their model shows.
    pub fn broadcaster_held(&self, index: u8) {
        let mut game = self.game();
        for p in &game.set_held_index(index) {
            self.fanout(p);
        }
    }

    /// The play packets that start a spectator's world, before the snapshot.
    pub fn join_sequence(&self) -> Vec<Vec<u8>> {
        let dimension = self.game().dimension as i8;
        let join = cb::JoinGame {
            entity_id: host::SPECTATOR_EID,
            game_mode: 2, // adventure
            dimension,
            difficulty: 2,
            max_players: 1,
            level_type: "flat".into(),
            reduced_debug_info: false,
        }
        .to_payload();
        vec![join, host::abilities()]
    }

    /// Snapshots the world and registers a new subscriber, atomically so no live
    /// packet is missed or duplicated. The snapshot already ends with the broadcaster
    /// model and a position for the spectator.
    pub fn add_sub(&self, kind: Sub) -> (Vec<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
        // Hold the world lock across snapshot + register so no live packet handled
        // by `observe` slips in between (it takes the same lock).
        let game = self.game();
        let mut out = game.snapshot();
        out.extend(self.model_packets(&game));
        // A recorder is drained by a file writer, so it gets more slack than a socket.
        let (tx, rx) = mpsc::channel(if kind == Sub::Recorder { 16384 } else { 2048 });
        self.subs().push((kind, tx));
        (out, rx)
    }

    /// Sends a payload (e.g. a chat line) to the subscribers of one kind.
    pub fn send_to(&self, kind: Sub, payload: &[u8]) {
        self.subs()
            .retain(|(k, tx)| *k != kind || tx.try_send(payload.to_vec()).is_ok());
    }

    pub fn count(&self, kind: Sub) -> usize {
        self.subs().iter().filter(|(k, _)| *k == kind).count()
    }

    /// Disconnects every subscriber of one kind.
    pub fn drop_all(&self, kind: Sub) {
        self.subs().retain(|(k, _)| *k != kind);
    }
}

/// A running broadcast: the rendezvous control channel over the session's feed.
pub struct Broadcast {
    feed: Arc<Feed>,
    /// Commands to send up the rendezvous control connection (accept/deny/ping).
    control_tx: mpsc::Sender<ClientMsg>,
    /// JSON chat component + position to show the broadcaster.
    chat_tx: mpsc::UnboundedSender<(String, i8)>,
    /// Who was let in (lowercase): they rejoin this broadcast without asking again.
    approved: Mutex<HashSet<String>>,
    /// Flipped once by [`close`](Self::close); the rendezvous tasks watch it and exit.
    closed: watch::Sender<bool>,
}

impl Broadcast {
    #[cfg(test)]
    fn observe(&self, payload: &[u8]) {
        self.feed.observe(payload);
    }

    /// The play packets to send a joining spectator before the world snapshot.
    pub fn spectator_join_sequence(&self) -> Vec<Vec<u8>> {
        self.feed.join_sequence()
    }

    /// Snapshots the world and registers a new spectator (see [`Feed::add_sub`]).
    pub fn add_spectator(&self) -> (Vec<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
        self.feed.add_sub(Sub::Spectator)
    }

    fn approved(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.approved.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Approve a pending spectator (from a `/bc accept` click).
    pub fn accept(&self, from: &str) {
        self.approved().insert(from.to_lowercase());
        let _ = self.control_tx.try_send(ClientMsg::Accept {
            from: from.to_string(),
        });
    }

    /// Reject a pending spectator.
    pub fn deny(&self, from: &str) {
        self.approved().remove(&from.to_lowercase());
        let _ = self.control_tx.try_send(ClientMsg::Deny {
            from: from.to_string(),
        });
    }

    /// Show the broadcaster a clickable approve/deny prompt for a join request.
    fn prompt_join(&self, from: &str) {
        // An unchecked name could make the line too long for the client, which
        // then disconnects the broadcaster from Hypixel.
        if !valid_name(from) {
            return;
        }
        let line = json!({
            "text": format!("§d{from} §7wants to watch your game  "),
            "extra": [
                { "text": "§a§l[Accept]", "clickEvent": { "action": "run_command", "value": format!("/bc accept {from}") } },
                { "text": "  §c§l[Deny]", "clickEvent": { "action": "run_command", "value": format!("/bc deny {from}") } },
                { "text": "  §d§l[Always allow]", "clickEvent": { "action": "run_command", "value": format!("/bc allow {from}") },
                  "hoverEvent": { "action": "show_text", "value": "§7Accept and add to your watch list" } },
            ]
        })
        .to_string();
        let _ = self.chat_tx.send((line, 0));
    }

    fn broadcaster_chat(&self, text: &str) {
        let _ = self.chat_tx.send((json!({ "text": text }).to_string(), 0));
    }

    /// A spectator said something; surface it to the broadcaster.
    pub fn on_spectator_chat(&self, name: &str, message: &str) {
        if message.starts_with('/') || !valid_name(name) {
            return; // spectator commands are handled by their own proxy
        }
        let message: String = message.chars().take(100).collect();
        let line = format!("§d[Watch] §f{name}§7: §f{message}");
        self.broadcaster_chat(&line);
        self.chat_spectators(&line);
    }

    /// A chat line for every spectator (spectator chat, and `/bc chat` replies).
    pub fn chat_spectators(&self, text: &str) {
        let packet = cb::Chat {
            message: json!({ "text": text }).to_string(),
            position: 0,
        };
        self.feed.send_to(Sub::Spectator, &packet.to_payload());
    }

    /// Number of connected spectators.
    pub fn spectator_count(&self) -> usize {
        self.feed.count(Sub::Spectator)
    }

    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    /// Stops broadcasting: disconnect current spectators and leave the rendezvous
    /// server (its control tasks exit), so friends no longer see us live.
    pub fn close(&self) {
        self.closed.send_replace(true);
        self.feed.drop_all(Sub::Spectator);
    }
}

/// The `watch_list` names (config), who may watch without being asked.
pub fn watch_list(session: &Session) -> Vec<String> {
    session
        .proxy()
        .config()
        .get("watch_list")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn on_watch_list(session: &Session, name: &str) -> bool {
    watch_list(session)
        .iter()
        .any(|n| n.eq_ignore_ascii_case(name))
}

/// A Minecraft username: `[A-Za-z0-9_]{1,16}`.
pub(super) fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn leading_id(payload: &[u8]) -> Option<i32> {
    let mut r: &[u8] = payload;
    mcproto::buf::Read::varint(&mut r).ok()
}

/// Whether a clientbound packet changes the broadcaster's own inventory or held
/// slot, i.e. their visible equipment needs re-sending to spectators.
fn changes_self_equipment(payload: &[u8]) -> bool {
    matches!(
        leading_id(payload),
        Some(id) if id == mcproto::world::id::SET_SLOT
            || id == mcproto::world::id::WINDOW_ITEMS
            || id == mcproto::world::id::HELD_ITEM_CHANGE
    )
}

/// Starts broadcasting for the current session: connects to the rendezvous server,
/// registers, and drives the control connection (approving spectators, spawning a
/// host session per relay). Returns the [`Broadcast`] handle the session feeds.
pub async fn start(session: &Session, compass_addr: &str) -> Result<Arc<Broadcast>, String> {
    let name = session.username().to_string();

    let stream = compass::connect(compass_addr)
        .await
        .map_err(|e| format!("couldn't reach the broadcast server: {e}"))?;
    let (mut read, mut write) = stream.into_split();

    compass::write_msg(
        &mut write,
        &ClientMsg::Register {
            name: name.clone(),
            uuid: session.uuid().to_string(),
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    loop {
        match compass::read_msg(&mut read, &mut buf)
            .await
            .map_err(|e| e.to_string())?
        {
            ServerMsg::Registered => break,
            ServerMsg::Pong => continue,
            ServerMsg::Error { msg } => return Err(msg),
            _ => continue,
        }
    }

    let (control_tx, mut control_rx) = mpsc::channel::<ClientMsg>(32);
    let (chat_tx, mut chat_rx) = mpsc::unbounded_channel::<(String, i8)>();
    let broadcast = Arc::new(Broadcast {
        feed: session.feed().clone(),
        control_tx,
        chat_tx,
        approved: Mutex::default(),
        closed: watch::Sender::new(false),
    });

    // Writer task: send control commands (and a keep-alive ping) up to the
    // rendezvous server. Ending it drops the write half, which unregisters us.
    let mut closed = broadcast.closed.subscribe();
    session.spawn(async move {
        let mut ping = tokio::time::interval(std::time::Duration::from_secs(60));
        ping.tick().await;
        loop {
            let msg = tokio::select! {
                msg = control_rx.recv() => match msg {
                    Some(msg) => msg,
                    None => break,
                },
                _ = ping.tick() => ClientMsg::Ping,
                _ = closed.wait_for(|c| *c) => break,
            };
            if compass::write_msg(&mut write, &msg).await.is_err() {
                break;
            }
        }
    });

    // Chat task: render prompts/messages to the broadcaster's client.
    let chat_session = session.clone();
    session.spawn(async move {
        while let Some((json, pos)) = chat_rx.recv().await {
            chat_session.chat_at(&json, pos);
        }
    });

    // Control reader: handle join requests and relay hand-offs.
    let addr = compass_addr.to_string();
    let b = broadcast.clone();
    let loop_session = session.clone();
    let mut closed = broadcast.closed.subscribe();
    session.spawn(async move {
        let mut buf = buf;
        loop {
            let next = tokio::select! {
                r = compass::read_msg(&mut read, &mut buf) => r,
                _ = closed.wait_for(|c| *c) => break,
            };
            let msg = match next {
                Ok(m) => m,
                Err(_) => {
                    log("Broadcast: disconnected from the rendezvous server.");
                    if !b.is_closed() {
                        b.close();
                        loop_session
                            .chat("§cBroadcast connection lost. §7Use §f/bc on§7 to restart.");
                        if loop_session
                            .broadcast()
                            .is_some_and(|cur| Arc::ptr_eq(&cur, &b))
                        {
                            loop_session.set_broadcast(None);
                        }
                    }
                    break;
                }
            };
            match msg {
                ServerMsg::JoinRequest { from } if on_watch_list(&loop_session, &from) => {
                    b.accept(&from);
                    b.broadcaster_chat(&format!("§d{from} §7(watch list) is joining your game."));
                }
                ServerMsg::JoinRequest { from } if b.approved().contains(&from.to_lowercase()) => {
                    b.accept(&from);
                }
                ServerMsg::JoinRequest { from } => b.prompt_join(&from),
                ServerMsg::StartRelay {
                    token,
                    host: true,
                    peer,
                } => {
                    if b.is_closed() {
                        continue;
                    }
                    b.broadcaster_chat(&format!("§a{peer} is now watching your game."));
                    match compass::open_relay(&addr, &token).await {
                        Ok(relay) => {
                            let host_b = b.clone();
                            loop_session.spawn(async move {
                                if let Err(e) = host::run(relay, host_b).await {
                                    log(format!("Broadcast: spectator session ended: {e}"));
                                }
                            });
                        }
                        Err(e) => log(format!("Broadcast: couldn't open relay: {e}")),
                    }
                }
                ServerMsg::StartRelay { .. } => {}
                ServerMsg::Denied { reason } => log(format!("Broadcast: {reason}")),
                ServerMsg::Error { msg } => log(format!("Broadcast error: {msg}")),
                ServerMsg::Registered | ServerMsg::Pong => {}
            }
        }
    });

    Ok(broadcast)
}

#[cfg(test)]
impl Broadcast {
    /// A broadcast with no rendezvous connection, for feeding a world and serving
    /// host sessions directly in tests. Also returns what it would show the player.
    fn detached(uuid: u128) -> (Arc<Self>, mpsc::UnboundedReceiver<(String, i8)>) {
        let (control_tx, _control_rx) = mpsc::channel(8);
        let (chat_tx, chat_rx) = mpsc::unbounded_channel();
        let b = Arc::new(Self {
            feed: Feed::new(uuid),
            control_tx,
            chat_tx,
            approved: Mutex::default(),
            closed: watch::Sender::new(false),
        });
        (b, chat_rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcproto::conn::{self, Connection};
    use mcproto::frame::Frame;
    use mcproto::world;
    use std::time::Duration;
    use tokio::net::TcpListener;

    /// The tab-list Add for `uuid` that lets a 1.8 client spawn its model.
    fn tab_add(uuid: u128) -> Vec<u8> {
        cb::PlayerListItem {
            action: cb::PlayerListAction::Add(vec![cb::PlayerAdd {
                uuid,
                name: "Broadcaster".into(),
                properties: Vec::new(),
                game_mode: 0,
                ping: 0,
                display_name: None,
            }]),
        }
        .to_payload()
    }

    fn ids(rx: &mut mpsc::Receiver<Vec<u8>>) -> Vec<i32> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|p| leading_id(&p))
            .collect()
    }

    #[test]
    fn oversized_join_name_is_ignored() {
        let (b, mut chat) = Broadcast::detached(1);
        b.prompt_join(&"x".repeat(60_000));
        b.on_spectator_chat(&"y".repeat(17), "hi");
        assert!(chat.try_recv().is_err());
        b.prompt_join("Bob_1");
        assert!(chat.try_recv().is_ok());
        b.on_spectator_chat("Bob_1", &"z".repeat(500));
        let (line, _) = chat.try_recv().unwrap();
        assert!(line.len() < 200);
    }

    #[test]
    fn respawn_replaces_spectator_and_broadcaster_model() {
        let (b, _chat) = Broadcast::detached(1);
        b.observe(&tab_add(1));
        let (_snapshot, mut rx) = b.add_spectator();
        b.observe(
            &cb::Respawn {
                dimension: -1,
                difficulty: 2,
                game_mode: 0,
                level_type: "default".into(),
            }
            .to_payload(),
        );
        assert_eq!(ids(&mut rx), vec![cb::Respawn::ID]);
        b.observe(&host::position(1.0, 70.0, 2.0, 0.0, 0.0));
        let got = ids(&mut rx);
        assert!(got.contains(&cb::PlayerPositionAndLook::ID), "{got:?}");
        assert!(got.contains(&world::id::SPAWN_PLAYER), "{got:?}");
        assert!(got.contains(&0x39), "abilities re-sent: {got:?}");
        // Only the first position after a respawn does this.
        b.observe(&host::position(1.0, 70.0, 2.0, 0.0, 0.0));
        assert!(ids(&mut rx).is_empty());
    }

    #[test]
    fn server_switch_join_game_resets_spectator_world() {
        let (b, _chat) = Broadcast::detached(1);
        b.observe(&tab_add(1));
        let (_snapshot, mut rx) = b.add_spectator();
        b.observe(
            &cb::JoinGame {
                entity_id: 77,
                game_mode: 0,
                dimension: 0,
                difficulty: 2,
                max_players: 1,
                level_type: "default".into(),
                reduced_debug_info: false,
            }
            .to_payload(),
        );
        let respawns: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
            .map(|p| cb::Respawn::from_payload(&p).unwrap().dimension)
            .collect();
        assert_eq!(
            respawns,
            vec![-1, 0],
            "unload via another dimension, then back"
        );
        b.observe(&host::position(1.0, 70.0, 2.0, 0.0, 0.0));
        let got = ids(&mut rx);
        assert!(got.contains(&cb::PlayerPositionAndLook::ID), "{got:?}");
        assert!(
            got.contains(&world::id::SPAWN_PLAYER),
            "model respawned: {got:?}"
        );
    }

    #[test]
    fn model_waits_for_its_tab_entry_after_a_world_change() {
        let (b, _chat) = Broadcast::detached(1);
        b.observe(&tab_add(1));
        let (_snapshot, mut rx) = b.add_spectator();
        b.observe(
            &cb::PlayerListItem {
                action: cb::PlayerListAction::Remove(vec![1]),
            }
            .to_payload(),
        );
        b.observe(
            &cb::Respawn {
                dimension: 0,
                difficulty: 2,
                game_mode: 0,
                level_type: "default".into(),
            }
            .to_payload(),
        );
        b.observe(&host::position(1.0, 70.0, 2.0, 0.0, 0.0));
        let got = ids(&mut rx);
        assert!(got.contains(&cb::PlayerPositionAndLook::ID), "{got:?}");
        assert!(
            !got.contains(&world::id::SPAWN_PLAYER),
            "no tab entry yet: {got:?}"
        );
        b.observe(&tab_add(1));
        let got = ids(&mut rx);
        assert_eq!(got.first(), Some(&cb::PlayerListItem::ID), "{got:?}");
        assert!(
            got.contains(&world::id::SPAWN_PLAYER),
            "spawned once re-added: {got:?}"
        );
        b.observe(&tab_add(1));
        assert_eq!(ids(&mut rx), vec![cb::PlayerListItem::ID], "only once");
    }

    #[test]
    fn slow_spectator_is_dropped_not_desynced() {
        let (b, _chat) = Broadcast::detached(1);
        let (_snapshot, _rx) = b.add_spectator();
        for _ in 0..2049 {
            b.observe(&[world::id::TIME_UPDATE as u8, 0]);
        }
        assert_eq!(b.spectator_count(), 0);
    }

    /// After `/bc off` the rendezvous server must no longer list us as live.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn closed_broadcast_leaves_the_rendezvous_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(jagprox_compass::serve(listener));
        let (session, _to_client) = Session::for_test("Host");
        let b = start(&session, &addr).await.unwrap();
        b.close();
        for attempt in 0.. {
            let (mut r, mut w) = compass::connect(&addr).await.unwrap().into_split();
            compass::write_msg(
                &mut w,
                &ClientMsg::Join {
                    target: "Host".into(),
                    from: "Watcher".into(),
                },
            )
            .await
            .unwrap();
            let mut buf = Vec::new();
            let reply = tokio::time::timeout(
                Duration::from_millis(200),
                compass::read_msg(&mut r, &mut buf),
            )
            .await;
            match reply {
                Ok(Ok(ServerMsg::Denied { .. })) => break,
                _ if attempt < 25 => continue,
                other => panic!("still registered after close: {other:?}"),
            }
        }
    }

    /// `/follow` rides out a dropped connection and a new broadcast on one client
    /// connection, and the broadcaster only has to accept once per broadcast.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn follow_rejoins_after_a_drop_and_a_new_broadcast() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(jagprox_compass::serve(listener));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let local = listener.local_addr().unwrap();
        let compass = addr.clone();
        let follower = tokio::spawn(async move {
            let (r, w) = listener.accept().await.unwrap().0.into_split();
            let uuid = "00000000-0000-0000-0000-000000000001".to_string();
            spectator::follow(
                Connection::new(r, w),
                "Watcher".into(),
                uuid,
                "Host".into(),
                compass,
            )
            .await
        });
        let (r, w) = tokio::net::TcpStream::connect(local)
            .await
            .unwrap()
            .into_split();
        let mut client = Connection::new(r, w);
        // Logged in before anyone is live (the handshake it sends is ignored).
        conn::client_login(&mut client, "proxy", 0, "Watcher", |_| async { Ok(()) })
            .await
            .unwrap();
        /// Everything up to the next packet `until` accepts.
        async fn read_until(
            client: &mut Connection<
                tokio::net::tcp::OwnedReadHalf,
                tokio::net::tcp::OwnedWriteHalf,
            >,
            until: impl Fn(&[u8]) -> bool,
        ) -> Vec<Vec<u8>> {
            let mut out = Vec::new();
            loop {
                let frame =
                    tokio::time::timeout(Duration::from_secs(20), client.reader.read_frame())
                        .await
                        .expect("timed out")
                        .expect("the follower was disconnected");
                let payload = frame.payload().unwrap().into_owned();
                let done = until(&payload);
                out.push(payload);
                if done {
                    return out;
                }
            }
        }
        let says = |text: &'static str| {
            move |p: &[u8]| {
                cb::Chat::from_payload(p)
                    .is_ok_and(|c| leading_id(p) == Some(cb::Chat::ID) && c.message.contains(text))
            }
        };
        let in_host_tab = |p: &[u8]| {
            leading_id(p) == Some(cb::PlayerListItem::ID)
                && matches!(
                    cb::PlayerListItem::from_payload(p).unwrap().action,
                    cb::PlayerListAction::Add(_)
                )
        };
        let removes_host = |p: &Vec<u8>| {
            leading_id(p) == Some(cb::PlayerListItem::ID)
                && matches!(
                    cb::PlayerListItem::from_payload(p).unwrap().action,
                    cb::PlayerListAction::Remove(ref ids) if ids.contains(&0xabcd)
                )
        };
        read_until(&mut client, says("isn't broadcasting")).await;

        // They go live and let us in.
        let (session, _to_client) = Session::for_test("Host");
        session.feed().observe(&tab_add(0xabcd));
        let first = start(&session, &addr).await.unwrap();
        first.accept("Watcher");
        read_until(&mut client, in_host_tab).await;

        // Dropped: back in without being asked about again.
        session.feed().drop_all(Sub::Spectator);
        let again = read_until(&mut client, in_host_tab).await;
        assert!(
            again
                .iter()
                .any(|p| leading_id(p) == Some(cb::JoinGame::ID))
        );
        assert!(again.iter().any(removes_host), "old tab entries cleared");

        // A new broadcast (e.g. after a relog) asks again; declining ends it.
        first.close();
        read_until(&mut client, says("isn't broadcasting")).await;
        let second = start(&session, &addr).await.unwrap();
        let declined = async {
            loop {
                second.deny("Watcher");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::select! {
            _ = declined => {}
            _ = read_until(&mut client, |p| leading_id(p) == Some(cb::Disconnect::ID)) => {}
        }
        assert!(follower.await.unwrap().is_err());
    }

    /// A broadcaster feeds a world, a spectator connects over the real rendezvous
    /// server + relay, and receives the world snapshot: the full host login +
    /// snapshot handshake over a real socket, end to end.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spectator_receives_world_snapshot_over_relay() {
        // Real rendezvous server.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let compass_addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(jagprox_compass::serve(listener));

        // Broadcaster: feed a world (JoinGame + a chunk + a mob).
        let (broadcast, _chat) = Broadcast::detached(0xABCD);
        broadcast.observe(
            &cb::JoinGame {
                entity_id: 7,
                game_mode: 0,
                dimension: 0,
                difficulty: 2,
                max_players: 1,
                level_type: "default".into(),
                reduced_debug_info: false,
            }
            .to_payload(),
        );
        broadcast.observe(&world::chunk_data_payload(0, 0, true, 0b1, &[0u8; 64]));
        let mut mob = Vec::new();
        mcproto::buf::Write::varint(&mut mob, world::id::SPAWN_MOB);
        mcproto::buf::Write::varint(&mut mob, 200);
        mcproto::buf::Write::u8(&mut mob, 54);
        for v in [32 * 5i32, 32 * 64, 32 * 5] {
            mcproto::buf::Write::i32(&mut mob, v);
        }
        for _ in 0..3 {
            mcproto::buf::Write::i8(&mut mob, 0);
        }
        for _ in 0..3 {
            mcproto::buf::Write::i16(&mut mob, 0);
        }
        mcproto::buf::Write::u8(&mut mob, 0x7f);
        broadcast.observe(&mob);

        // Broadcaster control connection: register, accept the join, and on relay
        // hand-off run the host session.
        let bc_stream = compass::connect(&compass_addr).await.unwrap();
        let (mut bc_read, mut bc_write) = bc_stream.into_split();
        compass::write_msg(
            &mut bc_write,
            &ClientMsg::Register {
                name: "Host".into(),
                uuid: "abcd".into(),
            },
        )
        .await
        .unwrap();
        let mut bc_buf = Vec::new();
        assert!(matches!(
            compass::read_msg(&mut bc_read, &mut bc_buf).await.unwrap(),
            ServerMsg::Registered
        ));
        let addr2 = compass_addr.clone();
        let host_broadcast = broadcast.clone();
        tokio::spawn(async move {
            loop {
                match compass::read_msg(&mut bc_read, &mut bc_buf).await {
                    Ok(ServerMsg::JoinRequest { from }) => {
                        compass::write_msg(&mut bc_write, &ClientMsg::Accept { from })
                            .await
                            .unwrap();
                    }
                    Ok(ServerMsg::StartRelay {
                        token, host: true, ..
                    }) => {
                        let relay = compass::open_relay(&addr2, &token).await.unwrap();
                        let _ = host::run(relay, host_broadcast.clone()).await;
                        return;
                    }
                    _ => return,
                }
            }
        });

        // Spectator: join, get the relay, and log in to the host as a client.
        let spec_stream = compass::connect(&compass_addr).await.unwrap();
        let (mut sr, mut sw) = spec_stream.into_split();
        compass::write_msg(
            &mut sw,
            &ClientMsg::Join {
                target: "Host".into(),
                from: "Watcher".into(),
            },
        )
        .await
        .unwrap();
        let mut sbuf = Vec::new();
        let token = loop {
            match compass::read_msg(&mut sr, &mut sbuf).await.unwrap() {
                ServerMsg::StartRelay {
                    token, host: false, ..
                } => break token,
                ServerMsg::Denied { reason } => panic!("denied: {reason}"),
                _ => continue,
            }
        };
        let relay = compass::open_relay(&compass_addr, &token).await.unwrap();
        let (rr, rw) = relay.into_split();
        let mut host_conn = Connection::new(rr, rw);
        let login = conn::client_login(&mut host_conn, "broadcast", 0, "Watcher", |_| async {
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(login.username, "Watcher");

        // Read play packets; the snapshot must include our JoinGame, the chunk and
        // a teleport placing the mob.
        let mut saw_join = false;
        let mut saw_chunk = false;
        let mut saw_mob = false;
        for _ in 0..200 {
            let frame: Frame = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                host_conn.reader.read_frame(),
            )
            .await
            .expect("timed out waiting for snapshot")
            .expect("relay closed early");
            let payload = frame.payload().unwrap();
            match frame.id().unwrap() {
                cb::JoinGame::ID => saw_join = true,
                world::id::CHUNK_DATA => saw_chunk = true,
                world::id::ENTITY_TELEPORT
                    if world::EntityTeleport::from_payload(&payload)
                        .map(|t| t.eid == 200)
                        .unwrap_or(false) =>
                {
                    saw_mob = true;
                }
                _ => {}
            }
            if saw_join && saw_chunk && saw_mob {
                break;
            }
        }
        assert!(saw_join, "spectator never received JoinGame");
        assert!(saw_chunk, "spectator never received the chunk");
        assert!(saw_mob, "spectator never received the mob placement");
    }
}
