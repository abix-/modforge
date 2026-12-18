//! Authoritative Multiplayer & Dota 2-Style Spectator Architecture (MP 1-3).
//!
//! Pure engine-agnostic client/server replication protocol built directly on
//! `modforge`'s unified `ActionQueue` model:
//! - Server owns 100% of authoritative simulation state.
//! - Clients send ONLY stamped `Action` inputs for their possessed `ActorId`.
//! - Any actor can seamlessly transition between AI control and human control
//!   (and hand back to AI on disconnect).
//! - Dota 2-style Spectators connect with zero playable body, optional
//!   anti-ghosting snapshot delay buffer, and free-cam or follow-any-actor.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

use serde::{Deserialize, Serialize};

use crate::actions::Action;
use crate::actor::ActorId;

/// Whether a connected client controls a live actor or spectates read-only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientRole {
    Player { actor_id: ActorId },
    Spectator { follow_actor: Option<ActorId>, delay_ticks: u64 },
}

/// Compact replicated actor state sent from server to client within interest radius.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplicatedActor {
    pub actor_id: ActorId,
    pub name: String,
    pub pos: [f32; 3],
    pub facing_rad: f32,
    pub health: f32,
    pub max_health: f32,
    pub human_controlled: bool,
}

/// Authoritative world tick snapshot broadcast by the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub seed: u64,
    pub day: u32,
    pub actors: Vec<ReplicatedActor>,
}

/// Public lobby/server browser advertisement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerLobbyInfo {
    pub server_name: String,
    pub address: String,
    pub player_count: usize,
    pub max_players: usize,
    pub spectator_count: usize,
    pub allow_spectators: bool,
    pub seed: u64,
    #[serde(default)]
    pub mod_set_hash: u64,
    #[serde(default)]
    pub workshop_ids: Vec<u64>,
}

/// Packet sent from client -> authoritative server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClientPacket {
    JoinPlayer {
        player_name: String,
        requested_actor: Option<ActorId>,
        #[serde(default)]
        mod_set_hash: u64,
    },
    JoinSpectator {
        viewer_name: String,
        delay_ticks: u64,
        #[serde(default)]
        mod_set_hash: u64,
    },
    InputBatch { tick: u64, actor_id: ActorId, actions: Vec<Action> },
    SpectatorFollow { actor_id: Option<ActorId> },
    /// Rev 7: Live multiplayer comlink chat over TCP.
    ChatMessage { channel: u32, text: String },
    /// Rev 7: Request live ServerLobbyInfo before joining.
    QueryLobby,
    Disconnect,
}

/// Compact delta-compressed snapshot containing only changed/added/removed actors
/// relative to a client's last received baseline snapshot (5-10x bandwidth reduction).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldSnapshotDelta {
    pub tick: u64,
    pub base_tick: u64,
    pub seed: u64,
    pub day: u32,
    pub changed_actors: Vec<ReplicatedActor>,
    pub removed_actor_ids: Vec<ActorId>,
}

impl WorldSnapshot {
    /// Apply a `WorldSnapshotDelta` onto this baseline snapshot in place.
    pub fn apply_delta(&mut self, delta: &WorldSnapshotDelta) {
        self.tick = delta.tick;
        self.seed = delta.seed;
        self.day = delta.day;
        if !delta.removed_actor_ids.is_empty() {
            self.actors.retain(|a| !delta.removed_actor_ids.contains(&a.actor_id));
        }
        for updated in &delta.changed_actors {
            if let Some(existing) = self.actors.iter_mut().find(|a| a.actor_id == updated.actor_id) {
                *existing = updated.clone();
            } else {
                self.actors.push(updated.clone());
            }
        }
    }
}

