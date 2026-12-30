//! Saturn Bomberman Rust/WASM Deterministic Core — Zero-Dependency FFI + Rollback Snapshot Engine.
//! Compiles to ~45 KB standalone `.wasm` embedded straight into single-file offline HTML5!

pub mod types;
pub mod ai;
pub mod sim;

use types::*;
use sim::Engine;

static mut ENGINE: Engine = Engine::new();

#[inline]
fn eng() -> &'static mut Engine {
    // WASM is single-threaded; safe single global engine instance with zero heap allocations!
    unsafe { &mut *core::ptr::addr_of_mut!(ENGINE) }
}

// ===== Grid & Layout Configuration FFI =====
#[no_mangle]
pub extern "C" fn sb_set_dims(cols: u32, rows: u32, tile: u32, min_c: u32, max_c: u32, min_r: u32, max_r: u32) {
    let e = eng();
    e.ws.cols = (cols as usize).min(MAX_COLS) as u8;
    e.ws.rows = (rows as usize).min(MAX_ROWS) as u8;
    e.ws.tile = tile as f32;
    e.ws.min_c = min_c as u8; e.ws.max_c = max_c as u8;
    e.ws.min_r = min_r as u8; e.ws.max_r = max_r as u8;
    for i in 0..MAX_GRID { e.ws.grid[i] = T_FLOOR; e.ws.no_soft[i] = 0; }
}

#[no_mangle]
pub extern "C" fn sb_set_cell(c: u32, r: u32, val: u32) {
    eng().ws.set_cell(c as usize, r as usize, val as u8);
}

#[no_mangle]
pub extern "C" fn sb_set_no_soft(c: u32, r: u32, val: u32) {
    let e = eng();
    let idx = (r as usize) * (e.ws.cols as usize) + (c as usize);
    if idx < MAX_GRID { e.ws.no_soft[idx] = val as u8; }
}

#[no_mangle]
pub extern "C" fn sb_add_warp(c: u32, r: u32) {
    eng().add_warp(c as u8, r as u8);
}

#[no_mangle]
pub extern "C" fn sb_add_item(c: u32, r: u32, kind: u32) {
    eng().add_item(c as u8, r as u8, kind as u8);
}

// ===== Story Mode Initialization =====
static mut PENDING_ENEMIES: [u8; MAX_ENEMIES] = [0; MAX_ENEMIES];
static mut PENDING_ENEMY_LEN: usize = 0;

#[no_mangle]
pub extern "C" fn sb_clear_pending_enemies() {
    unsafe { PENDING_ENEMY_LEN = 0; }
}

#[no_mangle]
pub extern "C" fn sb_push_pending_enemy(kind: u32) {
    unsafe {
        if PENDING_ENEMY_LEN < MAX_ENEMIES {
            PENDING_ENEMIES[PENDING_ENEMY_LEN] = kind as u8;
            PENDING_ENEMY_LEN += 1;
        }
    }
}

