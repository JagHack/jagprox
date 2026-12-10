//! Game recording and replay.
//!
//! A recording is the game as a broadcast spectator would see it: the session's
//! [`Feed`](super::broadcast::Feed) streams to a recorder exactly like to a
//! spectator, and every packet is stored with its time. Packets a viewer never needs
//! (particles, keep-alives, plugin messages) are left out and the rest is zlib'd, so
//! a game is a few MB. Finished games are uploaded to the JagProx backend, which
//! keeps them 30 days and lists them on the website.
//!
//! `/jreplay <id>` makes the next login play that file back: the proxy is the
//! server, so the viewer floats around the recorded world and controls playback
//! with chat commands (`/pause`, `/skip 30`, `/speed 2`, …).
//!
//! File: `JPRP`, version byte, u32 length + JSON [`Meta`], then zlib of records
//! `varint delta_ms, varint length, packet`.

use std::collections::HashSet;
use std::io::Read as _;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use mcproto::buf::{Read, Write};
use mcproto::conn::{self, Connection};
use mcproto::frame::FrameWriter;
use mcproto::packets::{Packet, clientbound as cb, parse_uuid, serverbound as sb};
use mcproto::world;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;

use super::CHAT_PREFIX;
use super::broadcast::{Feed, Sub, host};
use super::session::{Out, Session};
use crate::api::Backend;
use crate::log::log;

const MAGIC: &[u8; 4] = b"JPRP";
const VERSION: u8 = 1;
/// Recording stops at this size or length (the backend refuses bigger files).
const MAX_COMPRESSED: usize = 30 << 20;
const MAX_LENGTH: Duration = Duration::from_secs(45 * 60);
/// Shorter recordings (a dodge, an instant leave) aren't kept.
const MIN_LENGTH_MS: u64 = 60_000;
pub const WEBSITE: &str = "https://jagprox.jaghack.com/replays";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Meta {
    pub recorder: String,
    pub uuid: String,
    /// The game ("Bed Wars"), for filtering.
    pub game: String,
    /// The `/play` mode ("bedwars_four_four"), or the game key.
    pub mode: String,
    pub map: Option<String>,
    pub players: Vec<String>,
    /// Unix milliseconds.
    pub started_at: i64,
    pub duration_ms: u64,
}

/// Starts recording the game that just began, if `record_games` is on. Called with
/// the module state locked, so it must not lock it.
pub fn start(s: &Session, game: &str, mode: &str) {
    if !s.proxy().config().flag("record_games", false) || s.feed().count(Sub::Recorder) > 0 {
        return;
    }
    let Some(backend) = s.backend() else {
        s.chat(
            "§7Record Games is on, but you aren't logged in to JagProx: this game isn't recorded.",
        );
        return;
    };
    let mut start = s.feed().join_sequence();
    let (snapshot, rx) = s.feed().add_sub(Sub::Recorder);
    start.extend(snapshot);
    let meta = Meta {
        recorder: s.username().to_string(),
        uuid: s.uuid().to_string(),
        game: game.to_string(),
        mode: mode.to_string(),
        started_at: chrono::Utc::now().timestamp_millis(),
        ..Meta::default()
    };
    log(format!("Recording {game} ({mode})."));
    tokio::spawn(record(
        Arc::downgrade(s.feed()),
        backend,
        s.client_sender(),
        meta,
        start,
        rx,
    ));
}

/// Ends the recording, if any; it is uploaded in the background.
pub fn stop(s: &Session) {
    s.feed().drop_all(Sub::Recorder);
}

/// Whether a recorded packet is worth keeping for a viewer.
fn keep(payload: &[u8]) -> bool {
    !matches!(
        leading_id(payload),
        Some(cb::KEEP_ALIVE | cb::Respawn::ID | 0x2A | 0x3F) // particles, plugin messages
    )
}

fn leading_id(payload: &[u8]) -> Option<i32> {
    let mut r = payload;
    r.varint().ok()
}

fn write_record(out: &mut ZlibEncoder<Vec<u8>>, delta: u64, payload: &[u8]) {
    let mut head = Vec::with_capacity(8);
    head.varint(delta.min(i32::MAX as u64) as i32);
    head.varint(payload.len() as i32);
    // Writing into a Vec can't fail.
    let _ = std::io::Write::write_all(out, &head);
    let _ = std::io::Write::write_all(out, payload);
}