/// Packet sent from authoritative server -> client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServerPacket {
    Welcome { client_id: u64, role: ClientRole, server_tick: u64 },
    Snapshot(WorldSnapshot),
    DeltaSnapshot(WorldSnapshotDelta),
    ChatBroadcast { from: String, channel: u32, text: String, tick: u64 },
    LobbyInfo(ServerLobbyInfo),
    Rejected { reason: String },
}

/// Connected client session tracked by the authoritative server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientSession {
    pub client_id: u64,
    pub display_name: String,
    pub role: ClientRole,
}

/// Authoritative server session registry, actor-possession router, and
/// Dota 2-style delayed spectator snapshot ring buffer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MultiplayerServer {
    pub next_client_id: u64,
    pub max_players: usize,
    pub allow_spectators: bool,
    pub clients: BTreeMap<u64, ClientSession>,
    /// Maps possessed `ActorId` -> owning `client_id` (absent = AI controlled!).
    pub possessed_actors: BTreeMap<u64, u64>,
    /// Ring buffer of recent authoritative snapshots for delayed spectator feeds.
    pub spectator_buffer: VecDeque<WorldSnapshot>,
    pub max_buffer_ticks: usize,
    /// Deterministic mod-set hash required for joining clients (`0` = vanilla / any).
    #[serde(default)]
    pub expected_mod_hash: u64,
}

impl MultiplayerServer {
    pub fn new(max_players: usize, allow_spectators: bool, max_buffer_ticks: usize) -> Self {
        Self {
            next_client_id: 0,
            max_players: max_players.max(1),
            allow_spectators,
            clients: BTreeMap::new(),
            possessed_actors: BTreeMap::new(),
            spectator_buffer: VecDeque::new(),
            max_buffer_ticks: max_buffer_ticks.max(16),
            expected_mod_hash: 0,
        }
    }

    pub fn set_expected_mod_hash(&mut self, hash: u64) {
        self.expected_mod_hash = hash;
    }

    /// Reject joining clients whose enabled mod set does not match the server's.
    pub fn validate_mod_hash(&self, client_hash: u64) -> Result<(), ServerPacket> {
        if self.expected_mod_hash == 0 || self.expected_mod_hash == client_hash {
            Ok(())
        } else {
            Err(ServerPacket::Rejected {
                reason: format!(
                    "mod mismatch: server {:016x} != client {:016x}",
                    self.expected_mod_hash, client_hash
                ),
            })
        }
    }

    pub fn player_count(&self) -> usize {
        self.clients
            .values()
            .filter(|c| matches!(c.role, ClientRole::Player { .. }))
            .count()
    }

    pub fn spectator_count(&self) -> usize {
        self.clients
            .values()
            .filter(|c| matches!(c.role, ClientRole::Spectator { .. }))
            .count()
    }

    /// Connect a player and seamlessly possess `actor_id` (fails if already possessed or full).
    pub fn join_player(&mut self, display_name: &str, actor_id: ActorId, server_tick: u64) -> ServerPacket {
        if self.player_count() >= self.max_players {
            return ServerPacket::Rejected { reason: "server full".to_string() };
        }
        if self.possessed_actors.contains_key(&actor_id.0) {
            return ServerPacket::Rejected { reason: "actor already controlled by another player".to_string() };
        }
        self.next_client_id += 1;
        let cid = self.next_client_id;
        let role = ClientRole::Player { actor_id };
        self.clients.insert(
            cid,
            ClientSession {
                client_id: cid,
                display_name: display_name.to_string(),
                role: role.clone(),
            },
        );
        self.possessed_actors.insert(actor_id.0, cid);
        ServerPacket::Welcome { client_id: cid, role, server_tick }
    }

    /// Connect a read-only Dota 2-style spectator (zero playable body).
    pub fn join_spectator(&mut self, viewer_name: &str, delay_ticks: u64, server_tick: u64) -> ServerPacket {
        if !self.allow_spectators {
            return ServerPacket::Rejected { reason: "spectating disabled on this server".to_string() };
        }
        self.next_client_id += 1;
        let cid = self.next_client_id;
        let role = ClientRole::Spectator { follow_actor: None, delay_ticks };
        self.clients.insert(
            cid,
            ClientSession {
                client_id: cid,
                display_name: viewer_name.to_string(),
                role: role.clone(),
            },
        );
        ServerPacket::Welcome { client_id: cid, role, server_tick }
    }

