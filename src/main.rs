use std::path::Path;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;

mod network;
mod simulation;
mod world;

use network::Client;
use simulation::{Attack, Input, SimEvent};
use world::{load_persisted_positions, save_persisted_positions, PersistedPos, Players};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let (input_tx, mut input_rx) = mpsc::unbounded_channel::<SimEvent>();
    let (client_tx, mut client_rx) = mpsc::unbounded_channel::<Client>();

    tokio::spawn(async move {
        let _ = network::run_listener("127.0.0.1:4000", input_tx, client_tx).await;
    });

    let tick_rate = Duration::from_millis(simulation::TICK_MS);
    let mut last_tick = Instant::now();

    let mut players: Players = Players::new();
    let mut input_queue: Vec<Input> = Vec::new();
    let mut attack_queue: Vec<Attack> = Vec::new();

    let collision = simulation::default_collision_map();
    let mut npcs = simulation::init_npcs();

    let persistence_path = Path::new("players.json");
    let mut persisted_positions: std::collections::HashMap<u32, PersistedPos> = load_persisted_positions(persistence_path);

    let mut clients: Vec<Client> = Vec::new();
    let mut tick: u64 = 0;

    loop {
        tokio::select! {
            Some(client) = client_rx.recv() => {
                clients.push(client);
            }

            Some(ev) = input_rx.recv() => {
                match ev {
                    SimEvent::Input(input) => input_queue.push(input),
                    SimEvent::Attack(atk) => attack_queue.push(atk),
                }
            }

            _ = tokio::time::sleep(Duration::from_millis(1)) => {
                if last_tick.elapsed() >= tick_rate {
                    last_tick = Instant::now();
                    tick = tick.wrapping_add(1);

                    for input in input_queue.iter() {
                        network::mark_client_player_id(&mut clients, input.conn_id, input.id);
                    }
                    for atk in attack_queue.iter() {
                        network::mark_client_player_id(&mut clients, atk.conn_id, atk.id);
                    }

                    let drained = input_queue.drain(..).collect::<Vec<_>>();
                    simulation::apply_inputs(&mut players, drained, &persisted_positions, &collision);
                    simulation::step(&mut players, &collision);
                    let mut damage_events: Vec<simulation::DamageEvent> = Vec::new();
                    simulation::step_npcs(&mut npcs, &mut players, &collision, &mut damage_events);

                    let drained_attacks = attack_queue.drain(..).collect::<Vec<_>>();
                    simulation::apply_attacks(&mut players, &mut npcs, drained_attacks, &collision, &mut damage_events);

                    simulation::step_regen(&mut players, &mut damage_events);

                    for (id, p) in players.iter() {
                        persisted_positions.insert(*id, PersistedPos { x: p.pos.x, y: p.pos.y });
                    }
                    save_persisted_positions(persistence_path, &persisted_positions);

                    network::broadcast_interest(&mut clients, &players, &npcs, 400.0, tick, &damage_events);
                }
            }
        }
    }
}