#[no_mangle]
pub extern "C" fn sb_start_story(
    world_idx: u32, stage_idx: u32, seed: u32, keep_stats: u32,
    spawn_c: u32, spawn_r: u32, is_boss: u32, boss_id: u32, boss_hp: i32,
    time_sec: u32, rich_eggs: u32, soft_rate_pct: u32, kegs: u32, face_up: u32
) {
    let e = eng();
    let prev = if keep_stats != 0 && e.ws.player_count > 0 { Some(e.ws.players[0]) } else { None };
    e.ws.rng = Rng::new(seed);
    e.ws.mode = MODE_STORY;
    e.ws.screen = SCR_PLAYING;
    e.ws.world_idx = world_idx as u8;
    e.ws.stage_idx = stage_idx as u8;
    e.ws.timer = time_sec as f32;
    e.ws.rich_eggs = rich_eggs as u8;
    e.ws.frame = 0;
    if keep_stats == 0 { e.ws.score = 0; }
    e.reset_entities();

    // Count pre-placed stationary Saturn Core Mechanism Pods (T_CORE)!
    let mut core_cnt = 0u8;
    for i in 0..(e.ws.cols as usize * e.ws.rows as usize) {
        if e.ws.grid[i] == T_CORE { core_cnt = core_cnt.saturating_add(1); }
    }
    e.ws.cores_total = core_cnt;
    e.ws.cores_left = core_cnt;

    // Populate soft blocks avoiding spawn L-zone, no_soft FG overhangs & Boss center!
    let mut soft_c = [0u8; MAX_GRID];
    let mut soft_r = [0u8; MAX_GRID];
    let mut soft_n = 0usize;
    let soft_rate = (soft_rate_pct as f32) / 100.0;
    let min_c = e.ws.min_c as usize; let max_c = e.ws.max_c as usize;
    let min_r = e.ws.min_r as usize; let max_r = e.ws.max_r as usize;

    for r in min_r..=max_r {
        for c in min_c..=max_c {
            if e.ws.cell(c as i32, r as i32) != T_FLOOR { continue; }
            if (c as i32 - spawn_c as i32).abs() + (r as i32 - spawn_r as i32).abs() <= 2 { continue; }
            if e.ws.is_no_soft(c, r) { continue; }
            if is_boss != 0 {
                let c_lo = min_c + 3; let c_hi = max_c.saturating_sub(3);
                let r_lo = min_r + 1; let r_hi = max_r.saturating_sub(2);
                if c >= c_lo && c <= c_hi && r >= r_lo && r <= r_hi { continue; }
            }
            if e.ws.rng.next_f32() < soft_rate {
                let cell_t = if kegs != 0 && e.ws.rng.next_f32() < 0.24 { T_KEG } else { T_SOFT };
                e.ws.set_cell(c, r, cell_t);
                if soft_n < MAX_GRID { soft_c[soft_n] = c as u8; soft_r[soft_n] = r as u8; soft_n += 1; }
            }
        }
    }

    let mut p1 = if let Some(pp) = prev {
        let mut p = e.make_player(0, 0, spawn_c as u8, spawn_r as u8, true, 1, 3, pp.bombs_max.min(6), pp.fire.min(6), pp.speed.min(4));
        p.kick = pp.kick; p.glove = pp.glove; p.remote = pp.remote; p.has_tirra = pp.has_tirra;
        p
    } else {
        let mut p = e.make_player(0, 0, spawn_c as u8, spawn_r as u8, true, 1, 3, 2, 2, 1);
        if rich_eggs != 0 { p.has_tirra = 1; }
        p
    };
    if face_up != 0 { p1.dir = DIR_U; }
    e.ws.players[0] = p1;
    e.ws.player_count = 1;

    if is_boss != 0 {
        e.spawn_boss(boss_id as u8, boss_hp);
        e.add_item(e.ws.min_c, e.ws.max_r, PU_BOMB);
        e.add_item(e.ws.max_c, e.ws.min_r, PU_FIRE);
        if rich_eggs != 0 || boss_id >= 3 || e.ws.cols >= 19 {
            e.add_item(e.ws.max_c, e.ws.max_r, PU_EGG);
        }
    } else {
        e.ws.has_exit = 1;
        if soft_n > 0 {
            let pick = e.ws.rng.range_usize(soft_n);
            e.ws.exit_c = soft_c[pick]; e.ws.exit_r = soft_r[pick]; e.ws.exit_revealed = 0;
        } else {
            e.ws.exit_c = e.ws.max_c; e.ws.exit_r = e.ws.min_r; e.ws.exit_revealed = 1;
        }
        let kinds = unsafe { &PENDING_ENEMIES[..PENDING_ENEMY_LEN] };
        e.spawn_story_enemies(kinds, spawn_c as u8, spawn_r as u8);
    }
    e.sync_render_views();
}

