use std::collections::HashMap;

use crate::world::{PersistedPos, Player, Players, Vec2};

#[derive(Clone, Copy, Debug)]
pub enum DamageColor {
    White,
    Red,
    Green,
}

#[derive(Clone, Copy, Debug)]
pub struct DamageEvent {
    pub is_npc: bool,
    pub entity_id: u32,
    pub pos: Vec2,
    pub amount: i32,
    pub color: DamageColor,
}

pub const WORLD_W: f32 = 800.0;
pub const WORLD_H: f32 = 800.0;

pub const CELL_SIZE: f32 = 40.0;
pub const GRID_W: usize = (WORLD_W / CELL_SIZE) as usize;
pub const GRID_H: usize = (WORLD_H / CELL_SIZE) as usize;

pub const PLAYER_RADIUS: f32 = 10.0;

pub const TREE_CELL_W: f32 = 2.0;
pub const TREE_CELL_H: f32 = 2.0;
pub const TREE_X: f32 = (GRID_W as f32 - 4.0) * CELL_SIZE;
pub const TREE_Y: f32 = (GRID_H as f32 - 4.0) * CELL_SIZE;

pub const TREE_ROOT_RX: f32 = 16.0;
pub const TREE_ROOT_RY: f32 = 10.0;

pub const TICK_MS: u64 = 50;
pub const SPEED_PER_TICK: f32 = 5.0;

pub const PLAYER_MAX_HP: i32 = 70;
pub const NPC_MAX_HP: i32 = 100;

pub const PLAYER_COMBAT_REGEN_DELAY_TICKS: u32 = (6000 / TICK_MS) as u32;
pub const PLAYER_REGEN_INTERVAL_TICKS: u32 = (5000 / TICK_MS) as u32;
pub const PLAYER_REGEN_FRACTION: f32 = 0.05;

pub const PLAYER_ATTACK_RANGE: f32 = 22.0;
pub const PLAYER_ATTACK_COOLDOWN_TICKS: u32 = (1000 / TICK_MS) as u32;
pub const PLAYER_ATTACK_DAMAGE: i32 = 25;

pub const NPC_AGGRO_RADIUS: f32 = 120.0;
pub const NPC_STOP_DISTANCE: f32 = 18.0;
pub const NPC_ATTACK_RANGE: f32 = 22.0;
pub const NPC_LEASH_RADIUS: f32 = NPC_AGGRO_RADIUS * 3.0;
pub const NPC_DEAGGRO_TICKS: u32 = 20;
pub const NPC_ATTACK_COOLDOWN_TICKS: u32 = 20;
pub const NPC_ATTACK_DAMAGE: i32 = 10;
pub const NPC_RESPAWN_AGGRO_COOLDOWN_TICKS: u32 = (10_000 / TICK_MS) as u32;

