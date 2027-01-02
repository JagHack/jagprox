//! The spectator side: bridge a freshly-logged-in Minecraft client onto a
//! broadcaster's feed over the relay, instead of to Hypixel.
//!
//! The client has already completed login with our proxy (online-mode verified).
//! We dial the rendezvous server, ask to join the target, and on approval open a
//! relay and log in to the broadcaster's host as a client. The host answers with
//! compression + login success + the world; we finish our own client's login with
//! the same compression and then forward frames both ways. The two sides share the
//! same compression setting, so frames pass through without being re-encoded.

use std::collections::HashSet;
use std::time::Duration;

use mcproto::conn::{self, Connection};
use mcproto::frame::{Frame, FrameReader, FrameWriter};
use mcproto::packets::{Packet, clientbound as cb};
use serde_json::json;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::Mutex;

use super::compass::{self, ClientMsg, ServerMsg};
use super::host;
use crate::log::log;
use crate::proxy::CHAT_PREFIX;

type ClientConn = Connection<OwnedReadHalf, OwnedWriteHalf>;

/// How the rendezvous server words a `/bc deny` (`crates/compass`).
const DECLINED: &str = "the broadcaster declined";
/// How often `/follow` checks whether the player is live.
const RETRY: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 5000 });
/// A Minecraft connection is dead after this long without a packet.
const CLIENT_TIMEOUT: Duration = Duration::from_secs(30);

/// Bridges `client` to `target`'s broadcast. `client` is already past login on our
/// side. On failure the client is kicked with `reason`. Spectate mode is one-shot,
/// so the kick says that reconnecting returns to Hypixel.
pub async fn run(
    mut client: ClientConn,
    name: String,
    client_uuid: String,
    target: String,
    compass_addr: String,
) -> Result<(), String> {
    macro_rules! kick {
        ($reason:expr) => {{
            let reason = format!("{}\n\n§7Reconnect to JagProx to return to Hypixel.", $reason);
            let _ = conn::login_disconnect(&mut client, &json!({ "text": reason }).to_string()).await;
            return Err(reason);
        }};
    }

    // Ask the rendezvous server to join the target, and wait for approval.
    let token = match request_join(&compass_addr, &target, &name).await {
        Ok(token) => token,
        Err(e) => kick!(format!("§cCouldn't start spectating {target}: {e}")),
    };

    let (host, compression) = match connect_host(&compass_addr, &token, &target, &name).await {
        Ok(host) => host,
        Err(e) => kick!(e),
    };

    // Finish our own client's login with the same compression as the host, then the
    // two sides match and frames forward byte-for-byte.
    if let Some(threshold) = compression
        && let Err(e) = conn::server_set_compression(&mut client, threshold).await
    {
        kick!(format!("§cBroadcast setup failed: {e}"));
    }
    if let Err(e) = conn::server_login_success(&mut client, &client_uuid, &name).await {
        kick!(format!("§cBroadcast setup failed: {e}"));
    }
    log(format!("{name} is now spectating {target}."));

    // Forward frames both ways until either side closes.
    let Connection {
        reader: client_r,
        writer: client_w,
    } = client;
    let Connection {
        reader: host_r,
        writer: host_w,
    } = host;
    // Polled in place, not spawned, so both stop when this connection is aborted.
    tokio::select! {
        _ = forward(host_r, client_w) => {}
        _ = forward(client_r, host_w) => {}
    }
    log(format!("{name} stopped spectating {target}."));
    Ok(())
}

/// Opens the relay and logs in to the broadcaster's host as a client (offline: no
/// encryption). Returns the connection and its compression threshold.
async fn connect_host(
    addr: &str,
    token: &str,
    target: &str,
    name: &str,
) -> Result<(ClientConn, Option<i32>), String> {
    let relay = compass::open_relay(addr, token)
        .await
        .map_err(|e| format!("§cCouldn't connect to {target}'s broadcast: {e}"))?;
    let (rr, rw) = relay.into_split();
    let mut host = Connection::new(rr, rw);
    let login = conn::client_login(&mut host, "broadcast", 0, name, |_hash| async {
        Err("the broadcast host unexpectedly asked for encryption".to_string())
    })
    .await
    .map_err(|e| match e {
        mcproto::Error::Disconnected(reason) => reason,
        e => format!("§cBroadcast login failed: {e}"),
    })?;
    Ok((host, login.compression))
}

/// Like [`run`], but for `/follow`: waits until `target` is live, and when their
/// broadcast ends or drops us (a new game, a relog), joins again on the same client
/// connection. Ends when the client leaves or the broadcaster declines.
pub async fn follow(
    mut client: ClientConn,
    name: String,
    client_uuid: String,
    target: String,
    compass_addr: String,
) -> Result<(), String> {
    conn::server_set_compression(&mut client, host::COMPRESSION)
        .await
        .map_err(|e| e.to_string())?;
    conn::server_login_success(&mut client, &client_uuid, &name)
        .await
        .map_err(|e| e.to_string())?;
    log(format!("{name} is now following {target}."));
    let Connection { mut reader, writer } = client;
    // Where the client's packets go; empty between two broadcasts.
    let to_host = Mutex::new(None);
    let from_client = async {
        while let Ok(frame) = reader.read_frame().await {
            if let Some(host) = to_host.lock().await.as_mut() {
                // A failed write means the host is gone, which the other side notices.
                let _ = send_frame(host, &frame).await;
            }
        }
    };
    let mut follower = Follower {
        writer,
        target: target.clone(),
        keep_alive_id: 1,
        tab: HashSet::new(),
    };
    let result = tokio::select! {
        _ = from_client => Ok(()),
        r = follower.run(&name, &compass_addr, &to_host) => r,
    };
    log(format!("{name} stopped following {target}."));
    result
}