    /// Disconnect a client: if they controlled an actor, seamlessly return it to AI!
    pub fn disconnect(&mut self, client_id: u64) -> Option<ActorId> {
        let session = self.clients.remove(&client_id)?;
        if let ClientRole::Player { actor_id } = session.role {
            self.possessed_actors.remove(&actor_id.0);
            Some(actor_id)
        } else {
            None
        }
    }

    /// Returns true if `actor_id` is currently controlled by a connected human player
    /// (so local AI skips thinking for them).
    /// Change the controlled body without creating a new session or
    /// displacing another person. Update both directions together.
    pub fn control(&mut self, client: u64, next: ActorId) -> bool {
        let Some(session) = self.clients.get_mut(&client) else { return false };
        let ClientRole::Player { actor_id } = &mut session.role else { return false };
        if self.possessed_actors.get(&actor_id.0) != Some(&client) { return false; }
        if *actor_id == next { return true; }
        if self.possessed_actors.contains_key(&next.0) { return false; }
        self.possessed_actors.remove(&actor_id.0);
        *actor_id = next;
        self.possessed_actors.insert(next.0, client);
        true
    }

    pub fn is_human_controlled(&self, actor_id: ActorId) -> bool {
        self.possessed_actors.contains_key(&actor_id.0)
    }

    pub fn active_player_count(&self) -> usize {
        self.clients
            .values()
            .filter(|c| matches!(c.role, ClientRole::Player { .. }))
            .count()
    }

    pub fn active_spectator_count(&self) -> usize {
        self.clients
            .values()
            .filter(|c| matches!(c.role, ClientRole::Spectator { .. }))
            .count()
    }

    /// Record an authoritative tick snapshot into the spectator ring buffer.
    pub fn record_snapshot(&mut self, snapshot: WorldSnapshot) {
        self.spectator_buffer.push_back(snapshot);
        while self.spectator_buffer.len() > self.max_buffer_ticks {
            self.spectator_buffer.pop_front();
        }
    }