pub struct CollisionMap {
    blocked: Vec<bool>,
    ellipse_colliders: Vec<EllipseCollider>,
    ellipse_cells: Vec<Vec<usize>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Npc {
    pub id: u32,
    pub pos: Vec2,
    aggro_pos: Vec2,
    pub hp: i32,
    vel: Vec2,
    timer: u32,
    rng: u64,
    state: NpcState,
    deaggro_ticks: u32,
    attack_cooldown: u32,
    aggro_cooldown: u32,
}

impl Npc {
    pub fn attack_target_id(&self) -> Option<u32> {
        match self.state {
            NpcState::Attack { target_id } => Some(target_id),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum NpcState {
    Idle,
    Wander,
    Chase { target_id: u32 },
    Attack { target_id: u32 },
    Return,
}

fn nearby_ellipse_indices(pos: Vec2, radius: f32, collision: &CollisionMap) -> Vec<usize> {
    let min_x = (pos.x - radius).floor();
    let max_x = (pos.x + radius).floor();
    let min_y = (pos.y - radius).floor();
    let max_y = (pos.y + radius).floor();

    let min_cx = (min_x / CELL_SIZE).floor() as i32;
    let max_cx = (max_x / CELL_SIZE).floor() as i32;
    let min_cy = (min_y / CELL_SIZE).floor() as i32;
    let max_cy = (max_y / CELL_SIZE).floor() as i32;

    let mut out: Vec<usize> = Vec::new();
    for cy in min_cy..=max_cy {
        for cx in min_cx..=max_cx {
            if cx < 0 || cy < 0 {
                continue;
            }
            let (cx, cy) = (cx as usize, cy as usize);
            if cx >= GRID_W || cy >= GRID_H {
                continue;
            }
            out.extend_from_slice(&collision.ellipse_cells[cy * GRID_W + cx]);
        }
    }

    out.sort_unstable();
    out.dedup();
    out
}

fn try_ellipse_slide_x(pos: &mut Vec2, target_x: f32, collision: &CollisionMap) -> bool {
    let eps = 0.001;
    let probe = Vec2 { x: target_x, y: pos.y };
    let query_r = PLAYER_RADIUS + TREE_ROOT_RX.max(TREE_ROOT_RY);
    let candidates = nearby_ellipse_indices(probe, query_r, collision);

    for idx in candidates {
        let e = collision.ellipse_colliders[idx];
        if !ellipse_overlaps_point(probe, PLAYER_RADIUS, e) {
            continue;
        }

        let rx = e.rx + PLAYER_RADIUS;
        let ry = e.ry + PLAYER_RADIUS;
        if rx <= 0.0 || ry <= 0.0 {
            continue;
        }

        let nx = (probe.x - e.center.x) / rx;
        let inside = 1.0 - nx * nx;
        if inside <= 0.0 {
            continue;
        }

        let dy = ry * inside.sqrt();
        let new_y = if e.center.y < probe.y {
            e.center.y + dy + eps
        } else {
            e.center.y - dy - eps
        };

        let candidate = Vec2 { x: target_x, y: new_y };
        if !collides(candidate, collision) {
            pos.x = target_x;
            pos.y = new_y;
            return true;
        }
    }

    false
}

fn try_ellipse_slide_y(pos: &mut Vec2, target_y: f32, collision: &CollisionMap) -> bool {
    let eps = 0.001;
    let probe = Vec2 { x: pos.x, y: target_y };
    let query_r = PLAYER_RADIUS + TREE_ROOT_RX.max(TREE_ROOT_RY);
    let candidates = nearby_ellipse_indices(probe, query_r, collision);

    for idx in candidates {
        let e = collision.ellipse_colliders[idx];
        if !ellipse_overlaps_point(probe, PLAYER_RADIUS, e) {
            continue;
        }

        let rx = e.rx + PLAYER_RADIUS;
        let ry = e.ry + PLAYER_RADIUS;
        if rx <= 0.0 || ry <= 0.0 {
            continue;
        }

        let ny = (probe.y - e.center.y) / ry;
        let inside = 1.0 - ny * ny;
        if inside <= 0.0 {
            continue;
        }

        let dx = rx * inside.sqrt();
        let new_x = if e.center.x < probe.x {
            e.center.x + dx + eps
        } else {
            e.center.x - dx - eps
        };

        let candidate = Vec2 { x: new_x, y: target_y };
        if !collides(candidate, collision) {
            pos.x = new_x;
            pos.y = target_y;
            return true;
        }
    }

    false
}

#[derive(Copy, Clone)]
pub struct EllipseCollider {
    pub center: Vec2,
    pub rx: f32,
    pub ry: f32,
}

impl CollisionMap {
    pub fn new_empty() -> Self {
        Self {
            blocked: vec![false; GRID_W * GRID_H],
            ellipse_colliders: Vec::new(),
            ellipse_cells: vec![Vec::new(); GRID_W * GRID_H],
        }
    }

    pub fn add_ellipse(&mut self, e: EllipseCollider) {
        let idx = self.ellipse_colliders.len();
        self.ellipse_colliders.push(e);

        let min_x = (e.center.x - e.rx).max(0.0);
        let max_x = (e.center.x + e.rx).min(WORLD_W);
        let min_y = (e.center.y - e.ry).max(0.0);
        let max_y = (e.center.y + e.ry).min(WORLD_H);

        let min_cx = (min_x / CELL_SIZE).floor() as i32;
        let max_cx = (max_x / CELL_SIZE).floor() as i32;
        let min_cy = (min_y / CELL_SIZE).floor() as i32;
        let max_cy = (max_y / CELL_SIZE).floor() as i32;

        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if cx < 0 || cy < 0 {
                    continue;
                }
                let (cx, cy) = (cx as usize, cy as usize);
                if cx >= GRID_W || cy >= GRID_H {
                    continue;
                }
                self.ellipse_cells[cy * GRID_W + cx].push(idx);
            }
        }
    }

    pub fn is_blocked(&self, x: usize, y: usize) -> bool {
        if x >= GRID_W || y >= GRID_H {
            return true;
        }
        self.blocked[y * GRID_W + x]
    }
}

pub fn default_collision_map() -> CollisionMap {
    let mut map = CollisionMap::new_empty();

    // Tree root collider (ellipse) near base.
    let root_center = Vec2 {
        x: TREE_X + (TREE_CELL_W * CELL_SIZE) * 0.5,
        y: TREE_Y + (TREE_CELL_H * CELL_SIZE) - 4.0,
    };
    map.add_ellipse(EllipseCollider { center: root_center, rx: TREE_ROOT_RX, ry: TREE_ROOT_RY });

    map
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub id: u32,
    pub dir: Vec2,
    pub seq: u32,
    pub conn_id: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub id: u32,
    pub target_id: u32,
    pub conn_id: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum SimEvent {
    Input(Input),
    Attack(Attack),
}

pub fn init_npcs() -> Vec<Npc> {
    let spawn_pos = Vec2 { x: 200.0, y: 200.0 };
    vec![Npc {
        id: 1,
        pos: spawn_pos,
        aggro_pos: spawn_pos,
        hp: NPC_MAX_HP,
        vel: Vec2 { x: 0.0, y: 0.0 },
        timer: 20,
        rng: 0x1234_5678_9abc_def0,
        state: NpcState::Idle,
        deaggro_ticks: 0,
        attack_cooldown: 0,
        aggro_cooldown: 0,
    }]
}

pub fn step_npcs(
    npcs: &mut [Npc],
    players: &mut Players,
    collision: &CollisionMap,
    damage_events: &mut Vec<DamageEvent>,
) {
    const IDLE_TICKS: u32 = 20;
    const WANDER_TICKS: u32 = 40;
    const PAUSE_TICKS: u32 = 20;

    let aggro_sq = NPC_AGGRO_RADIUS * NPC_AGGRO_RADIUS;
    let leash_sq = NPC_LEASH_RADIUS * NPC_LEASH_RADIUS;
    let stop_sq = NPC_STOP_DISTANCE * NPC_STOP_DISTANCE;
    let attack_sq = NPC_ATTACK_RANGE * NPC_ATTACK_RANGE;

    for npc in npcs.iter_mut() {
        // Acquire aggro if not currently chasing or returning.
        if npc.aggro_cooldown == 0
            && !matches!(npc.state, NpcState::Chase { .. } | NpcState::Attack { .. } | NpcState::Return)
        {
            if let Some((target_id, _dist_sq)) = find_nearest_player_within(players, npc.pos, aggro_sq) {
                npc.aggro_pos = npc.pos;
                npc.state = NpcState::Chase { target_id };
                npc.vel = Vec2 { x: 0.0, y: 0.0 };
                npc.timer = 0;
                npc.deaggro_ticks = 0;
                npc.attack_cooldown = 0;
            }
        }

        if npc.timer > 0 {
            npc.timer -= 1;
        }

        if npc.attack_cooldown > 0 {
            npc.attack_cooldown -= 1;
        }

        if npc.aggro_cooldown > 0 {
            npc.aggro_cooldown -= 1;
        }

        match npc.state {
            NpcState::Idle => {
                if npc.timer == 0 {
                    npc.state = NpcState::Wander;
                    npc.timer = WANDER_TICKS;
                    npc.vel = random_cardinal_dir(&mut npc.rng);
                }
            }
            NpcState::Wander => {
                // Wander movement
                let dx = npc.vel.x * SPEED_PER_TICK;
                let dy = npc.vel.y * SPEED_PER_TICK;
                move_with_slide(&mut npc.pos, dx, dy, collision);
                clamp_world(&mut npc.pos);

                if npc.timer == 0 {
                    npc.state = NpcState::Idle;
                    npc.timer = PAUSE_TICKS.max(IDLE_TICKS);
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                }
            }
            NpcState::Chase { target_id } => {
                let Some(target) = players.get(&target_id) else {
                    npc.state = NpcState::Return;
                    npc.timer = 0;
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.deaggro_ticks = 0;
                    continue;
                };

                let to = Vec2 { x: target.pos.x - npc.pos.x, y: target.pos.y - npc.pos.y };
                let dist_sq = to.x * to.x + to.y * to.y;

                let from_aggro = Vec2 { x: target.pos.x - npc.aggro_pos.x, y: target.pos.y - npc.aggro_pos.y };
                let dist_from_aggro_sq = from_aggro.x * from_aggro.x + from_aggro.y * from_aggro.y;

                if dist_sq > leash_sq {
                    npc.state = NpcState::Return;
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.timer = 0;
                    npc.deaggro_ticks = 0;
                    continue;
                }

                // Lose aggro if the player is far from where aggro was acquired (hysteresis).
                if dist_from_aggro_sq > leash_sq {
                    npc.deaggro_ticks = npc.deaggro_ticks.saturating_add(1);
                    if npc.deaggro_ticks >= NPC_DEAGGRO_TICKS {
                        npc.state = NpcState::Return;
                        npc.timer = 0;
                        npc.vel = Vec2 { x: 0.0, y: 0.0 };
                        npc.deaggro_ticks = 0;
                        continue;
                    }
                } else {
                    npc.deaggro_ticks = 0;
                }

                if dist_sq <= attack_sq {
                    npc.state = NpcState::Attack { target_id };
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.timer = 0;
                    continue;
                }

                if dist_sq <= stop_sq {
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    continue;
                }

                // Normalize direction (avoid sqrt if extremely close)
                let len = dist_sq.sqrt();
                if len > 0.0001 {
                    npc.vel = Vec2 { x: to.x / len, y: to.y / len };
                }

                let dx = npc.vel.x * SPEED_PER_TICK;
                let dy = npc.vel.y * SPEED_PER_TICK;
                move_with_slide(&mut npc.pos, dx, dy, collision);
                clamp_world(&mut npc.pos);
            }
            NpcState::Attack { target_id } => {
                let Some(target) = players.get(&target_id) else {
                    npc.state = NpcState::Return;
                    npc.timer = 0;
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.deaggro_ticks = 0;
                    continue;
                };

                let to = Vec2 { x: target.pos.x - npc.pos.x, y: target.pos.y - npc.pos.y };
                let dist_sq = to.x * to.x + to.y * to.y;

                let from_aggro = Vec2 { x: target.pos.x - npc.aggro_pos.x, y: target.pos.y - npc.aggro_pos.y };
                let dist_from_aggro_sq = from_aggro.x * from_aggro.x + from_aggro.y * from_aggro.y;

                if dist_sq > leash_sq {
                    npc.state = NpcState::Return;
                    npc.timer = 0;
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.deaggro_ticks = 0;
                    continue;
                }

                // Lose aggro if the player is far from where aggro was acquired (hysteresis).
                if dist_from_aggro_sq > leash_sq {
                    npc.deaggro_ticks = npc.deaggro_ticks.saturating_add(1);
                    if npc.deaggro_ticks >= NPC_DEAGGRO_TICKS {
                        npc.state = NpcState::Return;
                        npc.timer = 0;
                        npc.vel = Vec2 { x: 0.0, y: 0.0 };
                        npc.deaggro_ticks = 0;
                        continue;
                    }
                } else {
                    npc.deaggro_ticks = 0;
                }

                if dist_sq > attack_sq {
                    npc.state = NpcState::Chase { target_id };
                    npc.timer = 0;
                    continue;
                }

                npc.vel = Vec2 { x: 0.0, y: 0.0 };

                if npc.attack_cooldown == 0 {
                    if let Some(target_mut) = players.get_mut(&target_id) {
                        target_mut.hp -= NPC_ATTACK_DAMAGE;
                        target_mut.combat_timer = PLAYER_COMBAT_REGEN_DELAY_TICKS;
                        target_mut.regen_timer = 0;

                        damage_events.push(DamageEvent {
                            is_npc: false,
                            entity_id: target_id,
                            pos: target_mut.pos,
                            amount: NPC_ATTACK_DAMAGE,
                            color: DamageColor::Red,
                        });
                        if target_mut.hp <= 0 {
                            target_mut.hp = PLAYER_MAX_HP;
                            target_mut.vel = Vec2 { x: 0.0, y: 0.0 };
                            target_mut.pos = resolve_spawn(Vec2 { x: 400.0, y: 300.0 }, collision);

                            target_mut.combat_timer = PLAYER_COMBAT_REGEN_DELAY_TICKS;
                            target_mut.regen_timer = 0;

                            // Drop aggro on kill so the NPC doesn't immediately chase the respawn.
                            npc.state = NpcState::Return;
                            npc.timer = 0;
                            npc.vel = Vec2 { x: 0.0, y: 0.0 };
                            npc.deaggro_ticks = 0;
                            npc.attack_cooldown = 0;
                        }
                    }
                    npc.attack_cooldown = NPC_ATTACK_COOLDOWN_TICKS;
                }
            }
            NpcState::Return => {
                let to = Vec2 { x: npc.aggro_pos.x - npc.pos.x, y: npc.aggro_pos.y - npc.pos.y };
                let dist_sq = to.x * to.x + to.y * to.y;
                if dist_sq <= stop_sq {
                    npc.state = NpcState::Idle;
                    npc.timer = IDLE_TICKS;
                    npc.vel = Vec2 { x: 0.0, y: 0.0 };
                    npc.deaggro_ticks = 0;
                    npc.attack_cooldown = 0;
                    continue;
                }
                let len = dist_sq.sqrt();
                if len > 0.0001 {
                    npc.vel = Vec2 { x: to.x / len, y: to.y / len };
                }
                let dx = npc.vel.x * SPEED_PER_TICK;
                let dy = npc.vel.y * SPEED_PER_TICK;
                move_with_slide(&mut npc.pos, dx, dy, collision);
                clamp_world(&mut npc.pos);
            }
        }
    }
}

fn clamp_world(pos: &mut Vec2) {
    if pos.x < 0.0 {
        pos.x = 0.0;
    }
    if pos.y < 0.0 {
        pos.y = 0.0;
    }
    if pos.x > WORLD_W {
        pos.x = WORLD_W;
    }
    if pos.y > WORLD_H {
        pos.y = WORLD_H;
    }
}

fn find_nearest_player_within(players: &Players, from: Vec2, radius_sq: f32) -> Option<(u32, f32)> {
    let mut best: Option<(u32, f32)> = None;
    for (id, p) in players.iter() {
        let dx = p.pos.x - from.x;
        let dy = p.pos.y - from.y;
        let d2 = dx * dx + dy * dy;
        if d2 <= radius_sq {
            match best {
                None => best = Some((*id, d2)),
                Some((_, best_d2)) if d2 < best_d2 => best = Some((*id, d2)),
                _ => {}
            }
        }
    }
    best
}

fn random_cardinal_dir(rng: &mut u64) -> Vec2 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    match (*rng & 3) as u8 {
        0 => Vec2 { x: 1.0, y: 0.0 },
        1 => Vec2 { x: -1.0, y: 0.0 },
        2 => Vec2 { x: 0.0, y: 1.0 },
        _ => Vec2 { x: 0.0, y: -1.0 },
    }
}

pub fn apply_inputs(
    players: &mut Players,
    inputs: impl IntoIterator<Item = Input>,
    persisted: &HashMap<u32, PersistedPos>,
    collision: &CollisionMap,
) {
    for input in inputs {
        let spawn = persisted
            .get(&input.id)
            .copied()
            .unwrap_or(PersistedPos { x: 400.0, y: 300.0 });

        let player = players.entry(input.id).or_insert(Player {
            pos: resolve_spawn(Vec2 { x: spawn.x, y: spawn.y }, collision),
            vel: Vec2 { x: 0.0, y: 0.0 },
            last_seq: 0,
            hp: PLAYER_MAX_HP,
            attack_cooldown: 0,
            combat_timer: 0,
            regen_timer: 0,
        });

        player.vel = input.dir;
        player.last_seq = input.seq;
    }
}

pub fn step(players: &mut Players, collision: &CollisionMap) {
    for player in players.values_mut() {
        if player.attack_cooldown > 0 {
            player.attack_cooldown -= 1;
        }

        let dx = player.vel.x * SPEED_PER_TICK;
        let dy = player.vel.y * SPEED_PER_TICK;
        move_with_slide(&mut player.pos, dx, dy, collision);
        clamp_world(&mut player.pos);
    }
}

pub fn apply_attacks(
    players: &mut Players,
    npcs: &mut [Npc],
    attacks: impl IntoIterator<Item = Attack>,
    collision: &CollisionMap,
    damage_events: &mut Vec<DamageEvent>,
) {
    let range_sq = PLAYER_ATTACK_RANGE * PLAYER_ATTACK_RANGE;

    for atk in attacks {
        let Some(attacker) = players.get_mut(&atk.id) else { continue; };
        if attacker.hp <= 0 {
            continue;
        }
        if attacker.attack_cooldown > 0 {
            continue;
        }

        let Some(npc) = npcs.iter_mut().find(|n| n.id == atk.target_id) else { continue; };

        let dx = npc.pos.x - attacker.pos.x;
        let dy = npc.pos.y - attacker.pos.y;
        if dx * dx + dy * dy > range_sq {
            continue;
        }

        npc.hp -= PLAYER_ATTACK_DAMAGE;
        damage_events.push(DamageEvent {
            is_npc: true,
            entity_id: npc.id,
            pos: npc.pos,
            amount: PLAYER_ATTACK_DAMAGE,
            color: DamageColor::White,
        });
        attacker.attack_cooldown = PLAYER_ATTACK_COOLDOWN_TICKS;
        attacker.combat_timer = PLAYER_COMBAT_REGEN_DELAY_TICKS;
        attacker.regen_timer = 0;

        if npc.hp <= 0 {
            npc.hp = NPC_MAX_HP;
            npc.pos = resolve_spawn(npc.aggro_pos, collision);
            npc.vel = Vec2 { x: 0.0, y: 0.0 };
            npc.timer = 20;
            npc.state = NpcState::Idle;
            npc.deaggro_ticks = 0;
            npc.attack_cooldown = 0;
            npc.aggro_cooldown = NPC_RESPAWN_AGGRO_COOLDOWN_TICKS;
        }
    }
}

pub fn step_regen(players: &mut Players, damage_events: &mut Vec<DamageEvent>) {
    let heal_amount = ((PLAYER_MAX_HP as f32) * PLAYER_REGEN_FRACTION).round().max(1.0) as i32;

    for (id, p) in players.iter_mut() {
        if p.hp <= 0 {
            continue;
        }
        if p.hp >= PLAYER_MAX_HP {
            continue;
        }

        if p.combat_timer > 0 {
            p.combat_timer -= 1;
            p.regen_timer = 0;
            continue;
        }

        if p.regen_timer > 0 {
            p.regen_timer -= 1;
            continue;
        }

        let before = p.hp;
        p.hp = (p.hp + heal_amount).min(PLAYER_MAX_HP);
        let healed = p.hp - before;
        if healed > 0 {
            damage_events.push(DamageEvent {
                is_npc: false,
                entity_id: *id,
                pos: p.pos,
                amount: healed,
                color: DamageColor::Green,
            });
        }
        p.regen_timer = PLAYER_REGEN_INTERVAL_TICKS;
    }
}

fn resolve_spawn(pos: Vec2, collision: &CollisionMap) -> Vec2 {
    if !collides(pos, collision) {
        return pos;
    }

    let fallback = Vec2 { x: 400.0, y: 300.0 };
    if !collides(fallback, collision) {
        return fallback;
    }

    Vec2 { x: PLAYER_RADIUS, y: PLAYER_RADIUS }
}

fn move_with_slide(pos: &mut Vec2, dx: f32, dy: f32, collision: &CollisionMap) {
    if dx != 0.0 {
        let mut next = *pos;
        next.x += dx;
        if !collides(next, collision) {
            pos.x = next.x;
        } else if try_ellipse_slide_x(pos, next.x, collision) {
            // applied
        }
    }

    if dy != 0.0 {
        let mut next = *pos;
        next.y += dy;
        if !collides(next, collision) {
            pos.y = next.y;
        } else if try_ellipse_slide_y(pos, next.y, collision) {
            // applied
        }
    }
}

fn collides(pos: Vec2, collision: &CollisionMap) -> bool {
    let min_x = (pos.x - PLAYER_RADIUS).floor();
    let max_x = (pos.x + PLAYER_RADIUS).floor();
    let min_y = (pos.y - PLAYER_RADIUS).floor();
    let max_y = (pos.y + PLAYER_RADIUS).floor();

    let min_cx = (min_x / CELL_SIZE).floor() as i32;
    let max_cx = (max_x / CELL_SIZE).floor() as i32;
    let min_cy = (min_y / CELL_SIZE).floor() as i32;
    let max_cy = (max_y / CELL_SIZE).floor() as i32;

    for cy in min_cy..=max_cy {
        for cx in min_cx..=max_cx {
            if cx < 0 || cy < 0 {
                return true;
            }
            if collision.is_blocked(cx as usize, cy as usize) {
                return true;
            }
        }
    }

    // Nearby ellipse colliders: only look in the same overlapped cells
    for cy in min_cy..=max_cy {
        for cx in min_cx..=max_cx {
            if cx < 0 || cy < 0 {
                continue;
            }
            let (cx, cy) = (cx as usize, cy as usize);
            if cx >= GRID_W || cy >= GRID_H {
                continue;
            }

            let cell_idx = cy * GRID_W + cx;
            for &coll_idx in &collision.ellipse_cells[cell_idx] {
                let e = collision.ellipse_colliders[coll_idx];
                if ellipse_overlaps_point(pos, PLAYER_RADIUS, e) {
                    return true;
                }
            }
        }
    }

    false
}

fn ellipse_overlaps_point(p: Vec2, pr: f32, e: EllipseCollider) -> bool {
    // Approximate Minkowski sum by inflating ellipse radii.
    let rx = e.rx + pr;
    let ry = e.ry + pr;
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    let dx = (p.x - e.center.x) / rx;
    let dy = (p.y - e.center.y) / ry;
    dx * dx + dy * dy <= 1.0
}