type HostWriter = FrameWriter<OwnedWriteHalf>;

struct Follower {
    writer: FrameWriter<OwnedWriteHalf>,
    target: String,
    keep_alive_id: i32,
    /// Tab entries the client holds: unlike the world, a new JoinGame keeps them.
    tab: HashSet<u128>,
}

impl Follower {
    async fn run(
        &mut self,
        name: &str,
        addr: &str,
        to_host: &Mutex<Option<HostWriter>>,
    ) -> Result<(), String> {
        // An empty world to wait in.
        let join = cb::JoinGame {
            entity_id: host::SPECTATOR_EID,
            game_mode: 2,
            dimension: 0,
            difficulty: 2,
            max_players: 1,
            level_type: "flat".into(),
            reduced_debug_info: false,
        };
        self.send(&join.to_payload()).await?;
        self.send(&host::abilities()).await?;
        self.send(&host::position(0.0, 100.0, 0.0, 0.0, 0.0))
            .await?;

        let mut told = String::new();
        loop {
            let target = self.target.clone();
            let attempt = async {
                let token = request_join(addr, &target, name).await?;
                connect_host(addr, &token, &target, name).await
            };
            let pause = match self.keeping_alive(attempt).await? {
                Ok((host, _)) => {
                    told.clear();
                    *to_host.lock().await = Some(host.writer);
                    self.watch(host.reader).await?;
                    *to_host.lock().await = None;
                    self.chat(&format!("§7Lost §f{target}§7's broadcast, rejoining…"))
                        .await?;
                    Duration::from_secs(1)
                }
                Err(reason) if reason == DECLINED => {
                    let reason = format!(
                        "§c{target} declined.\n\n§7Reconnect to JagProx to return to Hypixel."
                    );
                    let packet = cb::Disconnect {
                        reason: json!({ "text": reason }).to_string(),
                    };
                    self.send(&packet.to_payload()).await?;
                    return Err(reason);
                }
                Err(reason) => {
                    if told != reason {
                        self.chat(&format!(
                            "§7Waiting for §f{target}§7: {reason}§7. You'll join as soon as you can. Disconnect to stop."
                        ))
                        .await?;
                        told = reason;
                    }
                    RETRY
                }
            };
            self.keeping_alive(tokio::time::sleep(pause)).await?;
        }
    }

    /// Shows the client one broadcast until it ends. Fails only if the client left.
    async fn watch(&mut self, mut host: FrameReader<OwnedReadHalf>) -> Result<(), String> {
        if !self.tab.is_empty() {
            let old = self.tab.drain().collect();
            let packet = cb::PlayerListItem {
                action: cb::PlayerListAction::Remove(old),
            };
            self.send(&packet.to_payload()).await?;
        }
        // The host sends a keep-alive every 10 s, so silence means it's gone.
        while let Ok(Ok(frame)) = tokio::time::timeout(CLIENT_TIMEOUT, host.read_frame()).await {
            if frame.id().ok() == Some(cb::PlayerListItem::ID)
                && let Ok(payload) = frame.payload()
                && let Ok(item) = cb::PlayerListItem::from_payload(&payload)
            {
                match item.action {
                    cb::PlayerListAction::Add(players) => {
                        self.tab.extend(players.iter().map(|p| p.uuid));
                    }
                    cb::PlayerListAction::Remove(ids) => {
                        self.tab.retain(|id| !ids.contains(id));
                    }
                    _ => {}
                }
            }
            send_frame(&mut self.writer, &frame)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Waits for `task` without the client timing out. Fails only if the client left.
    async fn keeping_alive<T>(&mut self, task: impl Future<Output = T>) -> Result<T, String> {
        let mut task = std::pin::pin!(task);
        loop {
            match tokio::time::timeout(Duration::from_secs(10), &mut task).await {
                Ok(done) => return Ok(done),
                Err(_) => {
                    self.keep_alive_id = self.keep_alive_id.wrapping_add(1);
                    self.send(&host::keep_alive(self.keep_alive_id)).await?;
                }
            }
        }
    }

    async fn chat(&mut self, text: &str) -> Result<(), String> {
        let packet = cb::Chat {
            message: json!({ "text": format!("{CHAT_PREFIX}{text}") }).to_string(),
            position: 0,
        };
        self.send(&packet.to_payload()).await
    }

    async fn send(&mut self, payload: &[u8]) -> Result<(), String> {
        self.writer.send(payload).await.map_err(|e| e.to_string())
    }
}

async fn send_frame(to: &mut FrameWriter<OwnedWriteHalf>, frame: &Frame) -> mcproto::Result<()> {
    to.queue_frame(frame)?;
    to.flush().await
}

/// Connects to the rendezvous server, requests to join `target`, and returns the
/// relay token once the broadcaster approves.
async fn request_join(addr: &str, target: &str, from: &str) -> Result<String, String> {
    let stream = compass::connect(addr).await.map_err(|e| e.to_string())?;
    let (mut read, mut write) = stream.into_split();
    compass::write_msg(
        &mut write,
        &ClientMsg::Join {
            target: target.to_string(),
            from: from.to_string(),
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
            ServerMsg::StartRelay {
                token, host: false, ..
            } => return Ok(token),
            ServerMsg::StartRelay { host: true, .. } => {}
            ServerMsg::Denied { reason } => return Err(reason),
            ServerMsg::Error { msg } => return Err(msg),
            _ => continue,
        }
    }
}

/// Forwards raw frames from one side to the other until the source closes.
async fn forward(mut from: FrameReader<OwnedReadHalf>, mut to: FrameWriter<OwnedWriteHalf>) {
    while let Ok(frame) = from.read_frame().await {
        if send_frame(&mut to, &frame).await.is_err() {
            break;
        }
    }
}