/// Fills the players (tab list) and map (`/wtfmap` answer) from the stream.
fn note(meta: &mut Meta, payload: &[u8]) {
    match leading_id(payload) {
        Some(cb::PlayerListItem::ID) => {
            if let Ok(cb::PlayerListItem {
                action: cb::PlayerListAction::Add(players),
            }) = cb::PlayerListItem::from_payload(payload)
            {
                for p in players {
                    let valid = (3..=16).contains(&p.name.len())
                        && p.name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
                    if valid && meta.players.len() < 100 && !meta.players.contains(&p.name) {
                        meta.players.push(p.name);
                    }
                }
            }
        }
        Some(cb::Chat::ID) if meta.map.is_none() => {
            if let Ok(chat) = cb::Chat::from_payload(payload) {
                let text = match serde_json::from_str(&chat.message) {
                    Ok(v) => crate::formatter::extract_text(&v),
                    Err(_) => chat.message,
                };
                meta.map =
                    super::modules::queue_stats::map_name(&crate::formatter::strip_colors(&text));
            }
        }
        _ => {}
    }
}

async fn record(
    feed: Weak<Feed>,
    backend: Backend,
    to_client: mpsc::Sender<Out>,
    mut meta: Meta,
    start: Vec<Vec<u8>>,
    mut rx: mpsc::Receiver<Vec<u8>>,
) {
    let began = Instant::now();
    let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
    for p in &start {
        note(&mut meta, p);
        write_record(&mut out, 0, p);
    }
    let mut last = 0;
    let deadline = tokio::time::sleep(MAX_LENGTH);
    tokio::pin!(deadline);
    loop {
        let payload = tokio::select! {
            p = rx.recv() => p,
            _ = &mut deadline => None,
        };
        let Some(payload) = payload else { break };
        if !keep(&payload) {
            continue;
        }
        note(&mut meta, &payload);
        let now = began.elapsed().as_millis() as u64;
        write_record(&mut out, now - last, &payload);
        last = now;
        if out.get_ref().len() > MAX_COMPRESSED {
            break;
        }
    }
    if let Some(feed) = feed.upgrade() {
        feed.drop_all(Sub::Recorder);
    }
    meta.duration_ms = last;
    if last < MIN_LENGTH_MS {
        log("Recording too short to keep.");
        return;
    }
    let Ok(data) = out.finish() else { return };
    let file = encode_file(&meta, &data);
    let tell = |json: serde_json::Value| {
        let chat = cb::Chat {
            message: json.to_string(),
            position: 0,
        };
        let _ = to_client.try_send(Out::Packet(chat.to_payload()));
    };
    log(format!("Uploading replay ({} KB).", file.len() / 1024));
    match backend.upload_replay(file).await {
        Ok(id) => tell(json!({
            "text": format!("{CHAT_PREFIX}§7Replay saved: "),
            "extra": [
                {
                    "text": format!("§d§l[/jreplay {id}]"),
                    "clickEvent": { "action": "suggest_command", "value": format!("/jreplay {id}") },
                    "hoverEvent": { "action": "show_text", "value": "§7Click to put it in chat" },
                },
                {
                    "text": " §7· §dall replays",
                    "clickEvent": { "action": "open_url", "value": WEBSITE },
                },
            ],
        })),
        Err(e) => {
            log(format!("Replay upload failed: {e}"));
            tell(json!({ "text": format!("{CHAT_PREFIX}§cCouldn't upload the replay: {e}") }));
        }
    }
}

pub fn encode_file(meta: &Meta, data: &[u8]) -> Vec<u8> {
    let meta = serde_json::to_vec(meta).unwrap_or_default();
    let mut file = Vec::with_capacity(9 + meta.len() + data.len());
    file.extend_from_slice(MAGIC);
    file.push(VERSION);
    file.extend_from_slice(&(meta.len() as u32).to_be_bytes());
    file.extend_from_slice(&meta);
    file.extend_from_slice(data);
    file
}

pub fn decode_file(file: &[u8]) -> Option<(Meta, &[u8])> {
    let rest = file.strip_prefix(MAGIC)?;
    let (&version, rest) = rest.split_first()?;
    if version != VERSION || rest.len() < 4 {
        return None;
    }
    let len = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
    let rest = &rest[4..];
    let meta = serde_json::from_slice(rest.get(..len)?).ok()?;
    Some((meta, &rest[len..]))
}

