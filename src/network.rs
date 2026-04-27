use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::simulation::{Attack, DamageColor, DamageEvent, Input, SimEvent};
use crate::simulation::Npc;
use crate::world::{Player, Players, Vec2};

pub struct Client {
    pub conn_id: u64,
    pub player_id: Option<u32>,
    pub tx: mpsc::UnboundedSender<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum ClientMsg {
    #[serde(rename = "input")]
    Input { id: u32, seq: u32, dir: Dir },

    #[serde(rename = "attack")]
    Attack { id: u32, target_id: u32 },
}

#[derive(Debug, Deserialize)]
struct Dir {
    x: f32,
    y: f32,
}

#[derive(Debug, Serialize)]
struct ServerStateMsg {
    #[serde(rename = "type")]
    msg_type: &'static str,
    tick: u64,
    players: Vec<PlayerState>,
    npcs: Vec<NpcState>,
    damage_events: Vec<DamageEventState>,
}

#[derive(Debug, Serialize)]
struct DamageEventState {
    is_npc: bool,
    entity_id: u32,
    x: f32,
    y: f32,
    amount: i32,
    color: &'static str,
}

#[derive(Debug, Serialize)]
struct PlayerState {
    id: u32,
    x: f32,
    y: f32,
    last_seq: u32,
    hp: i32,
}

#[derive(Debug, Serialize)]
struct NpcState {
    id: u32,
    x: f32,
    y: f32,
    hp: i32,
    attack_target_id: Option<u32>,
}

pub async fn run_listener(bind: &str, input_tx: mpsc::UnboundedSender<SimEvent>, client_tx: mpsc::UnboundedSender<Client>) -> std::io::Result<()> {
    let listener = TcpListener::bind(bind).await?;
    let mut next_conn_id: u64 = 1;

    loop {
        let Ok((stream, _addr)) = listener.accept().await else {
            continue;
        };

        let (state_tx, state_rx) = mpsc::unbounded_channel::<String>();
        let conn_id = next_conn_id;
        next_conn_id = next_conn_id.wrapping_add(1);

        let _ = client_tx.send(Client { conn_id, player_id: None, tx: state_tx });

        let input_tx_clone = input_tx.clone();
        tokio::spawn(handle_connection(stream, conn_id, input_tx_clone, state_rx));
    }
}

async fn handle_connection(
    stream: TcpStream,
    conn_id: u64,
    input_tx: mpsc::UnboundedSender<SimEvent>,
    mut state_rx: mpsc::UnboundedReceiver<String>,
) {
    let ws_stream = match tokio_tungstenite::accept_async(stream).await {
        Ok(ws) => ws,
        Err(_) => return,
    };

    let (mut ws_write, mut ws_read) = ws_stream.split();

    loop {
        tokio::select! {
            read = ws_read.next() => {
                let Some(msg) = read else { break; };
                let Ok(msg) = msg else { break; };
                match msg {
                    Message::Text(txt) => {
                        if let Ok(parsed) = serde_json::from_str::<ClientMsg>(&txt) {
                            match parsed {
                                ClientMsg::Input { id, seq, dir } => {
                                    let _ = input_tx.send(SimEvent::Input(Input {
                                        id,
                                        seq,
                                        dir: Vec2 { x: dir.x, y: dir.y },
                                        conn_id,
                                    }));
                                }
                                ClientMsg::Attack { id, target_id } => {
                                    let _ = input_tx.send(SimEvent::Attack(Attack {
                                        id,
                                        target_id,
                                        conn_id,
                                    }));
                                }
                            }
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            outbound = state_rx.recv() => {
                let Some(txt) = outbound else { break; };
                if ws_write.send(Message::Text(txt)).await.is_err() {
                    break;
                }
            }
        }
    }
}

pub fn mark_client_player_id(clients: &mut [Client], conn_id: u64, player_id: u32) {
    if let Some(client) = clients.iter_mut().find(|c| c.conn_id == conn_id) {
        client.player_id = Some(player_id);
    }
}

pub fn broadcast_interest(
    clients: &mut Vec<Client>,
    players: &Players,
    npcs: &[Npc],
    radius: f32,
    tick: u64,
    damage_events: &[DamageEvent],
) {
    let radius_sq = radius * radius;

    clients.retain(|c| {
        let Some(pid) = c.player_id else {
            let snapshot = ServerStateMsg { msg_type: "state", tick, players: Vec::new(), npcs: Vec::new(), damage_events: Vec::new() };
            let Ok(payload) = serde_json::to_string(&snapshot) else { return true; };
            return c.tx.send(payload).is_ok();
        };
        let Some(center) = players.get(&pid) else {
            let snapshot = ServerStateMsg { msg_type: "state", tick, players: Vec::new(), npcs: Vec::new(), damage_events: Vec::new() };
            let Ok(payload) = serde_json::to_string(&snapshot) else { return true; };
            return c.tx.send(payload).is_ok();
        };

        let mut nearby: Vec<PlayerState> = Vec::new();
        for (id, p) in players.iter() {
            if is_within(center, p, radius_sq) {
                nearby.push(PlayerState { id: *id, x: p.pos.x, y: p.pos.y, last_seq: p.last_seq, hp: p.hp });
            }
        }

        let mut nearby_npcs: Vec<NpcState> = Vec::new();
        for npc in npcs.iter() {
            let dx = npc.pos.x - center.pos.x;
            let dy = npc.pos.y - center.pos.y;
            if dx * dx + dy * dy <= radius_sq {
                nearby_npcs.push(NpcState {
                    id: npc.id,
                    x: npc.pos.x,
                    y: npc.pos.y,
                    hp: npc.hp,
                    attack_target_id: npc.attack_target_id(),
                });
            }
        }

        let mut nearby_damage_events: Vec<DamageEventState> = Vec::new();
        for ev in damage_events.iter() {
            let dx = ev.pos.x - center.pos.x;
            let dy = ev.pos.y - center.pos.y;
            if dx * dx + dy * dy <= radius_sq {
                let color = match ev.color {
                    DamageColor::White => "white",
                    DamageColor::Red => "red",
                    DamageColor::Green => "green",
                };
                nearby_damage_events.push(DamageEventState {
                    is_npc: ev.is_npc,
                    entity_id: ev.entity_id,
                    x: ev.pos.x,
                    y: ev.pos.y,
                    amount: ev.amount,
                    color,
                });
            }
        }

        let snapshot = ServerStateMsg { msg_type: "state", tick, players: nearby, npcs: nearby_npcs, damage_events: nearby_damage_events };
        let Ok(payload) = serde_json::to_string(&snapshot) else { return true; };
        c.tx.send(payload).is_ok()
    });
}

fn is_within(center: &Player, other: &Player, radius_sq: f32) -> bool {
    let dx = other.pos.x - center.pos.x;
    let dy = other.pos.y - center.pos.y;
    dx * dx + dy * dy <= radius_sq
}