// ===== Battle & WebRTC Online Rollback Mode Initialization =====
#[no_mangle]
pub extern "C" fn sb_start_battle(
    count: u32, seed: u32, is_2p_local: u32, is_online: u32,
    revenge_enabled: u32, reset_scores: u32, rich_eggs: u32, kegs: u32
) {
    let e = eng();
    let cnt = (count as usize).clamp(2, MAX_PLAYERS);
    e.ws.rng = Rng::new(seed);
    e.ws.mode = if is_online != 0 { MODE_ONLINE } else { MODE_BATTLE };
    e.ws.screen = SCR_PLAYING;
    e.ws.timer = 150.0;
    e.ws.revenge_enabled = revenge_enabled as u8;
    e.ws.rich_eggs = rich_eggs as u8;
    e.ws.battle_rounds_win = 2;
    e.ws.frame = 0;
    if reset_scores != 0 {
        for s in &mut e.ws.battle_scores { *s = 0; }
    }
    e.reset_entities();

    let cols = e.ws.cols as usize;
    let rows = e.ws.rows as usize;
    let spawns: [(u8, u8); 8] = [
        (1, 1), ((cols - 2) as u8, (rows - 2) as u8),
        ((cols - 2) as u8, 1), (1, (rows - 2) as u8),
        ((cols / 2) as u8, 1), ((cols / 2) as u8, (rows - 2) as u8),
        (1, (rows / 2) as u8), ((cols - 2) as u8, (rows / 2) as u8),
    ];

    let mut safe = [0u8; MAX_GRID];
    for i in 0..cnt {
        let (sc, sr) = (spawns[i].0 as i32, spawns[i].1 as i32);
        for &(dc, dr) in &[(0,0),(1,0),(-1,0),(0,1),(0,-1)] {
            let nc = sc + dc; let nr = sr + dr;
            if nc >= 0 && nr >= 0 && nc < cols as i32 && nr < rows as i32 {
                safe[(nr as usize) * cols + (nc as usize)] = 1;
            }
        }
    }

    for r in 1..(rows - 1) {
        for c in 1..(cols - 1) {
            let cell = e.ws.cell(c as i32, r as i32);
            if cell != T_FLOOR && cell != T_ICE { continue; }
            if safe[r * cols + c] != 0 || e.ws.is_no_soft(c, r) { continue; }
            if e.ws.rng.next_f32() < 0.62 {
                let v = if kegs != 0 && e.ws.rng.next_f32() < 0.16 { T_KEG } else { T_SOFT };
                e.ws.set_cell(c, r, v);
            }
        }
    }

    e.ws.player_count = cnt as u8;
    for i in 0..cnt {
        let (sc, sr) = spawns[i];
        let (is_human, slot) = if i == 0 { (true, 1) }
            else if i == 1 && is_online != 0 { (true, 3) }
            else if i == 1 && is_2p_local != 0 { (true, 2) }
            else { (false, 0) };
        e.ws.players[i] = e.make_player(i as u8, i as u8, sc, sr, is_human, slot, 1, 1, 2, 1);
    }
    e.sync_render_views();
}

// ===== Fixed-Timestep Tick & Test/Debug Helpers =====
#[no_mangle]
pub extern "C" fn sb_step(dt_ms: f32, inp1: u32, inp2: u32, inp3: u32) {
    let dt = (dt_ms / 1000.0).clamp(0.0005, 0.05);
    eng().step(dt, inp1, inp2, inp3);
}

#[no_mangle]
pub extern "C" fn sb_place_bomb(pid: u32) -> u32 {
    let e = eng();
    let ok = if (pid as usize) < e.ws.player_count as usize { e.try_place_bomb(pid as usize) } else { false };
    e.sync_render_views();
    if ok { 1 } else { 0 }
}