    /// Fetch the appropriate interest-filtered snapshot for a client:
    /// - Players receive the live snapshot filtered to `interest_radius` around their actor.
    /// - Spectators receive the delayed anti-ghosting snapshot (full world visibility).
    pub fn snapshot_for_client(&self, client_id: u64, interest_radius: f32) -> Option<WorldSnapshot> {
        let session = self.clients.get(&client_id)?;
        match session.role {
            ClientRole::Player { actor_id } => {
                let latest = self.spectator_buffer.back()?;
                let my_pos = latest.actors.iter().find(|a| a.actor_id == actor_id).map(|a| a.pos);
                let r_sq = interest_radius * interest_radius;
                let actors = latest
                    .actors
                    .iter()
                    .filter(|a| {
                        a.actor_id == actor_id
                            || my_pos.is_none_or(|p| {
                                let dx = a.pos[0] - p[0];
                                let dz = a.pos[2] - p[2];
                                dx * dx + dz * dz <= r_sq
                            })
                    })
                    .cloned()
                    .collect();
                Some(WorldSnapshot {
                    tick: latest.tick,
                    seed: latest.seed,
                    day: latest.day,
                    actors,
                })
            }
            ClientRole::Spectator { delay_ticks, .. } => {
                let latest_tick = self.spectator_buffer.back()?.tick;
                let target_tick = latest_tick.saturating_sub(delay_ticks);
                self.spectator_buffer
                    .iter()
                    .rev()
                    .find(|s| s.tick <= target_tick)
                    .cloned()
                    .or_else(|| self.spectator_buffer.front().cloned())
            }
        }
    }
    /// Compute a delta-compressed `ServerPacket::DeltaSnapshot` against `prev`
    /// (sending only actors whose position/facing/health changed or left interest),
    /// falling back to a full `ServerPacket::Snapshot` when `prev` is `None`.
    pub fn delta_snapshot_for_client(
        &self,
        client_id: u64,
        interest_radius: f32,
        prev: Option<&WorldSnapshot>,
    ) -> Option<(ServerPacket, WorldSnapshot)> {
        let current = self.snapshot_for_client(client_id, interest_radius)?;
        let Some(base) = prev else {
            return Some((ServerPacket::Snapshot(current.clone()), current));
        };
        let mut changed_actors = Vec::new();
        for cur in &current.actors {
            let differs = match base.actors.iter().find(|a| a.actor_id == cur.actor_id) {
                None => true,
                Some(old) => {
                    let dp = (cur.pos[0] - old.pos[0]).abs()
                        + (cur.pos[1] - old.pos[1]).abs()
                        + (cur.pos[2] - old.pos[2]).abs();
                    dp > 0.02
                        || (cur.facing_rad - old.facing_rad).abs() > 0.02
                        || (cur.health - old.health).abs() > 0.1
                        || cur.human_controlled != old.human_controlled
                }
            };
            if differs {
                changed_actors.push(cur.clone());
            }
        }
        let removed_actor_ids: Vec<ActorId> = base
            .actors
            .iter()
            .filter(|old| !current.actors.iter().any(|c| c.actor_id == old.actor_id))
            .map(|old| old.actor_id)
            .collect();
        let delta = WorldSnapshotDelta {
            tick: current.tick,
            base_tick: base.tick,
            seed: current.seed,
            day: current.day,
            changed_actors,
            removed_actor_ids,
        };
        Some((ServerPacket::DeltaSnapshot(delta), current))
    }
}

/// Engine-agnostic packet transport for authoritative servers (implemented by
/// TCP [`NetServer`] and Steamworks SDR `SteamServerTransport`).
pub trait ServerTransport: Send {
    fn poll(&mut self) -> (Vec<(u64, ClientPacket)>, Vec<u64>);
    fn send_to(&mut self, conn_id: u64, packet: &ServerPacket) -> bool;
}

/// Engine-agnostic packet transport for remote clients (implemented by TCP
/// [`NetClient`] and Steamworks SDR `SteamClientTransport`).
pub trait ClientTransport: Send {
    fn poll(&mut self) -> Vec<ServerPacket>;
    fn send(&mut self, packet: &ClientPacket) -> io::Result<()>;
}

/// Non-blocking newline-delimited JSON TCP server transport (MP 1).
pub struct NetServer {
    listener: TcpListener,
    next_conn_id: u64,
    conns: BTreeMap<u64, (TcpStream, String)>,
}

impl NetServer {
    pub fn bind(addr: &str) -> io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            next_conn_id: 0,
            conns: BTreeMap::new(),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Accept new TCP clients and poll all incoming newline-delimited `ClientPacket`s.
    /// Returns `(packets, disconnected_conn_ids)`.
    pub fn poll(&mut self) -> (Vec<(u64, ClientPacket)>, Vec<u64>) {
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(true);
                    let _ = stream.set_nodelay(true);
                    self.next_conn_id += 1;
                    self.conns.insert(self.next_conn_id, (stream, String::new()));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        let mut packets = Vec::new();
        let mut disconnected = Vec::new();
        let mut buf = [0u8; 4096];

        for (&cid, (stream, line_buf)) in &mut self.conns {
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => {
                        disconnected.push(cid);
                        break;
                    }
                    Ok(n) => {
                        line_buf.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(pos) = line_buf.find('\n') {
                            let line = line_buf[..pos].trim().to_string();
                            line_buf.drain(..=pos);
                            if !line.is_empty()
                                && let Ok(pkt) = serde_json::from_str::<ClientPacket>(&line)
                            {
                                packets.push((cid, pkt));
                            }
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(_) => {
                        disconnected.push(cid);
                        break;
                    }
                }
            }
        }

        for cid in &disconnected {
            self.conns.remove(cid);
        }
        (packets, disconnected)
    }