/// The records of a file's body: (milliseconds since the start, packet).
struct Records<'a> {
    inner: ZlibDecoder<&'a [u8]>,
    time: u64,
}

impl<'a> Records<'a> {
    fn new(body: &'a [u8]) -> Self {
        Self {
            inner: ZlibDecoder::new(body),
            time: 0,
        }
    }

    fn varint(&mut self) -> Option<u32> {
        let mut value = 0u32;
        for i in 0..5 {
            let mut byte = [0u8];
            self.inner.read_exact(&mut byte).ok()?;
            value |= u32::from(byte[0] & 0x7f) << (7 * i);
            if byte[0] & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
}

impl Iterator for Records<'_> {
    type Item = (u64, Vec<u8>);

    fn next(&mut self) -> Option<Self::Item> {
        self.time += u64::from(self.varint()?);
        let len = self.varint()? as usize;
        if len > 4 << 20 {
            return None;
        }
        let mut payload = vec![0; len];
        self.inner.read_exact(&mut payload).ok()?;
        Some((self.time, payload))
    }
}

type ClientConn = Connection<OwnedReadHalf, OwnedWriteHalf>;

/// Plays replay `id` to a client that has just logged in to the proxy.
pub async fn play(
    mut client: ClientConn,
    name: String,
    client_uuid: String,
    id: String,
) -> Result<(), String> {
    macro_rules! kick {
        ($reason:expr) => {{
            let reason = format!("{}\n\n§7Reconnect to JagProx to return to Hypixel.", $reason);
            let _ = conn::login_disconnect(&mut client, &json!({ "text": reason }).to_string()).await;
            return Err(reason);
        }};
    }
    let file = match Backend::download_replay(&id).await {
        Ok(file) => file,
        Err(e) => kick!(format!("§cCouldn't load replay {id}: {e}")),
    };
    serve(client, name, client_uuid, id, file).await
}

/// Plays a downloaded replay file to the client.
async fn serve(
    mut client: ClientConn,
    name: String,
    client_uuid: String,
    id: String,
    file: Vec<u8>,
) -> Result<(), String> {
    macro_rules! kick {
        ($reason:expr) => {{
            let reason = format!("{}\n\n§7Reconnect to JagProx to return to Hypixel.", $reason);
            let _ = conn::login_disconnect(&mut client, &json!({ "text": reason }).to_string()).await;
            return Err(reason);
        }};
    }
    let Some((meta, body)) = decode_file(&file) else {
        kick!(format!("§cReplay {id} is damaged or from a newer JagProx."));
    };
    conn::server_login_success(&mut client, &client_uuid, &name)
        .await
        .map_err(|e| e.to_string())?;
    log(format!("{name} is watching replay {id}."));

    let Connection {
        mut reader,
        mut writer,
    } = client;
    let (commands, mut command_rx) = mpsc::unbounded_channel();
    let read_commands = async move {
        while let Ok(frame) = reader.read_frame().await {
            if frame.id().ok() == Some(sb::Chat::ID)
                && let Ok(payload) = frame.payload()
                && let Ok(chat) = sb::Chat::from_payload(&payload)
                && commands.send(chat.message).is_err()
            {
                break;
            }
        }
    };
    let mut playback = Playback::new(&id, meta, body);
    tokio::select! {
        _ = read_commands => {}
        r = playback.run(&mut writer, &mut command_rx) => r?,
    }
    log(format!("{name} stopped watching replay {id}."));
    Ok(())
}

/// One viewer's playback of a file.
struct Playback<'a> {
    id: String,
    meta: Meta,
    body: &'a [u8],
    records: Records<'a>,
    next: Option<(u64, Vec<u8>)>,
    /// Replay time shown, in milliseconds.
    clock: u64,
    speed: f64,
    paused: bool,
    finished: bool,
    /// What the client holds that a restart has to clear.
    objectives: HashSet<String>,
    teams: HashSet<String>,
    tab: HashSet<u128>,
    dimension: i32,
    /// The recorder's player model, for `/tp`.
    model_eid: Option<i32>,
    model_pos: Option<(f64, f64, f64)>,
}