#[no_mangle]
pub extern "C" fn sb_trigger_special(pid: u32) {
    let e = eng();
    if (pid as usize) < e.ws.player_count as usize { e.try_special_action(pid as usize); }
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_give_powerup(pid: u32, kind: u32) {
    let e = eng();
    if (pid as usize) < e.ws.player_count as usize { e.apply_powerup(pid as usize, kind as u8); }
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_set_player_dir(pid: u32, dir: u32) {
    let e = eng();
    if (pid as usize) < e.ws.player_count as usize {
        let p = &mut e.ws.players[pid as usize];
        p.dir = dir as u8;
        p.invuln = 0.0;
        p.hatch_t = 0.0;
    }
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_damage_boss(dmg: i32) {
    let e = eng();
    e.damage_boss(dmg);
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_set_timer(sec: f32) {
    eng().ws.timer = sec;
}

/// Set a player's bomber color skin (0..7) and optionally reassign AI colors to avoid clashes!
#[no_mangle]
pub extern "C" fn sb_set_player_color(pid: u32, color_idx: u32) {
    let e = eng();
    if (pid as usize) < e.ws.player_count as usize {
        e.ws.players[pid as usize].color_idx = (color_idx % 8) as u8;
        e.sync_render_views();
    }
}

#[no_mangle]
pub extern "C" fn sb_assign_ai_colors() {
    let e = eng();
    let cnt = e.ws.player_count as usize;
    let mut used = [false; 8];
    for i in 0..cnt {
        if e.ws.players[i].is_human != 0 {
            used[(e.ws.players[i].color_idx as usize) % 8] = true;
        }
    }
    let mut next_c = 0usize;
    for i in 0..cnt {
        if e.ws.players[i].is_human == 0 {
            while next_c < 8 && used[next_c] { next_c += 1; }
            if next_c < 8 {
                e.ws.players[i].color_idx = next_c as u8;
                used[next_c] = true;
                next_c += 1;
            }
        }
    }
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_force_revenge(pid: u32) {
    let e = eng();
    if (pid as usize) < e.ws.player_count as usize {
        let p = &mut e.ws.players[pid as usize];
        p.alive = 0; p.dying = 0; p.revenge = 1; p.rev_cd = 0.0;
        e.sync_render_views();
    }
}

// ===== Zero-Allocation Rollback Snapshot Engine (WebRTC Netcode!) =====
#[no_mangle]
pub extern "C" fn sb_save_snapshot(slot: u32) {
    let e = eng();
    e.snapshots[(slot as usize) % ROLLBACK_SLOTS] = e.ws;
}

#[no_mangle]
pub extern "C" fn sb_load_snapshot(slot: u32) {
    let e = eng();
    e.ws = e.snapshots[(slot as usize) % ROLLBACK_SLOTS];
    e.event_count = 0; // Suppress duplicate audio during rollback replay!
    e.sync_render_views();
}

#[no_mangle]
pub extern "C" fn sb_state_checksum() -> u32 {
    eng().ws.checksum()
}

#[no_mangle]
pub extern "C" fn sb_state_ptr() -> *mut u8 {
    (&mut eng().ws as *mut WorldState) as *mut u8
}

#[no_mangle]
pub extern "C" fn sb_state_byte_len() -> u32 {
    core::mem::size_of::<WorldState>() as u32
}

#[no_mangle]
pub extern "C" fn sb_after_state_import() {
    let e = eng();
    e.event_count = 0;
    e.sync_render_views();
}

// ===== Zero-Copy Linear-Memory Render Buffer Pointers =====
#[no_mangle] pub extern "C" fn sb_grid_ptr() -> *const u8 { eng().ws.grid.as_ptr() }
#[no_mangle] pub extern "C" fn sb_meta_ptr() -> *const i32 { eng().meta_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_players_ptr() -> *const i32 { eng().players_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_bombs_ptr() -> *const i32 { eng().bombs_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_bombs_count() -> u32 { eng().bombs_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_flames_ptr() -> *const i32 { eng().flames_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_flames_count() -> u32 { eng().flames_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_items_ptr() -> *const i32 { eng().items_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_items_count() -> u32 { eng().items_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_enemies_ptr() -> *const i32 { eng().enemies_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_enemies_count() -> u32 { eng().enemies_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_boss_ptr() -> *const i32 { eng().boss_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_shots_ptr() -> *const i32 { eng().shots_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_shots_count() -> u32 { eng().shots_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_breaks_ptr() -> *const i32 { eng().breaks_buf.as_ptr() }
#[no_mangle] pub extern "C" fn sb_breaks_count() -> u32 { eng().breaks_vis_count as u32 }
#[no_mangle] pub extern "C" fn sb_events_ptr() -> *const i32 { eng().events.as_ptr() as *const i32 }
#[no_mangle] pub extern "C" fn sb_events_count() -> u32 { eng().event_count as u32 }
#[no_mangle] pub extern "C" fn sb_clear_events() { eng().event_count = 0; }