    /// Send a `ServerPacket` to a connected client by `conn_id`.
    pub fn send_to(&mut self, conn_id: u64, packet: &ServerPacket) -> bool {
        let Some((stream, _)) = self.conns.get_mut(&conn_id) else {
            return false;
        };
        let Ok(mut line) = serde_json::to_string(packet) else {
            return false;
        };
        line.push('\n');
        stream.write_all(line.as_bytes()).is_ok()
    }
}

impl ServerTransport for NetServer {
    fn poll(&mut self) -> (Vec<(u64, ClientPacket)>, Vec<u64>) {
        NetServer::poll(self)
    }

    fn send_to(&mut self, conn_id: u64, packet: &ServerPacket) -> bool {
        NetServer::send_to(self, conn_id, packet)
    }
}

/// Non-blocking newline-delimited JSON TCP client transport (MP 1).
pub struct NetClient {
    stream: TcpStream,
    line_buf: String,
}

impl NetClient {
    pub fn connect(addr: &str) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            line_buf: String::new(),
        })
    }

    pub fn send(&mut self, packet: &ClientPacket) -> io::Result<()> {
        let mut line = serde_json::to_string(packet)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        line.push('\n');
        self.stream.write_all(line.as_bytes())
    }

    pub fn poll(&mut self) -> Vec<ServerPacket> {
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    self.line_buf.push_str(&String::from_utf8_lossy(&buf[..n]));
                    while let Some(pos) = self.line_buf.find('\n') {
                        let line = self.line_buf[..pos].trim().to_string();
                        self.line_buf.drain(..=pos);
                        if !line.is_empty()
                            && let Ok(pkt) = serde_json::from_str::<ServerPacket>(&line)
                        {
                            out.push(pkt);
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        out
    }
}

impl ClientTransport for NetClient {
    fn poll(&mut self) -> Vec<ServerPacket> {
        NetClient::poll(self)
    }

    fn send(&mut self, packet: &ClientPacket) -> io::Result<()> {
        NetClient::send(self, packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoritative_possession_disconnect_and_delayed_spectator_work_dry() {
        let mut srv = MultiplayerServer::new(16, true, 120);
        let p1 = srv.join_player("Neon", ActorId(1), 100);
        assert!(matches!(p1, ServerPacket::Welcome { client_id: 1, .. }));
        assert!(srv.is_human_controlled(ActorId(1)));

        // Duplicate possession of same actor is rejected!
        let dup = srv.join_player("Intruder", ActorId(1), 100);
        assert!(matches!(dup, ServerPacket::Rejected { .. }));

        // Dota 2-style spectator joins with 30-tick anti-ghosting delay.
        let spec = srv.join_spectator("Caster", 30, 100);
        assert!(matches!(spec, ServerPacket::Welcome { client_id: 2, .. }));
        assert_eq!(srv.player_count(), 1);
        assert_eq!(srv.spectator_count(), 1);

        for t in 100..=140 {
            srv.record_snapshot(WorldSnapshot {
                tick: t,
                seed: 42,
                day: 1,
                actors: vec![
                    ReplicatedActor {
                        actor_id: ActorId(1),
                        name: "Neon".into(),
                        pos: [0.0, 0.0, 0.0],
                        facing_rad: 0.0,
                        health: 100.0,
                        max_health: 100.0,
                        human_controlled: true,
                    },
                    ReplicatedActor {
                        actor_id: ActorId(99),
                        name: "FarNpc".into(),
                        pos: [500.0, 0.0, 500.0],
                        facing_rad: 0.0,
                        health: 100.0,
                        max_health: 100.0,
                        human_controlled: false,
                    },
                ],
            });
        }

        // Player gets live tick 140, interest-culled (cannot see FarNpc 500m away -> anti-wallhack!).
        let player_snap = srv.snapshot_for_client(1, 100.0).unwrap();
        assert_eq!(player_snap.tick, 140);
        assert_eq!(player_snap.actors.len(), 1);

        // Spectator gets delayed tick 110 (anti-ghosting!) with full world visibility (2 actors).
        let spec_snap = srv.snapshot_for_client(2, 100.0).unwrap();
        assert_eq!(spec_snap.tick, 110);
        assert_eq!(spec_snap.actors.len(), 2);

        // On disconnect, ActorId(1) seamlessly returns to AI control!
        assert_eq!(srv.disconnect(1), Some(ActorId(1)));
        assert!(!srv.is_human_controlled(ActorId(1)));
    }

    #[test]
    fn tcp_net_server_and_client_exchange_packets_over_loopback() {
        let mut net_srv = NetServer::bind("127.0.0.1:0").expect("bind loopback");
        let addr = net_srv.local_addr().unwrap().to_string();

        let mut client = NetClient::connect(&addr).expect("connect loopback");
        client
            .send(&ClientPacket::JoinPlayer {
                player_name: "RemoteNeon".into(),
                requested_actor: Some(ActorId(7)),
                mod_set_hash: 0,
            })
            .expect("send join");

        let mut received_join = None;
        for _ in 0..20 {
            let (pkts, _) = net_srv.poll();
            if let Some(first) = pkts.into_iter().next() {
                received_join = Some(first);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (conn_id, pkt) = received_join.expect("server received join");
        assert!(matches!(pkt, ClientPacket::JoinPlayer { .. }));

        assert!(net_srv.send_to(
            conn_id,
            &ServerPacket::Welcome {
                client_id: conn_id,
                role: ClientRole::Player { actor_id: ActorId(7) },
                server_tick: 42,
            },
        ));

        let mut welcome = None;
        for _ in 0..20 {
            let pkts = client.poll();
            if let Some(first) = pkts.into_iter().next() {
                welcome = Some(first);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(welcome, Some(ServerPacket::Welcome { server_tick: 42, .. })));
    }

    #[test]
    fn mod_hash_validation_and_transport_traits_work() {
        let mut srv = MultiplayerServer::new(8, true, 64);
        assert!(srv.validate_mod_hash(0).is_ok());
        assert!(srv.validate_mod_hash(0xdeadbeef).is_ok());

        srv.set_expected_mod_hash(0x1234_5678_9abc_def0);
        assert!(srv.validate_mod_hash(0x1234_5678_9abc_def0).is_ok());
        assert!(matches!(
            srv.validate_mod_hash(0),
            Err(ServerPacket::Rejected { .. })
        ));

        let tcp_srv = NetServer::bind("127.0.0.1:0").expect("bind loopback");
        let addr = tcp_srv.local_addr().unwrap().to_string();
        let mut boxed_srv: Box<dyn ServerTransport> = Box::new(tcp_srv);
        let mut boxed_cli: Box<dyn ClientTransport> =
            Box::new(NetClient::connect(&addr).expect("connect loopback"));

        boxed_cli
            .send(&ClientPacket::JoinPlayer {
                player_name: "Modded".into(),
                requested_actor: None,
                mod_set_hash: 0x1234_5678_9abc_def0,
            })
            .expect("send via trait");

        let mut got = None;
        for _ in 0..20 {
            let (pkts, _) = boxed_srv.poll();
            if let Some(first) = pkts.into_iter().next() {
                got = Some(first);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(
            got,
            Some((_, ClientPacket::JoinPlayer { mod_set_hash: 0x1234_5678_9abc_def0, .. }))
        ));
    }
}