impl<'a> Playback<'a> {
    fn new(id: &str, meta: Meta, body: &'a [u8]) -> Self {
        let mut records = Records::new(body);
        let next = records.next();
        Self {
            id: id.to_string(),
            meta,
            body,
            records,
            next,
            clock: 0,
            speed: 1.0,
            paused: false,
            finished: false,
            objectives: HashSet::new(),
            teams: HashSet::new(),
            tab: HashSet::new(),
            dimension: 0,
            model_eid: None,
            model_pos: None,
        }
    }

    async fn run(
        &mut self,
        writer: &mut FrameWriter<OwnedWriteHalf>,
        commands: &mut mpsc::UnboundedReceiver<String>,
    ) -> Result<(), String> {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last = Instant::now();
        let mut last_bar = Instant::now() - Duration::from_secs(1);
        let mut last_keepalive = Instant::now();
        let mut keepalive_id = 1;
        self.send_due(writer).await?;
        self.intro(writer).await?;
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                command = commands.recv() => match command {
                    Some(command) => {
                        if !self.command(&command, writer).await? {
                            return Ok(());
                        }
                    }
                    None => return Ok(()),
                },
            }
            let now = Instant::now();
            if !self.paused {
                self.clock += (now.duration_since(last).as_millis() as f64 * self.speed) as u64;
            }
            last = now;
            self.send_due(writer).await?;
            if now.duration_since(last_bar) >= Duration::from_secs(1) {
                last_bar = now;
                self.action_bar(writer).await?;
            }
            if now.duration_since(last_keepalive) >= Duration::from_secs(10) {
                last_keepalive = now;
                let mut p = Vec::new();
                p.varint(cb::KEEP_ALIVE);
                p.varint(keepalive_id);
                keepalive_id = keepalive_id.wrapping_add(1);
                writer.send(&p).await.map_err(|e| e.to_string())?;
            }
        }
    }

    /// Sends every record up to the clock.
    async fn send_due(&mut self, writer: &mut FrameWriter<OwnedWriteHalf>) -> Result<(), String> {
        let mut sent = false;
        while let Some((time, _)) = &self.next
            && *time <= self.clock
        {
            let (_, payload) = self.next.take().unwrap_or_default();
            self.next = self.records.next();
            self.track(&payload);
            writer.queue_packet(&payload).map_err(|e| e.to_string())?;
            sent = true;
        }
        if sent {
            writer.flush().await.map_err(|e| e.to_string())?;
        }
        if self.next.is_none() && !self.finished {
            self.finished = true;
            self.paused = true;
            self.clock = self.meta.duration_ms;
            self.chat(
                writer,
                "§dThe replay is over. §7/restart, /skip -30, or /leave.",
            )
            .await?;
        }
        Ok(())
    }

    /// Notes what a restart must undo, and where the recorder's model is.
    fn track(&mut self, payload: &[u8]) {
        let mut r = payload;
        let Ok(id) = r.varint() else { return };
        match id {
            cb::JoinGame::ID => {
                if let Ok(join) = cb::JoinGame::from_payload(payload) {
                    self.dimension = i32::from(join.dimension);
                }
            }
            0x3B => {
                if let (Ok(name), Ok(mode)) = (r.string(), r.i8()) {
                    match mode {
                        0 => self.objectives.insert(name),
                        1 => self.objectives.remove(&name),
                        _ => false,
                    };
                }
            }
            cb::Teams::ID => {
                if let Ok(teams) = cb::Teams::from_payload(payload) {
                    match teams.mode {
                        0 => self.teams.insert(teams.team),
                        1 => self.teams.remove(&teams.team),
                        _ => false,
                    };
                }
            }
            cb::PlayerListItem::ID => {
                match cb::PlayerListItem::from_payload(payload).map(|p| p.action) {
                    Ok(cb::PlayerListAction::Add(players)) => {
                        self.tab.extend(players.iter().map(|p| p.uuid))
                    }
                    Ok(cb::PlayerListAction::Remove(uuids)) => uuids.iter().for_each(|u| {
                        self.tab.remove(u);
                    }),
                    _ => {}
                }
            }
            world::id::SPAWN_PLAYER => {
                if let (Ok(eid), Ok(uuid), Ok(x), Ok(y), Ok(z)) =
                    (r.varint(), r.uuid(), r.i32(), r.i32(), r.i32())
                    && Some(uuid) == parse_uuid(&self.meta.uuid)
                {
                    self.model_eid = Some(eid);
                    self.model_pos = Some((
                        f64::from(x) / 32.0,
                        f64::from(y) / 32.0,
                        f64::from(z) / 32.0,
                    ));
                }
            }
            world::id::ENTITY_TELEPORT => {
                if let Ok(tp) = world::EntityTeleport::from_payload(payload)
                    && Some(tp.eid) == self.model_eid
                {
                    self.model_pos = Some((
                        f64::from(tp.x) / 32.0,
                        f64::from(tp.y) / 32.0,
                        f64::from(tp.z) / 32.0,
                    ));
                }
            }
            _ => {}
        }
    }

    /// Jumps to `target` ms. Going back clears the client and plays from the start.
    async fn seek(
        &mut self,
        target: u64,
        writer: &mut FrameWriter<OwnedWriteHalf>,
    ) -> Result<(), String> {
        let target = target.min(self.meta.duration_ms);
        if target < self.clock {
            for name in self.objectives.drain() {
                let mut p = Vec::new();
                p.varint(0x3B);
                p.string(&name);
                p.i8(1);
                writer.queue_packet(&p).map_err(|e| e.to_string())?;
            }
            for name in self.teams.drain() {
                let mut p = Vec::new();
                p.varint(cb::Teams::ID);
                p.string(&name);
                p.i8(1);
                writer.queue_packet(&p).map_err(|e| e.to_string())?;
            }
            let tab: Vec<u128> = self.tab.drain().collect();
            let remove = cb::PlayerListItem {
                action: cb::PlayerListAction::Remove(tab),
            };
            writer
                .queue_packet(&remove.to_payload())
                .map_err(|e| e.to_string())?;
            // A respawn into another dimension and back unloads the whole world.
            for dimension in [if self.dimension == 0 { -1 } else { 0 }, self.dimension] {
                let respawn = cb::Respawn {
                    dimension,
                    difficulty: 2,
                    game_mode: 2,
                    level_type: "flat".into(),
                };
                writer
                    .queue_packet(&respawn.to_payload())
                    .map_err(|e| e.to_string())?;
            }
            self.records = Records::new(self.body);
            // Skip the JoinGame that opens the file: the client already has its world.
            self.records.next();
            self.next = self.records.next();
            self.model_eid = None;
            self.finished = false;
        }
        self.clock = target;
        self.send_due(writer).await
    }

    /// Runs a viewer command; false means the viewer left.
    async fn command(
        &mut self,
        message: &str,
        writer: &mut FrameWriter<OwnedWriteHalf>,
    ) -> Result<bool, String> {
        let message = message.trim_start_matches('/').to_lowercase();
        let mut words = message.split_whitespace();
        let command = words.next().unwrap_or("");
        let arg = words
            .next()
            .and_then(|a| a.trim_end_matches(['s', 'x']).parse::<f64>().ok());
        match command {
            "pause" | "resume" | "p" => {
                self.paused = !self.paused;
                if self.finished && !self.paused {
                    self.paused = true;
                }
            }
            "speed" => match arg.filter(|s| (0.1..=10.0).contains(s)) {
                Some(speed) => self.speed = speed,
                None => self.chat(writer, "§cUsage: /speed <0.1-10>").await?,
            },
            "skip" | "back" => {
                let seconds = arg.unwrap_or(10.0) * if command == "back" { -1.0 } else { 1.0 };
                let target = (self.clock as f64 + seconds * 1000.0).max(0.0) as u64;
                self.seek(target, writer).await?;
            }
            "restart" => {
                self.seek(0, writer).await?;
                self.paused = false;
            }
            "tp" => match self.model_pos {
                Some((x, y, z)) => {
                    writer
                        .send(&host::position(x, y + 2.0, z, 0.0, 30.0))
                        .await
                        .map_err(|e| e.to_string())?;
                }
                None => {
                    self.chat(writer, "§cThe recorder isn't in view yet.")
                        .await?
                }
            },
            "leave" | "quit" | "l" | "lobby" | "hub" => {
                let reason = json!({ "text": "§7You left the replay.\n\n§7Reconnect to JagProx to return to Hypixel." });
                let _ = writer
                    .send(
                        &cb::Disconnect {
                            reason: reason.to_string(),
                        }
                        .to_payload(),
                    )
                    .await;
                return Ok(false);
            }
            "controls" | "help" | "jreplay" | "jreplays" => self.controls(writer).await?,
            _ => {
                self.chat(writer, "§cThat isn't a replay command.").await?;
                self.controls(writer).await?;
            }
        }
        self.action_bar(writer).await?;
        Ok(true)
    }

    async fn chat(
        &self,
        writer: &mut FrameWriter<OwnedWriteHalf>,
        text: &str,
    ) -> Result<(), String> {
        self.chat_json(writer, json!({ "text": format!("{CHAT_PREFIX}{text}") }), 0)
            .await
    }

    async fn chat_json(
        &self,
        writer: &mut FrameWriter<OwnedWriteHalf>,
        json: serde_json::Value,
        position: i8,
    ) -> Result<(), String> {
        let chat = cb::Chat {
            message: json.to_string(),
            position,
        };
        writer
            .send(&chat.to_payload())
            .await
            .map_err(|e| e.to_string())
    }

    async fn intro(&self, writer: &mut FrameWriter<OwnedWriteHalf>) -> Result<(), String> {
        let m = &self.meta;
        let date = chrono::DateTime::from_timestamp_millis(m.started_at)
            .map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
            .unwrap_or_default();
        let map = m
            .map
            .as_deref()
            .map(|m| format!(" on §f{m}§7"))
            .unwrap_or_default();
        self.chat(
            writer,
            &format!(
                "§dReplay §f{} §8» §7{} §8({}){map}, recorded by §f{}§7, {date}",
                self.id, m.game, m.mode, m.recorder
            ),
        )
        .await?;
        if !m.players.is_empty() {
            self.chat(
                writer,
                &format!("§7Players: §f{}", m.players.join("§7, §f")),
            )
            .await?;
        }
        self.controls(writer).await
    }

    async fn controls(&self, writer: &mut FrameWriter<OwnedWriteHalf>) -> Result<(), String> {
        let button = |label: &str, command: &str| {
            json!({
                "text": format!("{label} "),
                "clickEvent": { "action": "run_command", "value": command },
                "hoverEvent": { "action": "show_text", "value": format!("§7{command}") },
            })
        };
        let line = json!({
            "text": CHAT_PREFIX,
            "extra": [
                button("§e[Pause]", "/pause"),
                button("§7[-30s]", "/back 30"),
                button("§7[-10s]", "/back 10"),
                button("§7[+10s]", "/skip 10"),
                button("§7[+30s]", "/skip 30"),
                button("§b[0.5×]", "/speed 0.5"),
                button("§b[1×]", "/speed 1"),
                button("§b[2×]", "/speed 2"),
                button("§b[4×]", "/speed 4"),
                button("§d[TP]", "/tp"),
                button("§6[Restart]", "/restart"),
                button("§c[Leave]", "/leave"),
            ],
        });
        self.chat_json(writer, line, 0).await
    }

    async fn action_bar(&self, writer: &mut FrameWriter<OwnedWriteHalf>) -> Result<(), String> {
        let time = |ms: u64| format!("{}:{:02}", ms / 60_000, ms / 1000 % 60);
        let state = if self.paused { "§e⏸" } else { "§a▶" };
        let text = format!(
            "{state} §f{} §8/ §7{} §8| §f{}× §8| §7/controls",
            time(self.clock),
            time(self.meta.duration_ms),
            self.speed
        );
        self.chat_json(writer, json!({ "text": text }), 2).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip() {
        let meta = Meta {
            recorder: "Tester".into(),
            mode: "bedwars_four_four".into(),
            players: vec!["Notch".into()],
            duration_ms: 90_000,
            ..Meta::default()
        };
        let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
        write_record(&mut out, 0, &[1, 2, 3]);
        write_record(&mut out, 300, &[4; 200]);
        write_record(&mut out, 70_000, &[5]);
        let file = encode_file(&meta, &out.finish().unwrap());
        let (decoded, body) = decode_file(&file).unwrap();
        assert_eq!(decoded, meta);
        let records: Vec<_> = Records::new(body).collect();
        assert_eq!(
            records,
            vec![(0, vec![1, 2, 3]), (300, vec![4; 200]), (70_300, vec![5])]
        );
        assert!(decode_file(b"JPRP\x09").is_none());
    }

    fn sample_file() -> Vec<u8> {
        let meta = Meta {
            recorder: "Tester".into(),
            game: "Bed Wars".into(),
            mode: "bedwars_eight_one".into(),
            duration_ms: 80_000,
            ..Meta::default()
        };
        let join = cb::JoinGame {
            entity_id: host::SPECTATOR_EID,
            game_mode: 2,
            dimension: 0,
            difficulty: 2,
            max_players: 1,
            level_type: "flat".into(),
            reduced_debug_info: false,
        };
        let chat = |text: &str| {
            cb::Chat {
                message: json!({ "text": text }).to_string(),
                position: 0,
            }
            .to_payload()
        };
        let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
        write_record(&mut out, 0, &join.to_payload());
        write_record(&mut out, 0, &chat("early"));
        write_record(&mut out, 80_000, &chat("late"));
        encode_file(&meta, &out.finish().unwrap())
    }

    /// The chat texts in the frames the client got, waiting up to `ms`.
    async fn read_chats(
        reader: &mut mcproto::frame::FrameReader<OwnedReadHalf>,
        until: &str,
    ) -> Vec<String> {
        let mut texts = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            while let Ok(frame) = reader.read_frame().await {
                let payload = frame.payload().unwrap();
                if let Ok(chat) = cb::Chat::from_payload(&payload) {
                    texts.push(chat.message.clone());
                    if chat.message.contains(until) {
                        return;
                    }
                } else if let Ok(kick) = cb::Disconnect::from_payload(&payload) {
                    texts.push(kick.reason);
                    if "disconnect".contains(until) {
                        return;
                    }
                }
            }
        })
        .await;
        texts
    }

    #[tokio::test]
    async fn plays_a_file_and_obeys_skip_and_leave() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (r, w) = stream.into_split();
            serve(
                Connection::new(r, w),
                "Viewer".into(),
                "00000000-0000-0000-0000-000000000001".into(),
                "test".into(),
                sample_file(),
            )
            .await
        });
        let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let (r, w) = stream.into_split();
        let Connection {
            mut reader,
            mut writer,
        } = Connection::new(r, w);
        let login = reader.read_frame().await.unwrap();
        assert_eq!(login.id().unwrap(), 0x02, "login success first");
        let first = reader.read_frame().await.unwrap();
        assert_eq!(first.id().unwrap(), cb::JoinGame::ID);
        let chats = read_chats(&mut reader, "/controls").await;
        assert!(chats.iter().any(|c| c.contains("early")));
        assert!(
            !chats.iter().any(|c| c.contains("late")),
            "not yet: it's at 80 s"
        );

        let say = |text: &str| {
            sb::Chat {
                message: text.into(),
            }
            .to_payload()
        };
        writer.send(&say("/skip 85")).await.unwrap();
        let chats = read_chats(&mut reader, "late").await;
        assert!(chats.iter().any(|c| c.contains("late")), "{chats:?}");

        writer.send(&say("/leave")).await.unwrap();
        let chats = read_chats(&mut reader, "disconnect").await;
        assert!(
            chats.iter().any(|c| c.contains("left the replay")),
            "{chats:?}"
        );
        assert!(server.await.unwrap().is_ok());
    }

    /// Uploads and downloads a sample replay on the live backend with your login.
    /// Run with `cargo test -p jagprox-core live_upload -- --ignored`; prints the
    /// id so it can be deleted on the server afterwards.
    #[tokio::test]
    #[ignore]
    async fn live_upload_and_download() {
        let (jwt, _) = crate::account::load().expect("log in to JagProx first");
        let file = sample_file();
        let id = Backend::new(Some(jwt))
            .upload_replay(file.clone())
            .await
            .unwrap();
        println!("uploaded replay id: {id}");
        assert_eq!(Backend::download_replay(&id).await.unwrap(), file);
    }

    #[test]
    fn particles_and_keepalives_are_not_kept() {
        assert!(!keep(&[0x2A, 1, 2]));
        assert!(!keep(&[0x00, 5]));
        assert!(keep(&[world::id::ENTITY_TELEPORT as u8, 1]));
    }

    #[test]
    fn meta_collects_players_and_the_map() {
        let mut meta = Meta::default();
        let chat = cb::Chat {
            message: json!({ "text": "§aYou are currently playing on §eLighthouse" }).to_string(),
            position: 0,
        };
        note(&mut meta, &chat.to_payload());
        assert_eq!(meta.map.as_deref(), Some("Lighthouse"));
    }
}
