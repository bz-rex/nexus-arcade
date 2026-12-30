//! Deterministic 60Hz Saturn Bomberman Simulation Engine (Zero Heap Allocations).

use crate::types::*;
use crate::ai::{build_danger_grid, compute_ai_input};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Event {
    pub kind: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub d: i32,
}

impl Event {
    pub const fn empty() -> Self { Self { kind: 0, a: 0, b: 0, c: 0, d: 0 } }
}

pub struct Engine {
    pub ws: WorldState,
    pub snapshots: [WorldState; ROLLBACK_SLOTS],
    pub events: [Event; MAX_EVENTS],
    pub event_count: usize,
    // Flat zero-copy render buffers (Int32Array readable directly from WASM memory in JS!)
    pub meta_buf: [i32; 24],
    pub players_buf: [i32; MAX_PLAYERS * 16],
    pub bombs_buf: [i32; MAX_BOMBS * 8],
    pub bombs_vis_count: usize,
    pub flames_buf: [i32; MAX_FLAMES * 6],
    pub flames_vis_count: usize,
    pub items_buf: [i32; MAX_ITEMS * 4],
    pub items_vis_count: usize,
    pub enemies_buf: [i32; MAX_ENEMIES * 8],
    pub enemies_vis_count: usize,
    pub boss_buf: [i32; 12],
    pub shots_buf: [i32; MAX_SHOTS * 5],
    pub shots_vis_count: usize,
    pub breaks_buf: [i32; MAX_BREAKS * 4],
    pub breaks_vis_count: usize,
}

impl Engine {
    pub const fn new() -> Self {
        Self {
            ws: WorldState::new(),
            snapshots: [WorldState::new(); ROLLBACK_SLOTS],
            events: [Event::empty(); MAX_EVENTS],
            event_count: 0,
            meta_buf: [0; 24],
            players_buf: [0; MAX_PLAYERS * 16],
            bombs_buf: [0; MAX_BOMBS * 8],
            bombs_vis_count: 0,
            flames_buf: [0; MAX_FLAMES * 6],
            flames_vis_count: 0,
            items_buf: [0; MAX_ITEMS * 4],
            items_vis_count: 0,
            enemies_buf: [0; MAX_ENEMIES * 8],
            enemies_vis_count: 0,
            boss_buf: [0; 12],
            shots_buf: [0; MAX_SHOTS * 5],
            shots_vis_count: 0,
            breaks_buf: [0; MAX_BREAKS * 4],
            breaks_vis_count: 0,
        }
    }

    #[inline]
    pub fn emit(&mut self, kind: i32, a: i32, b: i32, c: i32, d: i32) {
        if self.event_count < MAX_EVENTS {
            self.events[self.event_count] = Event { kind, a, b, c, d };
            self.event_count += 1;
        }
    }

    pub fn build_spiral_path(&mut self) {
        let mut idx = 0usize;
        let mut top = 1i32;
        let mut bot = self.ws.rows as i32 - 2;
        let mut left = 1i32;
        let mut right = self.ws.cols as i32 - 2;
        while top <= bot && left <= right {
            for c in left..=right {
                if idx < MAX_GRID { self.ws.spiral_c[idx] = c as u8; self.ws.spiral_r[idx] = top as u8; idx += 1; }
            }
            top += 1;
            for r in top..=bot {
                if idx < MAX_GRID { self.ws.spiral_c[idx] = right as u8; self.ws.spiral_r[idx] = r as u8; idx += 1; }
            }
            right -= 1;
            if top <= bot {
                for c in (left..=right).rev() {
                    if idx < MAX_GRID { self.ws.spiral_c[idx] = c as u8; self.ws.spiral_r[idx] = bot as u8; idx += 1; }
                }
                bot -= 1;
            }
            if left <= right {
                for r in (top..=bot).rev() {
                    if idx < MAX_GRID { self.ws.spiral_c[idx] = left as u8; self.ws.spiral_r[idx] = r as u8; idx += 1; }
                }
                left += 1;
            }
        }
        self.ws.spiral_len = idx as u16;
        self.ws.spiral_idx = 0;
        self.ws.spiral_timer = 0.0;
    }

    pub fn reset_entities(&mut self) {
        for b in &mut self.ws.bombs { b.active = 0; }
        for f in &mut self.ws.flames { f.active = 0; }
        for it in &mut self.ws.items { it.active = 0; }
        for e in &mut self.ws.enemies { e.active = 0; }
        for s in &mut self.ws.shots { s.active = 0; }
        for br in &mut self.ws.breaks { br.active = 0; }
        self.ws.boss = Boss::empty();
        self.ws.warp_count = 0;
        self.ws.has_exit = 0;
        self.ws.exit_revealed = 0;
        self.ws.hurry_up = 0;
        self.ws.shake_t = 0.0;
        self.ws.shake_mag = 0.0;
        self.ws.winner_id = -1;
        self.event_count = 0;
        self.build_spiral_path();
    }

    pub fn make_player(&mut self, id: u8, color_idx: u8, c: u8, r: u8, is_human: bool, ctrl_slot: u8, hp: u8, bombs_max: u8, fire: u8, speed: u8) -> Player {
        let mut p = Player::empty();
        p.id = id;
        p.color_idx = color_idx;
        p.is_human = if is_human { 1 } else { 0 };
        p.ctrl_slot = ctrl_slot;
        p.x = (c as f32 + 0.5) * self.ws.tile;
        p.y = (r as f32 + 0.5) * self.ws.tile;
        p.dir = DIR_D;
        p.alive = 1;
        p.hp = hp;
        p.max_hp = hp;
        p.bombs_max = bombs_max;
        p.fire = fire;
        p.speed = speed;
        p.invuln = 2.0;
        p.rev_pos = (id as f32) * 12.0;
        p.rev_cd = 2.0;
        p.ai_dir = 255;
        p.ai_bomb_cd = 0.75 + ((id % 4) as f32) * 0.35 + self.ws.rng.next_f32() * 0.45;
        p
    }

    pub fn add_item(&mut self, c: u8, r: u8, kind: u8) {
        for it in &self.ws.items {
            if it.active != 0 && it.c == c && it.r == r { return; }
        }
        for it in &mut self.ws.items {
            if it.active == 0 {
                it.active = 1;
                it.c = c;
                it.r = r;
                it.kind = kind;
                it.bob = self.ws.rng.next_f32() * 6.0;
                return;
            }
        }
    }

    pub fn add_warp(&mut self, c: u8, r: u8) {
        let idx = self.ws.warp_count as usize;
        if idx < MAX_WARPS && self.ws.cell(c as i32, r as i32) == T_FLOOR {
            self.ws.set_cell(c as usize, r as usize, T_WARP);
            self.ws.warps_c[idx] = c;
            self.ws.warps_r[idx] = r;
            self.ws.warp_count += 1;
        }
    }

    pub fn spawn_story_enemies(&mut self, kinds: &[u8], spawn_c: u8, spawn_r: u8) {
        // BFS reachability from player spawn over non-HARD cells so enemies NEVER spawn walled off!
        let cols = self.ws.cols as usize;
        let rows = self.ws.rows as usize;
        let mut reach = [0u8; MAX_GRID];
        let mut qc = [0u8; MAX_GRID];
        let mut qr = [0u8; MAX_GRID];
        let mut head = 0usize;
        let mut tail = 0usize;
        let sidx = (spawn_r as usize) * cols + (spawn_c as usize);
        if sidx < MAX_GRID {
            reach[sidx] = 1;
            qc[tail] = spawn_c; qr[tail] = spawn_r; tail += 1;
        }
        while head < tail {
            let c = qc[head] as i32;
            let r = qr[head] as i32;
            head += 1;
            for &(dc, dr) in &[(0,-1),(0,1),(-1,0),(1,0)] {
                let nc = c + dc; let nr = r + dr;
                if nc < 0 || nr < 0 || nc >= cols as i32 || nr >= rows as i32 { continue; }
                let nidx = (nr as usize) * cols + (nc as usize);
                if reach[nidx] != 0 { continue; }
                let cell = self.ws.cell(nc, nr);
                if cell == T_HARD || cell == T_PRESS { continue; }
                reach[nidx] = 1;
                if tail < MAX_GRID { qc[tail] = nc as u8; qr[tail] = nr as u8; tail += 1; }
            }
        }

        let mut open_c = [0u8; MAX_GRID];
        let mut open_r = [0u8; MAX_GRID];
        let mut open_n = 0usize;
        for r in 1..(rows.saturating_sub(1)) {
            for c in 1..(cols.saturating_sub(1)) {
                let idx = r * cols + c;
                if self.ws.grid[idx] == T_FLOOR && reach[idx] != 0 {
                    let md = (c as i32 - spawn_c as i32).abs() + (r as i32 - spawn_r as i32).abs();
                    if md >= 5 {
                        open_c[open_n] = c as u8; open_r[open_n] = r as u8; open_n += 1;
                    }
                }
            }
        }
        // Deterministic Fisher-Yates shuffle
        if open_n > 1 {
            for i in (1..open_n).rev() {
                let j = self.ws.rng.range_usize(i + 1);
                open_c.swap(i, j);
                open_r.swap(i, j);
            }
        }

        // Specs: (speed, hp, score, smart)
        let specs: [(f32, u8, i32, f32); 8] = [
            (68.0,  1, 200, 0.25), // 0 clown
            (84.0,  1, 300, 0.45), // 1 robot
            (74.0,  2, 400, 0.35), // 2 panda
            (112.0, 1, 450, 0.65), // 3 ninja
            (94.0,  2, 550, 0.60), // 4 ronin
            (102.0, 2, 500, 0.55), // 5 cowboy
            (118.0, 2, 650, 0.70), // 6 raptor
            (115.0, 3, 800, 0.80), // 7 cyborg
        ];
        let tile = self.ws.tile;
        for (i, &k) in kinds.iter().enumerate() {
            if i >= MAX_ENEMIES { break; }
            let (ec, er) = if open_n > 0 { (open_c[i % open_n], open_r[i % open_n]) } else { (self.ws.max_c, self.ws.min_r) };
            let sp = specs[(k as usize).min(7)];
            let mut e = Enemy::empty();
            e.active = 1;
            e.kind = k.min(7);
            e.x = (ec as f32 + 0.5) * tile;
            e.y = (er as f32 + 0.5) * tile;
            e.dir = (i % 4) as u8;
            e.speed = sp.0;
            e.hp = sp.1;
            e.max_hp = sp.1;
            e.score = sp.2;
            e.smart = sp.3;
            e.anim = self.ws.rng.next_f32() * 4.0;
            self.ws.enemies[i] = e;
        }
    }

    pub fn spawn_boss(&mut self, boss_id: u8, boss_hp: i32) {
        let tile = self.ws.tile;
        let cx = ((self.ws.min_c as f32 + self.ws.max_c as f32 + 1.0) * 0.5) * tile;
        let cy = ((self.ws.min_r as f32 + self.ws.max_r as f32) * 0.48) * tile;
        let mut b = Boss::empty();
        b.active = 1;
        b.alive = 1;
        b.id = boss_id;
        b.phase = 1;
        b.hp = boss_hp;
        b.max_hp = boss_hp;
        b.x = cx;
        b.y = cy;
        b.w = (tile * 2.1).round();
        b.h = (tile * 2.1).round();
        b.vx = 72.0;
        b.vy = 48.0;
        b.atk_timer = 2.0;
        self.ws.boss = b;
    }

    pub fn try_place_bomb(&mut self, pid: usize) -> bool {
        let p = self.ws.players[pid];
        if p.alive == 0 || p.dying != 0 || p.revenge != 0 { return false; }
        if p.bombs_out >= p.bombs_max { return false; }
        let tile = self.ws.tile;
        let c = (p.x / tile) as i32;
        let r = (p.y / tile) as i32;
        let cell = self.ws.cell(c, r);
        if cell == T_HARD || cell == T_PRESS { return false; }
        for b in &self.ws.bombs {
            if b.active != 0 && b.thrown == 0 && b.c as i32 == c && b.r as i32 == r { return false; }
        }

        // Exact AABB pass-through bitmask -> includes placer + any live player overlapping tile (c, r)!
        let rad = (tile * 0.325).round() + 1.0;
        let mut pass_mask = 1u8 << (pid as u8);
        let x0 = c as f32 * tile; let x1 = x0 + tile;
        let y0 = r as f32 * tile; let y1 = y0 + tile;
        for oid in 0..self.ws.player_count as usize {
            let o = &self.ws.players[oid];
            if o.alive == 0 { continue; }
            if o.x + rad > x0 && o.x - rad < x1 && o.y + rad > y0 && o.y - rad < y1 {
                pass_mask |= 1u8 << (oid as u8);
            }
        }

        for b in &mut self.ws.bombs {
            if b.active == 0 {
                b.active = 1;
                b.owner_id = pid as i8;
                b.c = c as u8;
                b.r = r as u8;
                b.x = (c as f32 + 0.5) * tile;
                b.y = (r as f32 + 0.5) * tile;
                b.vx = 0.0; b.vy = 0.0;
                b.range = if p.skull == SKULL_TINY { 1 } else { p.fire };
                b.fuse = if p.remote != 0 { 8.5 } else { 2.35 };
                b.remote = p.remote;
                b.kicking = 0; b.thrown = 0; b.throw_t = 0.0; b.anim = 0.0;
                b.pass_mask = pass_mask;
                self.ws.players[pid].bombs_out += 1;
                self.emit(EV_SFX, SFX_PLACE, 0, 0, 0);
                return true;
            }
        }
        false
    }

    /// Finds a guaranteed-open tile for a thrown bomb (Revenge Cart / Power Glove / Boss),
    /// preferring authentic Saturn forward bounce along (dc, dr), then expanding rings.
    /// NEVER lands inside T_HARD, T_PRESS, T_SOFT, T_KEG, or on top of an existing bomb!
    fn find_open_bomb_landing(&self, start_c: i32, start_r: i32, dc: i32, dr: i32) -> Option<(i32, i32)> {
        let min_c = self.ws.min_c as i32;
        let max_c = self.ws.max_c as i32;
        let min_r = self.ws.min_r as i32;
        let max_r = self.ws.max_r as i32;
        let sc = start_c.clamp(min_c, max_c);
        let sr = start_r.clamp(min_r, max_r);
        let is_open = |c: i32, r: i32| -> bool {
            c >= min_c && c <= max_c && r >= min_r && r <= max_r && !self.ws.is_solid_for(c, r, false, -1)
        };
        if is_open(sc, sr) { return Some((sc, sr)); }
        // 1. Authentic forward bounce along throw direction (dc, dr), then short back-step
        if dc != 0 || dr != 0 {
            for step in 1..16 {
                let nc = sc + dc * step;
                let nr = sr + dr * step;
                if nc < min_c || nc > max_c || nr < min_r || nr > max_r { break; }
                if is_open(nc, nr) { return Some((nc, nr)); }
            }
            for step in 1..6 {
                let nc = sc - dc * step;
                let nr = sr - dr * step;
                if nc < min_c || nc > max_c || nr < min_r || nr > max_r { break; }
                if is_open(nc, nr) { return Some((nc, nr)); }
            }
        }
        // 2. Deterministic expanding ring search around (sc, sr)
        for rad in 1i32..=10 {
            for dy in -rad..=rad {
                let rem = rad - dy.abs();
                let c1 = sc - rem;
                if is_open(c1, sr + dy) { return Some((c1, sr + dy)); }
                if rem > 0 {
                    let c2 = sc + rem;
                    if is_open(c2, sr + dy) { return Some((c2, sr + dy)); }
                }
            }
        }
        None
    }

    pub fn try_special_action(&mut self, pid: usize) {
        let p = self.ws.players[pid];
        if p.alive == 0 || p.dying != 0 || p.revenge != 0 { return; }
        let tile = self.ws.tile;

        // 1. Remote Detonate oldest remote bomb owned by player
        if p.remote != 0 {
            for bi in 0..MAX_BOMBS {
                let b = self.ws.bombs[bi];
                if b.active != 0 && b.owner_id == pid as i8 && b.remote != 0 && b.thrown == 0 {
                    self.explode_bomb(bi);
                    return;
                }
            }
        }

        // 2. Power Glove: lob bomb standing on or facing 3 tiles forward (bounces past pillars!)
        if p.glove != 0 {
            let pc = (p.x / tile) as i32;
            let pr = (p.y / tile) as i32;
            let (dc, dr) = match p.dir { DIR_U => (0,-1), DIR_D => (0,1), DIR_L => (-1,0), _ => (1,0) };
            for bi in 0..MAX_BOMBS {
                let b = self.ws.bombs[bi];
                if b.active != 0 && b.thrown == 0 && ((b.c as i32 == pc && b.r as i32 == pr) || (b.c as i32 == pc + dc && b.r as i32 == pr + dr)) {
                    let raw_c = b.c as i32 + dc * 3;
                    let raw_r = b.r as i32 + dr * 3;
                    if let Some((tc, tr)) = self.find_open_bomb_landing(raw_c, raw_r, dc, dr) {
                        let mb = &mut self.ws.bombs[bi];
                        mb.thrown = 1; mb.kicking = 0; mb.vx = 0.0; mb.vy = 0.0;
                        mb.sx = mb.x; mb.sy = mb.y;
                        mb.tx = (tc as f32 + 0.5) * tile;
                        mb.ty = (tr as f32 + 0.5) * tile;
                        mb.throw_t = 0.0;
                        self.emit(EV_SFX, SFX_THROW, 0, 0, 0);
                    }
                    return;
                }
            }
        }

        // 3. Tirra Dino Turbo Dash!
        if p.has_tirra != 0 && p.dash_t <= 0.0 && p.dash_cd <= 0.0 {
            self.ws.players[pid].dash_t = 0.55;
            self.ws.players[pid].dash_cd = 1.8;
            self.emit(EV_SFX, SFX_KICK, 0, 0, 0);
            self.emit(EV_BURST, p.x as i32, (p.y + 8.0) as i32, 0, 12); // cyan burst
            self.emit(EV_FLOAT, p.x as i32, (p.y - 24.0) as i32, FLT_TIRRA_DASH, 0);
            return;
        }

        // 4. Stop kicked bomb owned by player
        for b in &mut self.ws.bombs {
            if b.active != 0 && b.owner_id == pid as i8 && b.kicking != 0 {
                b.kicking = 0; b.vx = 0.0; b.vy = 0.0;
                b.c = (b.x / tile) as u8; b.r = (b.y / tile) as u8;
                b.x = (b.c as f32 + 0.5) * tile; b.y = (b.r as f32 + 0.5) * tile;
            }
        }
    }

    fn add_flame(&mut self, c: u8, r: u8, dir: u8, is_tip: bool, is_center: bool, owner_id: i8) {
        for f in &mut self.ws.flames {
            if f.active == 0 {
                f.active = 1;
                f.c = c; f.r = r; f.dir = dir;
                f.is_tip = if is_tip { 1 } else { 0 };
                f.is_center = if is_center { 1 } else { 0 };
                f.owner_id = owner_id;
                f.timer = 0.48; f.max_timer = 0.48;
                return;
            }
        }
    }

    fn add_soft_break(&mut self, c: u8, r: u8) {
        for br in &mut self.ws.breaks {
            if br.active == 0 {
                br.active = 1; br.c = c; br.r = r; br.t = 0.30; br.max_t = 0.30;
                return;
            }
        }
    }

    fn maybe_drop_item(&mut self, c: u8, r: u8) {
        if self.ws.is_no_soft(c as usize, r as usize) { return; }
        let drop_chance = if self.ws.mode == MODE_STORY { 0.36 } else { 0.44 };
        if self.ws.rng.next_f32() > drop_chance { return; }
        let egg_rate = if self.ws.rich_eggs != 0 { 0.24 } else { 0.10 };
        let roll = self.ws.rng.next_f32();
        let kind = if roll < egg_rate { PU_EGG }
            else if roll < egg_rate + 0.24 { PU_FIRE }
            else if roll < egg_rate + 0.46 { PU_BOMB }
            else if roll < egg_rate + 0.62 { PU_SPEED }
            else if roll < egg_rate + 0.74 { PU_KICK }
            else if roll < egg_rate + 0.82 { PU_GLOVE }
            else if roll < egg_rate + 0.89 { PU_REMOTE }
            else if roll < egg_rate + 0.93 { PU_FULLFIRE }
            else if roll < egg_rate + 0.96 { PU_PASS }
            else if self.ws.mode == MODE_STORY { PU_FIRE } else { PU_SKULL };
        self.add_item(c, r, kind);
    }

    pub fn explode_bomb(&mut self, bi: usize) {
        let bomb = self.ws.bombs[bi];
        if bomb.active == 0 { return; }
        self.ws.bombs[bi].active = 0;

        if bomb.owner_id >= 0 && (bomb.owner_id as usize) < self.ws.player_count as usize {
            let p = &mut self.ws.players[bomb.owner_id as usize];
            if p.bombs_out > 0 { p.bombs_out -= 1; }
        }

        self.emit(EV_SFX, SFX_BOOM, 0, 0, 0);
        self.ws.shake_t = 0.22;
        self.ws.shake_mag = (2.5 + bomb.range as f32 * 0.45).min(7.0);
        self.emit(EV_BURST, bomb.x as i32, bomb.y as i32, 1, 10); // orange burst

        let c0 = (bomb.c as i32).clamp(0, self.ws.cols as i32 - 1);
        let r0 = (bomb.r as i32).clamp(0, self.ws.rows as i32 - 1);
        let tile = self.ws.tile;
        self.add_flame(c0 as u8, r0 as u8, DIR_C, false, true, bomb.owner_id);

        for &(d_name, dc, dr) in &[(DIR_U,0,-1),(DIR_D,0,1),(DIR_L,-1,0),(DIR_R,1,0)] {
            for dist in 1..=(bomb.range as i32) {
                let nc = c0 + dc * dist;
                let nr = r0 + dr * dist;
                let cell = self.ws.cell(nc, nr);
                if cell == T_HARD || cell == T_PRESS { break; }

                if cell == T_CORE {
                    // Authentic 1997 Saturn Bomberman Core Mechanism Pod (+500 pts, unlocks Exit Portal when all cleared!)
                    self.ws.set_cell(nc as usize, nr as usize, T_FLOOR);
                    self.add_flame(nc as u8, nr as u8, d_name, true, false, bomb.owner_id);
                    let fx = ((nc as f32 + 0.5) * tile) as i32;
                    let fy = ((nr as f32 + 0.5) * tile) as i32;
                    self.ws.score += 500;
                    self.emit(EV_SFX, SFX_BOSSHIT, 0, 0, 0);
                    self.emit(EV_BURST, fx, fy, 2, 16);
                    self.emit(EV_FLOAT, fx, fy - 14, FLT_SCORE, 500);
                    self.maybe_drop_item(nc as u8, nr as u8);
                    if self.ws.cores_left > 0 {
                        self.ws.cores_left -= 1;
                        if self.ws.cores_left == 0 && self.ws.has_exit != 0 {
                            self.ws.exit_revealed = 1;
                            let ec = self.ws.exit_c as usize;
                            let er = self.ws.exit_r as usize;
                            let ecell = self.ws.cell(ec as i32, er as i32);
                            if ecell == T_SOFT || ecell == T_KEG {
                                self.ws.set_cell(ec, er, T_FLOOR);
                            }
                            self.emit(EV_BANNER, 5, 0, 0, 0); // All Core Pods destroyed -> Exit Portal unlocked!
                        }
                    }
                    break;
                }

                if cell == T_SOFT || cell == T_KEG {
                    self.ws.set_cell(nc as usize, nr as usize, T_FLOOR);
                    self.add_soft_break(nc as u8, nr as u8);
                    self.add_flame(nc as u8, nr as u8, d_name, true, false, bomb.owner_id);
                    let fx = ((nc as f32 + 0.5) * tile) as i32;
                    let fy = ((nr as f32 + 0.5) * tile) as i32;
                    self.emit(EV_BURST, fx, fy, 2, 8); // gold crumb burst

                    if self.ws.has_exit != 0 && self.ws.exit_c as i32 == nc && self.ws.exit_r as i32 == nr {
                        self.ws.exit_revealed = 1;
                        self.emit(EV_FLOAT, fx, (nr as f32 * tile) as i32, FLT_EXIT, 0);
                    } else if cell == T_KEG {
                        // Powder Keg chains an immediate 3-tile blast!
                        for nb in &mut self.ws.bombs {
                            if nb.active == 0 {
                                nb.active = 1; nb.owner_id = bomb.owner_id;
                                nb.c = nc as u8; nb.r = nr as u8;
                                nb.x = (nc as f32 + 0.5) * tile; nb.y = (nr as f32 + 0.5) * tile;
                                nb.vx = 0.0; nb.vy = 0.0; nb.range = 3; nb.fuse = 0.06;
                                nb.remote = 0; nb.kicking = 0; nb.thrown = 0; nb.pass_mask = 0; nb.anim = 0.0;
                                break;
                            }
                        }
                    } else {
                        self.maybe_drop_item(nc as u8, nr as u8);
                    }
                    break;
                }

                // Destroy exposed floor items
                for i in 0..MAX_ITEMS {
                    if self.ws.items[i].active != 0 && self.ws.items[i].c as i32 == nc && self.ws.items[i].r as i32 == nr {
                        self.ws.items[i].active = 0;
                        self.emit(EV_BURST, ((nc as f32 + 0.5) * tile) as i32, ((nr as f32 + 0.5) * tile) as i32, 3, 6);
                    }
                }

                // Chain-detonate other bombs!
                for ob in &mut self.ws.bombs {
                    if ob.active != 0 && ob.thrown == 0 && ob.c as i32 == nc && ob.r as i32 == nr {
                        if ob.fuse > 0.06 { ob.fuse = 0.06; }
                        ob.remote = 0;
                    }
                }

                self.add_flame(nc as u8, nr as u8, d_name, dist == bomb.range as i32, false, bomb.owner_id);
            }
        }
    }

    pub fn apply_powerup(&mut self, pid: usize, kind: u8) {
        let px = self.ws.players[pid].x as i32;
        let py = self.ws.players[pid].y as i32;
        if kind == PU_SKULL {
            self.emit(EV_SFX, SFX_SKULL, 0, 0, 0);
            let curse = (1 + self.ws.rng.range_usize(4)) as u8;
            self.ws.players[pid].skull = curse;
            self.ws.players[pid].skull_t = 10.0;
            let flt = match curse { SKULL_FAST => FLT_SKULL_FAST, SKULL_SLOW => FLT_SKULL_SLOW, SKULL_AUTO => FLT_SKULL_AUTO, _ => FLT_SKULL_TINY };
            self.emit(EV_FLOAT, px, py - 16, flt, 0);
            return;
        }
        self.emit(EV_SFX, SFX_ITEM, 0, 0, 0);
        match kind {
            PU_FIRE => { self.ws.players[pid].fire = (self.ws.players[pid].fire + 1).min(8); self.emit(EV_FLOAT, px, py - 16, FLT_FIRE, 0); }
            PU_BOMB => { self.ws.players[pid].bombs_max = (self.ws.players[pid].bombs_max + 1).min(8); self.emit(EV_FLOAT, px, py - 16, FLT_BOMB, 0); }
            PU_SPEED => { self.ws.players[pid].speed = (self.ws.players[pid].speed + 1).min(5); self.emit(EV_FLOAT, px, py - 16, FLT_SPEED, 0); }
            PU_KICK => {
                self.ws.players[pid].kick = 1; self.emit(EV_FLOAT, px, py - 16, FLT_KICK, 0);
                if pid == 0 { self.emit(EV_TOAST, 1, 0, 0, 0); }
            }
            PU_GLOVE => {
                self.ws.players[pid].glove = 1; self.emit(EV_FLOAT, px, py - 16, FLT_GLOVE, 0);
                if pid == 0 { self.emit(EV_TOAST, 2, 0, 0, 0); }
            }
            PU_REMOTE => {
                self.ws.players[pid].remote = 1; self.emit(EV_FLOAT, px, py - 16, FLT_REMOTE, 0);
                if pid == 0 { self.emit(EV_TOAST, 3, 0, 0, 0); }
            }
            PU_PASS => { self.ws.players[pid].pass = 1; self.emit(EV_FLOAT, px, py - 16, FLT_PASS, 0); }
            PU_FULLFIRE => { self.ws.players[pid].fire = 8; self.emit(EV_FLOAT, px, py - 16, FLT_FULLFIRE, 0); }
            PU_EGG => {
                self.ws.players[pid].has_tirra = 1;
                self.ws.players[pid].hatch_t = 0.42;
                self.ws.players[pid].dash_cd = 0.0;
                if self.ws.players[pid].invuln < 0.8 { self.ws.players[pid].invuln = 0.8; }
                self.emit(EV_FLOAT, px, py - 26, FLT_TIRRA_HATCH, 0);
                self.emit(EV_BURST, px, py, 0, 16);
                self.emit(EV_BURST, px, py, 2, 12);
                if pid == 0 { self.emit(EV_TOAST, 4, 0, 0, 0); }
            }
            _ => {}
        }
        if self.ws.mode == MODE_STORY && pid == 0 { self.ws.score += 100; }
    }

    pub fn damage_player(&mut self, pid: usize, killer_id: i8) {
        let p = self.ws.players[pid];
        if p.alive == 0 || p.dying != 0 || p.invuln > 0.0 || p.revenge != 0 { return; }
        let px = p.x as i32; let py = p.y as i32;
        // Tirra absorbs 1 fatal hit!
        if p.has_tirra != 0 {
            self.ws.players[pid].has_tirra = 0;
            self.ws.players[pid].invuln = 2.0;
            self.emit(EV_SFX, SFX_BOSSHIT, 0, 0, 0);
            self.emit(EV_BURST, px, py, 0, 14);
            self.emit(EV_FLOAT, px, py - 16, FLT_TIRRA_SHIELD, 0);
            return;
        }
        if p.hp > 1 {
            self.ws.players[pid].hp -= 1;
            self.ws.players[pid].invuln = 2.2;
            self.emit(EV_SFX, SFX_DIE, 0, 0, 0);
            self.ws.shake_t = 0.25; self.ws.shake_mag = 5.0;
            self.emit(EV_FLOAT, px, py - 16, FLT_HP_LEFT, self.ws.players[pid].hp as i32);
            return;
        }
        self.ws.players[pid].dying = 1;
        self.ws.players[pid].death_t = 0.85;
        self.emit(EV_SFX, SFX_DIE, 0, 0, 0);
        self.emit(EV_BURST, px, py, 3, 16);

        // Revenge Cart instant respawn on elimination!
        if self.ws.mode != MODE_STORY && killer_id >= 0 && killer_id != pid as i8 {
            let kid = killer_id as usize;
            if kid < self.ws.player_count as usize && self.ws.players[kid].revenge != 0 {
                let k = &mut self.ws.players[kid];
                k.revenge = 0; k.alive = 1; k.dying = 0;
                k.x = p.x; k.y = p.y;
                k.invuln = 2.4;
                if k.bombs_max < 2 { k.bombs_max = 2; }
                if k.fire < 2 { k.fire = 2; }
                self.emit(EV_FLOAT, px, py - 22, FLT_REVENGE, kid as i32);
                self.emit(EV_SFX, SFX_ITEM, 0, 0, 0);
            }
        }
    }

    fn move_bomber(&mut self, pid: usize, vx: f32, vy: f32, dt: f32) {
        let tile = self.ws.tile;
        let rad = (tile * 0.325).round();
        let max_nudge_off = tile * 0.42;
        let pass_soft = self.ws.players[pid].pass != 0;
        let has_kick = self.ws.players[pid].kick != 0;

        for axis in 0..2 {
            let (dx, dy) = if axis == 0 { (vx * dt, 0.0) } else { (0.0, vy * dt) };
            if dx == 0.0 && dy == 0.0 { continue; }
            let px = self.ws.players[pid].x;
            let py = self.ws.players[pid].y;
            let nx = px + dx;
            let ny = py + dy;

            let mut blocked = false;
            let mut hit_c = -1i32;
            let mut hit_r = -1i32;
            for &(ox, oy) in &[(-rad,-rad),(rad,-rad),(-rad,rad),(rad,rad)] {
                let c = ((nx + ox) / tile).floor() as i32;
                let r = ((ny + oy) / tile).floor() as i32;
                if self.ws.is_solid_for(c, r, pass_soft, pid as i32) {
                    blocked = true; hit_c = c; hit_r = r; break;
                }
            }

            if !blocked {
                self.ws.players[pid].x = nx;
                self.ws.players[pid].y = ny;
                continue;
            }

            // Kick bomb if player has Kick Boot!
            if has_kick && hit_c >= 0 {
                for b in &mut self.ws.bombs {
                    if b.active != 0 && b.thrown == 0 && b.kicking == 0 && b.c as i32 == hit_c && b.r as i32 == hit_r && (b.pass_mask & (1u8 << pid)) == 0 {
                        b.kicking = 1;
                        b.vx = if dx > 0.0 { 260.0 } else if dx < 0.0 { -260.0 } else { 0.0 };
                        b.vy = if dy > 0.0 { 260.0 } else if dy < 0.0 { -260.0 } else { 0.0 };
                        self.emit(EV_SFX, SFX_KICK, 0, 0, 0);
                        break;
                    }
                }
            }

            // Check if currently overlapping any solid -> Emergency Self-Unstick toward current tile center!
            let mut cur_blocked = false;
            for &(ox, oy) in &[(-rad,-rad),(rad,-rad),(-rad,rad),(rad,rad)] {
                let c = ((px + ox) / tile).floor() as i32;
                let r = ((py + oy) / tile).floor() as i32;
                if self.ws.is_solid_for(c, r, pass_soft, pid as i32) { cur_blocked = true; break; }
            }
            if cur_blocked {
                let cx = ((px / tile).floor() + 0.5) * tile;
                let cy = ((py / tile).floor() + 0.5) * tile;
                let pull = 160.0 * dt;
                let sx = cx - px; let sy = cy - py;
                if sx.abs() > 0.2 { self.ws.players[pid].x += sx.signum() * sx.abs().min(pull); }
                if sy.abs() > 0.2 { self.ws.players[pid].y += sy.signum() * sy.abs().min(pull); }
                continue;
            }

            // Silky-Smooth Saturn Corner-Nudge!
            let nudge = 135.0 * dt;
            if dx != 0.0 {
                let rc = ((py / tile).floor() + 0.5) * tile;
                let off = py - rc;
                if off.abs() > 2.0 && off.abs() <= max_nudge_off {
                    let try_y = py - off.signum() * off.abs().min(nudge);
                    let mut ok = true;
                    for &(ox, oy) in &[(-rad,-rad),(rad,-rad),(-rad,rad),(rad,rad)] {
                        if self.ws.is_solid_for(((px + ox) / tile).floor() as i32, ((try_y + oy) / tile).floor() as i32, pass_soft, pid as i32) {
                            ok = false; break;
                        }
                    }
                    if ok { self.ws.players[pid].y = try_y; }
                }
            } else if dy != 0.0 {
                let cc = ((px / tile).floor() + 0.5) * tile;
                let off = px - cc;
                if off.abs() > 2.0 && off.abs() <= max_nudge_off {
                    let try_x = px - off.signum() * off.abs().min(nudge);
                    let mut ok = true;
                    for &(ox, oy) in &[(-rad,-rad),(rad,-rad),(-rad,rad),(rad,rad)] {
                        if self.ws.is_solid_for(((try_x + ox) / tile).floor() as i32, ((py + oy) / tile).floor() as i32, pass_soft, pid as i32) {
                            ok = false; break;
                        }
                    }
                    if ok { self.ws.players[pid].x = try_x; }
                }
            }
        }
    }

    fn update_revenge_cart(&mut self, pid: usize, dt: f32, human_inp: u32) {
        let cols = self.ws.cols as f32;
        let rows = self.ws.rows as f32;
        let tile = self.ws.tile;
        let perim = (cols - 1.0) * 2.0 + (rows - 1.0) * 2.0;
        self.ws.players[pid].rev_pos = (self.ws.players[pid].rev_pos + dt * 3.4) % perim;
        self.ws.players[pid].rev_cd -= dt;

        let mut pos = self.ws.players[pid].rev_pos;
        let (c, r, tdc, tdr, dir);
        if pos < cols - 1.0 { c = pos; r = 0.0; tdc = 0; tdr = 1; dir = DIR_R; }
        else if { pos -= cols - 1.0; pos < rows - 1.0 } { c = cols - 1.0; r = pos; tdc = -1; tdr = 0; dir = DIR_D; }
        else if { pos -= rows - 1.0; pos < cols - 1.0 } { c = (cols - 1.0) - pos; r = rows - 1.0; tdc = 0; tdr = -1; dir = DIR_L; }
        else { pos -= cols - 1.0; c = 0.0; r = (rows - 1.0) - pos; tdc = 1; tdr = 0; dir = DIR_U; }

        self.ws.players[pid].dir = dir;
        self.ws.players[pid].x = (c + 0.5) * tile;
        self.ws.players[pid].y = (r + 0.5) * tile;

        let is_human = self.ws.players[pid].is_human != 0;
        let want_throw = if is_human { (human_inp & INP_BOMB) != 0 } else { self.ws.players[pid].rev_cd <= 0.0 && self.ws.rng.next_f32() < 0.06 };
        if want_throw && self.ws.players[pid].rev_cd <= 0.0 {
            let dist = 2 + self.ws.rng.range_usize(4) as i32;
            let raw_c = c.round() as i32 + tdc * dist;
            let raw_r = r.round() as i32 + tdr * dist;
            if let Some((tc, tr)) = self.find_open_bomb_landing(raw_c, raw_r, tdc, tdr) {
                self.ws.players[pid].rev_cd = 2.6;
                let px = self.ws.players[pid].x; let py = self.ws.players[pid].y;
                for b in &mut self.ws.bombs {
                    if b.active == 0 {
                        b.active = 1; b.owner_id = pid as i8;
                        b.c = tc as u8; b.r = tr as u8;
                        b.x = px; b.y = py; b.sx = px; b.sy = py;
                        b.tx = (tc as f32 + 0.5) * tile; b.ty = (tr as f32 + 0.5) * tile;
                        b.vx = 0.0; b.vy = 0.0; b.range = 2; b.fuse = 2.1;
                        b.remote = 0; b.kicking = 0; b.thrown = 1; b.throw_t = 0.0; b.pass_mask = 0; b.anim = 0.0;
                        self.emit(EV_SFX, SFX_THROW, 0, 0, 0);
                        break;
                    }
                }
            }
        }
    }

    pub fn damage_boss(&mut self, dmg: i32) {
        if self.ws.boss.active == 0 || self.ws.boss.alive == 0 || self.ws.boss.invuln > 0.0 { return; }
        self.ws.boss.hp -= dmg;
        self.ws.boss.invuln = 0.95;
        let bx = self.ws.boss.x as i32; let by = self.ws.boss.y as i32;
        self.emit(EV_SFX, SFX_BOSSHIT, 0, 0, 0);
        self.ws.shake_t = 0.3; self.ws.shake_mag = 6.0;
        self.emit(EV_BURST, bx, by, 2, 18);
        self.emit(EV_FLOAT, bx, by - 44, FLT_BOSS_DMG, dmg);

        if self.ws.boss.phase == 1 && self.ws.boss.hp <= (self.ws.boss.max_hp + 1) / 2 && self.ws.boss.hp > 0 {
            self.ws.boss.phase = 2;
            self.emit(EV_SFX, SFX_HURRY, 0, 0, 0);
            self.emit(EV_BANNER, 2, 0, 0, 0); // Boss phase 2 overdrive banner!
            self.emit(EV_BURST, bx, by, 3, 26);
        }
        if self.ws.boss.hp <= 0 {
            self.ws.boss.alive = 0;
            self.ws.boss.dying_t = 1.8;
            for s in &mut self.ws.shots { s.active = 0; }
            self.ws.score += 3000 + (self.ws.world_idx as i32) * 1000;
            self.emit(EV_SFX, SFX_BOOM, 0, 0, 0);
            self.emit(EV_BANNER, 3, 0, 0, 0); // Boss defeated!
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let tile = self.ws.tile;
        let p1 = self.ws.players[0];
        let dmap = [(0,-1,DIR_U),(0,1,DIR_D),(-1,0,DIR_L),(1,0,DIR_R)];

        for ei in 0..MAX_ENEMIES {
            if self.ws.enemies[ei].active == 0 { continue; }
            self.ws.enemies[ei].anim += dt * 5.5;
            if self.ws.enemies[ei].invuln > 0.0 { self.ws.enemies[ei].invuln = (self.ws.enemies[ei].invuln - dt).max(0.0); }
            self.ws.enemies[ei].turn_cd -= dt;

            let e = self.ws.enemies[ei];
            let (dc, dr) = match e.dir { DIR_U => (0,-1), DIR_D => (0,1), DIR_L => (-1,0), _ => (1,0) };
            let nx = e.x + dc as f32 * e.speed * dt;
            let ny = e.y + dr as f32 * e.speed * dt;
            let ahead = tile * 0.35;
            let ac = ((nx + dc as f32 * ahead) / tile).floor() as i32;
            let ar = ((ny + dr as f32 * ahead) / tile).floor() as i32;
            let blocked = self.ws.is_solid_for(ac, ar, false, -1);

            let at_center = ((e.x % tile) - tile * 0.5).abs() < 3.5 && ((e.y % tile) - tile * 0.5).abs() < 3.5;
            if blocked || (at_center && e.turn_cd <= 0.0 && self.ws.rng.next_f32() < 0.25) {
                let cur_c = (e.x / tile).floor() as i32;
                let cur_r = (e.y / tile).floor() as i32;
                let mut ch = [0u8; 4];
                let mut cn = 0usize;
                for &(xdc, xdr, dn) in &dmap {
                    if !self.ws.is_solid_for(cur_c + xdc, cur_r + xdr, false, -1) {
                        ch[cn] = dn; cn += 1;
                    }
                }
                if cn > 0 {
                    let chosen = if p1.alive != 0 && self.ws.rng.next_f32() < e.smart {
                        let mut best_d = ch[0];
                        let mut best_dist = 1e9f32;
                        for k in 0..cn {
                            let dn = ch[k];
                            let (xdc, xdr) = match dn { DIR_U => (0,-1), DIR_D => (0,1), DIR_L => (-1,0), _ => (1,0) };
                            let tx = (cur_c + xdc) as f32 * tile + tile * 0.5;
                            let ty = (cur_r + xdr) as f32 * tile + tile * 0.5;
                            let d2 = (tx - p1.x) * (tx - p1.x) + (ty - p1.y) * (ty - p1.y);
                            if d2 < best_dist { best_dist = d2; best_d = dn; }
                        }
                        best_d
                    } else {
                        ch[self.ws.rng.range_usize(cn)]
                    };
                    self.ws.enemies[ei].dir = chosen;
                    self.ws.enemies[ei].x = (cur_c as f32 + 0.5) * tile;
                    self.ws.enemies[ei].y = (cur_r as f32 + 0.5) * tile;
                    self.ws.enemies[ei].turn_cd = 0.55;
                }
            } else {
                self.ws.enemies[ei].x = nx;
                self.ws.enemies[ei].y = ny;
            }

            let ex = self.ws.enemies[ei].x; let ey = self.ws.enemies[ei].y;
            if p1.alive != 0 && p1.dying == 0 {
                let dx = ex - p1.x; let dy = ey - p1.y;
                if dx * dx + dy * dy < (tile * 0.6) * (tile * 0.6) {
                    self.damage_player(0, -1);
                }
            }
        }
    }

    fn spawn_shot(&mut self, x: f32, y: f32, vx: f32, vy: f32, r: f32, col_idx: u8, life: f32, spin: bool) {
        for s in &mut self.ws.shots {
            if s.active == 0 {
                s.active = 1; s.x = x; s.y = y; s.vx = vx; s.vy = vy;
                s.r = r; s.col_idx = col_idx; s.life = life; s.spin = if spin { 1 } else { 0 };
                return;
            }
        }
    }

    fn update_boss(&mut self, dt: f32) {
        if self.ws.boss.active == 0 { return; }
        let p2 = self.ws.boss.phase == 2;
        self.ws.boss.anim += dt * if p2 { 9.0 } else { 5.0 };

        if self.ws.boss.alive == 0 {
            self.ws.boss.dying_t -= dt;
            if self.ws.rng.next_f32() < 0.35 {
                let ox = (self.ws.rng.next_f32() - 0.5) * 70.0;
                let oy = (self.ws.rng.next_f32() - 0.5) * 70.0;
                self.emit(EV_BURST, (self.ws.boss.x + ox) as i32, (self.ws.boss.y + oy) as i32, 1, 8);
                self.emit(EV_SFX, SFX_BOOM, 0, 0, 0);
            }
            if self.ws.boss.dying_t <= 0.0 {
                self.ws.boss.active = 0;
                self.complete_story_stage();
            }
            return;
        }

        if self.ws.boss.invuln > 0.0 { self.ws.boss.invuln = (self.ws.boss.invuln - dt).max(0.0); }
        let tile = self.ws.tile;
        let spd_mul = if p2 { 1.42 } else { 1.0 };
        let min_x = (self.ws.min_c as f32 + 1.2) * tile;
        let max_x = (self.ws.max_c as f32 - 0.2) * tile;
        let min_y = (self.ws.min_r as f32 + 1.2) * tile;
        let max_y = (self.ws.max_r as f32 - 0.6) * tile;

        self.ws.boss.x += self.ws.boss.vx * spd_mul * dt;
        self.ws.boss.y += self.ws.boss.vy * spd_mul * dt;
        if self.ws.boss.x < min_x || self.ws.boss.x > max_x {
            self.ws.boss.vx = -self.ws.boss.vx;
            self.ws.boss.x = self.ws.boss.x.clamp(min_x, max_x);
        }
        if self.ws.boss.y < min_y || self.ws.boss.y > max_y {
            self.ws.boss.vy = -self.ws.boss.vy;
            self.ws.boss.y = self.ws.boss.y.clamp(min_y, max_y);
        }

        let p1 = self.ws.players[0];
        self.ws.boss.atk_timer -= dt;
        if self.ws.boss.atk_timer <= 0.0 && p1.alive != 0 {
            let bid = self.ws.boss.id;
            self.ws.boss.atk_timer = (if p2 { 1.9 } else { 2.8 }) - (bid as f32) * 0.12;
            let bx = self.ws.boss.x; let by = self.ws.boss.y;
            let ang = (p1.y - by).atan2(p1.x - bx);
            match bid {
                0 => {
                    for &da in &[-0.32f32, 0.0, 0.32] {
                        self.spawn_shot(bx, by, (ang + da).cos() * 170.0, (ang + da).sin() * 170.0, 10.0, 0, 3.4, false);
                    }
                }
                1 => {
                    let n = if p2 { 8 } else { 4 };
                    for k in 0..n {
                        let a = core::f32::consts::TAU * (k as f32) / (n as f32) + self.ws.boss.anim * 0.2;
                        self.spawn_shot(bx, by, a.cos() * 195.0, a.sin() * 195.0, 9.0, 1, 3.2, true);
                    }
                    self.ws.boss.vx = ang.cos() * 125.0;
                    self.ws.boss.vy = ang.sin() * 125.0;
                }
                2 => {
                    let drops = if p2 { 3 } else { 2 };
                    for _ in 0..drops {
                        let tc = 2 + self.ws.rng.range_usize((self.ws.cols as usize).saturating_sub(4).max(1)) as u8;
                        let tr = 2 + self.ws.rng.range_usize((self.ws.rows as usize).saturating_sub(4).max(1)) as u8;
                        for nb in &mut self.ws.bombs {
                            if nb.active == 0 {
                                nb.active = 1; nb.owner_id = -99; nb.c = tc; nb.r = tr;
                                nb.x = bx; nb.y = by; nb.sx = bx; nb.sy = by;
                                nb.tx = (tc as f32 + 0.5) * tile; nb.ty = (tr as f32 + 0.5) * tile;
                                nb.vx = 0.0; nb.vy = 0.0; nb.range = 3; nb.fuse = 2.0;
                                nb.remote = 0; nb.kicking = 0; nb.thrown = 1; nb.throw_t = 0.0; nb.pass_mask = 0; nb.anim = 0.0;
                                break;
                            }
                        }
                    }
                    self.emit(EV_SFX, SFX_THROW, 0, 0, 0);
                }
                3 => {
                    for &da in &[-0.4f32, -0.2, 0.0, 0.2, 0.4] {
                        self.spawn_shot(bx, by, (ang + da).cos() * 185.0, (ang + da).sin() * 185.0, 12.0, 2, 3.0, false);
                    }
                }
                _ => {
                    let n = if p2 { 10 } else { 6 };
                    for k in 0..n {
                        let a = core::f32::consts::TAU * (k as f32) / (n as f32) + self.ws.boss.anim * 0.4;
                        self.spawn_shot(bx, by, a.cos() * 180.0, a.sin() * 180.0, 10.0, 3, 3.6, false);
                    }
                    if p2 {
                        let tc = ((p1.x / tile) as i32).clamp(1, self.ws.cols as i32 - 2) as u8;
                        let tr = ((p1.y / tile) as i32).clamp(1, self.ws.rows as i32 - 2) as u8;
                        for nb in &mut self.ws.bombs {
                            if nb.active == 0 {
                                nb.active = 1; nb.owner_id = -99; nb.c = tc; nb.r = tr;
                                nb.x = bx; nb.y = by; nb.sx = bx; nb.sy = by;
                                nb.tx = (tc as f32 + 0.5) * tile; nb.ty = (tr as f32 + 0.5) * tile;
                                nb.vx = 0.0; nb.vy = 0.0; nb.range = 3; nb.fuse = 1.9;
                                nb.remote = 0; nb.kicking = 0; nb.thrown = 1; nb.throw_t = 0.0; nb.pass_mask = 0; nb.anim = 0.0;
                                break;
                            }
                        }
                    }
                }
            }
            self.emit(EV_SFX, SFX_KICK, 0, 0, 0);
        }

        // Update Boss Projectiles
        for si in 0..MAX_SHOTS {
            if self.ws.shots[si].active == 0 { continue; }
            self.ws.shots[si].x += self.ws.shots[si].vx * dt;
            self.ws.shots[si].y += self.ws.shots[si].vy * dt;
            self.ws.shots[si].life -= dt;
            let s = self.ws.shots[si];
            let sc = (s.x / tile).floor() as i32;
            let sr = (s.y / tile).floor() as i32;
            if s.life <= 0.0 || self.ws.cell(sc, sr) == T_HARD {
                self.ws.shots[si].active = 0; continue;
            }
            if p1.alive != 0 && p1.dying == 0 {
                let dx = s.x - p1.x; let dy = s.y - p1.y;
                if dx * dx + dy * dy < (s.r + 12.0) * (s.r + 12.0) {
                    self.ws.shots[si].active = 0;
                    self.damage_player(0, -1);
                }
            }
        }

        // Boss Body Contact
        if p1.alive != 0 && p1.dying == 0 {
            if (self.ws.boss.x - p1.x).abs() < self.ws.boss.w * 0.44 && (self.ws.boss.y - p1.y).abs() < self.ws.boss.h * 0.44 {
                self.damage_player(0, -1);
            }
        }
    }

    fn complete_story_stage(&mut self) {
        let p1 = self.ws.players[0];
        let stars = if p1.hp >= 3 { 3 } else if p1.hp == 2 { 2 } else { 1 };
        self.ws.score += (self.ws.timer * 10.0).round() as i32;
        self.ws.screen = SCR_STAGE_CLEAR;
        let is_final = if self.ws.world_idx == 4 && self.ws.stage_idx == 3 { 1 } else { 0 };
        self.emit(EV_STAGE_CLEAR, stars, self.ws.score, is_final, 0);
    }

    pub fn step(&mut self, dt: f32, inp1: u32, inp2: u32, inp3: u32) {
        self.ws.tick += dt;
        if self.ws.shake_t > 0.0 { self.ws.shake_t = (self.ws.shake_t - dt).max(0.0); }

        for br in &mut self.ws.breaks {
            if br.active != 0 {
                br.t -= dt;
                if br.t <= 0.0 { br.active = 0; }
            }
        }
        if self.ws.screen != SCR_PLAYING {
            self.sync_render_views();
            return;
        }
        self.ws.frame = self.ws.frame.wrapping_add(1);

        // Countdown Timer + Sudden Death Hurry Up Spiral Pressure Blocks!
        self.ws.timer = (self.ws.timer - dt).max(0.0);
        let tile = self.ws.tile;
        if self.ws.mode != MODE_STORY && self.ws.hurry_up == 0 && self.ws.timer <= 45.0 {
            self.ws.hurry_up = 1;
            self.emit(EV_SFX, SFX_HURRY, 0, 0, 0);
            self.emit(EV_BANNER, 1, 0, 0, 0); // HURRY UP!
        }
        if self.ws.hurry_up != 0 && (self.ws.spiral_idx as usize) < (self.ws.spiral_len as usize).saturating_sub(12) {
            self.ws.spiral_timer += dt;
            if self.ws.spiral_timer >= 0.42 {
                self.ws.spiral_timer = 0.0;
                let si = self.ws.spiral_idx as usize;
                self.ws.spiral_idx += 1;
                let sc = self.ws.spiral_c[si];
                let sr = self.ws.spiral_r[si];
                self.ws.set_cell(sc as usize, sr as usize, T_PRESS);
                self.emit(EV_BURST, ((sc as f32 + 0.5) * tile) as i32, ((sr as f32 + 0.5) * tile) as i32, 4, 8);
                for pid in 0..self.ws.player_count as usize {
                    let p = self.ws.players[pid];
                    if p.alive != 0 && p.dying == 0 && p.revenge == 0 && (p.x / tile) as u8 == sc && (p.y / tile) as u8 == sr {
                        self.ws.players[pid].has_tirra = 0;
                        self.ws.players[pid].hp = 1;
                        self.ws.players[pid].invuln = 0.0;
                        self.damage_player(pid, -1);
                    }
                }
                for b in &mut self.ws.bombs { if b.active != 0 && b.c == sc && b.r == sr { b.active = 0; } }
                for it in &mut self.ws.items { if it.active != 0 && it.c == sc && it.r == sr { it.active = 0; } }
            }
        }

        // Build Tactical Danger Map once per tick for all AI bots!
        let mut danger = [0u8; MAX_GRID];
        build_danger_grid(&self.ws, &mut danger);

        // Update Players
        let pcount = self.ws.player_count as usize;
        for pid in 0..pcount {
            if self.ws.players[pid].invuln > 0.0 { self.ws.players[pid].invuln = (self.ws.players[pid].invuln - dt).max(0.0); }
            if self.ws.players[pid].hatch_t > 0.0 { self.ws.players[pid].hatch_t = (self.ws.players[pid].hatch_t - dt).max(0.0); }
            if self.ws.players[pid].dash_t > 0.0 {
                self.ws.players[pid].dash_t = (self.ws.players[pid].dash_t - dt).max(0.0);
                if self.ws.rng.next_f32() < 0.6 {
                    self.emit(EV_BURST, self.ws.players[pid].x as i32, (self.ws.players[pid].y + 8.0) as i32, 0, 1);
                }
            }
            if self.ws.players[pid].dash_cd > 0.0 { self.ws.players[pid].dash_cd = (self.ws.players[pid].dash_cd - dt).max(0.0); }
            if self.ws.players[pid].warp_cd > 0.0 { self.ws.players[pid].warp_cd = (self.ws.players[pid].warp_cd - dt).max(0.0); }
            if self.ws.players[pid].skull != SKULL_NONE {
                self.ws.players[pid].skull_t -= dt;
                if self.ws.players[pid].skull_t <= 0.0 {
                    self.ws.players[pid].skull = SKULL_NONE;
                    self.emit(EV_FLOAT, self.ws.players[pid].x as i32, (self.ws.players[pid].y - 16.0) as i32, FLT_SKULL_CLEAR, 0);
                }
            }

            if self.ws.players[pid].dying != 0 {
                self.ws.players[pid].death_t -= dt;
                if self.ws.players[pid].death_t <= 0.0 {
                    self.ws.players[pid].dying = 0;
                    self.ws.players[pid].alive = 0;
                    if self.ws.mode != MODE_STORY && self.ws.revenge_enabled != 0 {
                        self.ws.players[pid].revenge = 1;
                        self.ws.players[pid].rev_cd = 1.6;
                    }
                }
                continue;
            }

            let human_inp = match self.ws.players[pid].ctrl_slot { 1 => inp1, 2 => inp2, 3 => inp3, _ => 0 };
            if self.ws.players[pid].revenge != 0 {
                self.update_revenge_cart(pid, dt, human_inp);
                continue;
            }
            if self.ws.players[pid].alive == 0 { continue; }

            let inp = if self.ws.players[pid].is_human != 0 { human_inp } else { compute_ai_input(&mut self.ws, pid, dt, &danger) };

            let bomb_now = (inp & INP_BOMB) != 0;
            let spec_now = (inp & INP_SPEC) != 0;
            let bomb_tap = bomb_now && self.ws.players[pid].prev_bomb == 0;
            let spec_tap = spec_now && self.ws.players[pid].prev_spec == 0;
            self.ws.players[pid].prev_bomb = if bomb_now { 1 } else { 0 };
            self.ws.players[pid].prev_spec = if spec_now { 1 } else { 0 };

            if bomb_tap || self.ws.players[pid].skull == SKULL_AUTO { self.try_place_bomb(pid); }
            if spec_tap { self.try_special_action(pid); }

            let p = self.ws.players[pid];
            let mut spd = 122.0 + (p.speed.saturating_sub(1) as f32) * 20.0;
            if p.has_tirra != 0 { spd += 18.0; }
            if p.dash_t > 0.0 { spd *= 1.65; }
            if p.skull == SKULL_FAST { spd = 255.0; }
            else if p.skull == SKULL_SLOW { spd = 65.0; }

            let mut mx = (if (inp & INP_R) != 0 { 1 } else { 0 }) - (if (inp & INP_L) != 0 { 1 } else { 0 });
            let mut my = (if (inp & INP_D) != 0 { 1 } else { 0 }) - (if (inp & INP_U) != 0 { 1 } else { 0 });
            if mx != 0 && my != 0 {
                if p.dir == DIR_L || p.dir == DIR_R { mx = 0; } else { my = 0; }
            }
            let mut new_dir = p.dir;
            if mx < 0 { new_dir = DIR_L; }
            else if mx > 0 { new_dir = DIR_R; }
            else if my < 0 { new_dir = DIR_U; }
            else if my > 0 { new_dir = DIR_D; }
            self.ws.players[pid].dir = new_dir;

            // Tirra Turbo Dash auto-propels forward even on a single tap!
            if p.dash_t > 0.0 && mx == 0 && my == 0 {
                match new_dir { DIR_L => mx = -1, DIR_R => mx = 1, DIR_U => my = -1, _ => my = 1 }
            }

            let cur_c = (p.x / tile).floor() as i32;
            let cur_r = (p.y / tile).floor() as i32;
            let (push_x, push_y) = match self.ws.cell(cur_c, cur_r) {
                T_CONV_R => (52.0, 0.0), T_CONV_L => (-52.0, 0.0),
                T_CONV_U => (0.0, -52.0), T_CONV_D => (0.0, 52.0),
                _ => (0.0, 0.0),
            };

            let moving = mx != 0 || my != 0;
            self.ws.players[pid].moving = if moving { 1 } else { 0 };
            if moving { self.ws.players[pid].anim += dt * (spd / 16.0); } else { self.ws.players[pid].anim = 0.0; }

            self.move_bomber(pid, mx as f32 * spd + push_x, my as f32 * spd + push_y, dt);

            // Exact AABB Bomb Pass-Through Exit Check -> ZERO STUCK at 60/120/144/240Hz!
            let p_after = self.ws.players[pid];
            let p_rad = (tile * 0.325).round() + 1.0;
            let bit = 1u8 << (pid as u8);
            for b in &mut self.ws.bombs {
                if b.active != 0 && (b.pass_mask & bit) != 0 {
                    let bx0 = b.c as f32 * tile; let bx1 = bx0 + tile;
                    let by0 = b.r as f32 * tile; let by1 = by0 + tile;
                    let overlaps = p_after.x + p_rad > bx0 && p_after.x - p_rad < bx1 &&
                                   p_after.y + p_rad > by0 && p_after.y - p_rad < by1;
                    if !overlaps { b.pass_mask &= !bit; }
                }
            }

            // Warp Portal Check
            let nc = (p_after.x / tile).floor() as i32;
            let nr = (p_after.y / tile).floor() as i32;
            if self.ws.cell(nc, nr) == T_WARP && p_after.warp_cd <= 0.0 && self.ws.warp_count >= 2 {
                let mut others = [0usize; MAX_WARPS];
                let mut on = 0usize;
                for wi in 0..self.ws.warp_count as usize {
                    if self.ws.warps_c[wi] as i32 != nc || self.ws.warps_r[wi] as i32 != nr {
                        others[on] = wi; on += 1;
                    }
                }
                if on > 0 {
                    let pick = others[self.ws.rng.range_usize(on)];
                    self.ws.players[pid].x = (self.ws.warps_c[pick] as f32 + 0.5) * tile;
                    self.ws.players[pid].y = (self.ws.warps_r[pick] as f32 + 0.5) * tile;
                    self.ws.players[pid].warp_cd = 1.8;
                    self.emit(EV_BURST, self.ws.players[pid].x as i32, self.ws.players[pid].y as i32, 0, 10);
                    self.emit(EV_SFX, SFX_KICK, 0, 0, 0);
                }
            }

            // Item Pickup Check
            for ii in 0..MAX_ITEMS {
                if self.ws.items[ii].active != 0 && self.ws.items[ii].c as i32 == nc && self.ws.items[ii].r as i32 == nr {
                    let kind = self.ws.items[ii].kind;
                    self.ws.items[ii].active = 0;
                    self.apply_powerup(pid, kind);
                }
            }

            // Skull Curse Transfer
            if self.ws.players[pid].skull != SKULL_NONE {
                let sk = self.ws.players[pid].skull;
                let px = self.ws.players[pid].x; let py = self.ws.players[pid].y;
                for oid in 0..pcount {
                    if oid == pid { continue; }
                    let o = self.ws.players[oid];
                    if o.alive != 0 && o.dying == 0 && o.revenge == 0 && o.skull == SKULL_NONE {
                        let dx = o.x - px; let dy = o.y - py;
                        if dx * dx + dy * dy < (tile * 0.65) * (tile * 0.65) {
                            self.ws.players[oid].skull = sk;
                            self.ws.players[oid].skull_t = 9.0;
                            self.ws.players[pid].skull = SKULL_NONE;
                            self.ws.players[pid].skull_t = 0.0;
                            self.emit(EV_FLOAT, o.x as i32, (o.y - 16.0) as i32, FLT_SKULL_PASS, 0);
                            break;
                        }
                    }
                }
            }

            // Story Exit Portal Win Check!
            // Authentic Saturn Bomberman: when stage has Core Mechanism Pods, destroying all Core Pods unlocks Exit!
            if self.ws.mode == MODE_STORY && self.ws.has_exit != 0 && self.ws.exit_revealed != 0 {
                let exit_open = if self.ws.cores_total > 0 {
                    self.ws.cores_left == 0
                } else {
                    !self.ws.enemies.iter().any(|e| e.active != 0)
                };
                if exit_open && nc == self.ws.exit_c as i32 && nr == self.ws.exit_r as i32 {
                    self.complete_story_stage();
                    self.sync_render_views();
                    return;
                }
            }
        }

        // Update Bombs
        for bi in 0..MAX_BOMBS {
            if self.ws.bombs[bi].active == 0 { continue; }
            self.ws.bombs[bi].anim += dt * 7.0;
            if self.ws.bombs[bi].thrown != 0 {
                self.ws.bombs[bi].throw_t += dt * 2.8;
                if self.ws.bombs[bi].throw_t >= 1.0 {
                    let lc = (self.ws.bombs[bi].tx / tile).floor() as i32;
                    let lr = (self.ws.bombs[bi].ty / tile).floor() as i32;
                    let fdc = (self.ws.bombs[bi].tx - self.ws.bombs[bi].sx).signum() as i32;
                    let fdr = (self.ws.bombs[bi].ty - self.ws.bombs[bi].sy).signum() as i32;
                    if !self.ws.is_solid_for(lc, lr, false, -1) && lc >= self.ws.min_c as i32 && lc <= self.ws.max_c as i32 && lr >= self.ws.min_r as i32 && lr <= self.ws.max_r as i32 {
                        self.ws.bombs[bi].thrown = 0;
                        self.ws.bombs[bi].c = lc as u8;
                        self.ws.bombs[bi].r = lr as u8;
                        self.ws.bombs[bi].x = (lc as f32 + 0.5) * tile;
                        self.ws.bombs[bi].y = (lr as f32 + 0.5) * tile;
                    } else if let Some((nc, nr)) = self.find_open_bomb_landing(lc, lr, fdc, fdr) {
                        // Mid-flight cell became occupied -> authentic Saturn bounce-hop onto nearest open tile!
                        self.ws.bombs[bi].sx = self.ws.bombs[bi].tx;
                        self.ws.bombs[bi].sy = self.ws.bombs[bi].ty;
                        self.ws.bombs[bi].tx = (nc as f32 + 0.5) * tile;
                        self.ws.bombs[bi].ty = (nr as f32 + 0.5) * tile;
                        self.ws.bombs[bi].c = nc as u8;
                        self.ws.bombs[bi].r = nr as u8;
                        self.ws.bombs[bi].throw_t = 0.45;
                        self.emit(EV_SFX, SFX_KICK, 0, 0, 0);
                    } else {
                        // Arena 100% solid (end of Sudden Death) -> cleanly fizzle instead of embedding in a pillar!
                        self.ws.bombs[bi].active = 0;
                    }
                } else {
                    let t = self.ws.bombs[bi].throw_t;
                    self.ws.bombs[bi].x = self.ws.bombs[bi].sx + (self.ws.bombs[bi].tx - self.ws.bombs[bi].sx) * t;
                    self.ws.bombs[bi].y = self.ws.bombs[bi].sy + (self.ws.bombs[bi].ty - self.ws.bombs[bi].sy) * t;
                }
                continue;
            }

            if self.ws.bombs[bi].kicking == 0 {
                match self.ws.cell(self.ws.bombs[bi].c as i32, self.ws.bombs[bi].r as i32) {
                    T_CONV_R => { self.ws.bombs[bi].kicking = 1; self.ws.bombs[bi].vx = 110.0; self.ws.bombs[bi].vy = 0.0; }
                    T_CONV_L => { self.ws.bombs[bi].kicking = 1; self.ws.bombs[bi].vx = -110.0; self.ws.bombs[bi].vy = 0.0; }
                    T_CONV_U => { self.ws.bombs[bi].kicking = 1; self.ws.bombs[bi].vx = 0.0; self.ws.bombs[bi].vy = -110.0; }
                    T_CONV_D => { self.ws.bombs[bi].kicking = 1; self.ws.bombs[bi].vx = 0.0; self.ws.bombs[bi].vy = 110.0; }
                    _ => {}
                }
            }

            if self.ws.bombs[bi].kicking != 0 {
                let b = self.ws.bombs[bi];
                let nx = b.x + b.vx * dt;
                let ny = b.y + b.vy * dt;
                let sx = if b.vx > 0.0 { 1.0 } else if b.vx < 0.0 { -1.0 } else { 0.0 };
                let sy = if b.vy > 0.0 { 1.0 } else if b.vy < 0.0 { -1.0 } else { 0.0 };
                let ac = ((nx + sx * 15.0) / tile).floor() as i32;
                let ar = ((ny + sy * 15.0) / tile).floor() as i32;
                let hc = self.ws.cell(ac, ar);
                let mut stop = hc == T_HARD || hc == T_SOFT || hc == T_KEG || hc == T_PRESS || hc == T_CORE;
                if !stop {
                    for oi in 0..MAX_BOMBS {
                        if oi != bi && self.ws.bombs[oi].active != 0 && self.ws.bombs[oi].thrown == 0 && self.ws.bombs[oi].c as i32 == ac && self.ws.bombs[oi].r as i32 == ar {
                            stop = true; break;
                        }
                    }
                }
                if !stop {
                    for pid in 0..pcount {
                        let pl = self.ws.players[pid];
                        if pl.alive != 0 && pl.revenge == 0 && (b.pass_mask & (1u8 << pid)) == 0 {
                            let dx = pl.x - nx; let dy = pl.y - ny;
                            if dx * dx + dy * dy < 22.0 * 22.0 { stop = true; break; }
                        }
                    }
                }
                if stop {
                    let fc = (b.x / tile).floor() as u8; let fr = (b.y / tile).floor() as u8;
                    self.ws.bombs[bi].kicking = 0; self.ws.bombs[bi].vx = 0.0; self.ws.bombs[bi].vy = 0.0;
                    self.ws.bombs[bi].c = fc; self.ws.bombs[bi].r = fr;
                    self.ws.bombs[bi].x = (fc as f32 + 0.5) * tile; self.ws.bombs[bi].y = (fr as f32 + 0.5) * tile;
                } else {
                    self.ws.bombs[bi].x = nx; self.ws.bombs[bi].y = ny;
                    self.ws.bombs[bi].c = (nx / tile).floor() as u8;
                    self.ws.bombs[bi].r = (ny / tile).floor() as u8;
                }
            }

            if self.ws.bombs[bi].remote == 0 {
                self.ws.bombs[bi].fuse -= dt;
                if self.ws.bombs[bi].fuse <= 0.0 {
                    self.explode_bomb(bi);
                }
            }
        }

        // Update Flames & Damage Entities!
        for fi in 0..MAX_FLAMES {
            if self.ws.flames[fi].active == 0 { continue; }
            self.ws.flames[fi].timer -= dt;
            if self.ws.flames[fi].timer <= 0.0 {
                self.ws.flames[fi].active = 0; continue;
            }
            let f = self.ws.flames[fi];
            for pid in 0..pcount {
                let p = self.ws.players[pid];
                if p.alive != 0 && p.dying == 0 && p.revenge == 0 && (p.x / tile).floor() as u8 == f.c && (p.y / tile).floor() as u8 == f.r {
                    self.damage_player(pid, f.owner_id);
                }
            }
            for ei in 0..MAX_ENEMIES {
                let e = self.ws.enemies[ei];
                if e.active != 0 && e.invuln <= 0.0 && (e.x / tile).floor() as u8 == f.c && (e.y / tile).floor() as u8 == f.r {
                    self.ws.enemies[ei].hp = self.ws.enemies[ei].hp.saturating_sub(1);
                    self.ws.enemies[ei].invuln = 0.55;
                    if self.ws.enemies[ei].hp == 0 {
                        self.ws.enemies[ei].active = 0;
                        self.ws.score += e.score;
                        self.emit(EV_BURST, e.x as i32, e.y as i32, 2, 12);
                        self.emit(EV_FLOAT, e.x as i32, (e.y - 12.0) as i32, FLT_SCORE, e.score);
                        self.emit(EV_SFX, SFX_BOSSHIT, 0, 0, 0);
                        if self.ws.has_exit != 0 && !self.ws.enemies.iter().any(|x| x.active != 0) {
                            self.ws.exit_revealed = 1;
                            self.emit(EV_BANNER, 4, 0, 0, 0); // All enemies cleared!
                        }
                    } else {
                        self.emit(EV_BURST, e.x as i32, e.y as i32, 5, 6);
                        self.emit(EV_SFX, SFX_BOSSHIT, 0, 0, 0);
                    }
                }
            }
            if self.ws.boss.active != 0 && self.ws.boss.alive != 0 && self.ws.boss.invuln <= 0.0 {
                let fx = (f.c as f32 + 0.5) * tile; let fy = (f.r as f32 + 0.5) * tile;
                if (fx - self.ws.boss.x).abs() < self.ws.boss.w * 0.55 && (fy - self.ws.boss.y).abs() < self.ws.boss.h * 0.55 {
                    self.damage_boss(1);
                }
            }
        }

        self.update_enemies(dt);
        self.update_boss(dt);

        // Win / Loss Checks
        if self.ws.screen == SCR_PLAYING {
            if self.ws.mode == MODE_STORY {
                let p1 = self.ws.players[0];
                if p1.alive == 0 && p1.dying == 0 {
                    self.ws.screen = SCR_ROUND_OVER;
                    self.emit(EV_ROUND_OVER, 0, -1, 1, 0); // Player defeated
                } else if self.ws.timer <= 0.0 {
                    self.ws.screen = SCR_ROUND_OVER;
                    self.emit(EV_ROUND_OVER, 0, -1, 2, 0); // Timeout
                }
            } else {
                let mut standing_cnt = 0;
                let mut last_winner: i8 = -1;
                for pid in 0..pcount {
                    let p = self.ws.players[pid];
                    if p.alive != 0 && p.dying == 0 && p.revenge == 0 {
                        standing_cnt += 1;
                        last_winner = pid as i8;
                    }
                }
                if standing_cnt <= 1 || self.ws.timer <= 0.0 {
                    self.ws.screen = SCR_ROUND_OVER;
                    if standing_cnt == 1 && last_winner >= 0 {
                        self.ws.winner_id = last_winner;
                        self.ws.battle_scores[last_winner as usize] += 1;
                        let series_over = if self.ws.battle_scores[last_winner as usize] >= self.ws.battle_rounds_win as i32 { 1 } else { 0 };
                        self.emit(EV_ROUND_OVER, 1, last_winner as i32, series_over, 0);
                    } else {
                        self.ws.winner_id = -1;
                        self.emit(EV_ROUND_OVER, 0, -1, 0, 0); // Draw
                    }
                }
            }
        }

        self.sync_render_views();
    }

    /// Packs current simulation state into zero-copy flat Int32Arrays for instant JS Canvas rendering!
    pub fn sync_render_views(&mut self) {
        let ws = &self.ws;
        self.meta_buf[0] = ws.screen as i32;
        self.meta_buf[1] = ws.mode as i32;
        self.meta_buf[2] = ws.cols as i32;
        self.meta_buf[3] = ws.rows as i32;
        self.meta_buf[4] = ws.tile as i32;
        self.meta_buf[5] = (ws.timer * 100.0) as i32;
        self.meta_buf[6] = ws.hurry_up as i32;
        self.meta_buf[7] = ws.score;
        self.meta_buf[8] = ws.has_exit as i32;
        self.meta_buf[9] = ws.exit_revealed as i32;
        self.meta_buf[10] = ws.exit_c as i32;
        self.meta_buf[11] = ws.exit_r as i32;
        self.meta_buf[12] = (ws.shake_t * 1000.0) as i32;
        self.meta_buf[13] = (ws.shake_mag * 100.0) as i32;
        self.meta_buf[14] = ws.frame as i32;
        self.meta_buf[15] = ws.checksum() as i32;
        self.meta_buf[16] = ws.player_count as i32;
        self.meta_buf[17] = ws.winner_id as i32;
        self.meta_buf[18] = (ws.tick * 1000.0) as i32;
        self.meta_buf[19] = ws.cores_left as i32;
        self.meta_buf[20] = ws.cores_total as i32;

        // Players (stride = 16 i32s)
        for i in 0..ws.player_count as usize {
            let p = &ws.players[i];
            let o = i * 16;
            let mut flags = 0;
            if p.alive != 0 { flags |= PF_ALIVE; }
            if p.dying != 0 { flags |= PF_DYING; }
            if p.revenge != 0 { flags |= PF_REVENGE; }
            if p.moving != 0 { flags |= PF_MOVING; }
            if p.has_tirra != 0 { flags |= PF_TIRRA; }
            if p.kick != 0 { flags |= PF_KICK; }
            if p.glove != 0 { flags |= PF_GLOVE; }
            if p.remote != 0 { flags |= PF_REMOTE; }
            if p.pass != 0 { flags |= PF_PASS; }
            if p.is_human != 0 { flags |= PF_HUMAN; }
            self.players_buf[o + 0] = (p.x * 100.0) as i32;
            self.players_buf[o + 1] = (p.y * 100.0) as i32;
            self.players_buf[o + 2] = p.dir as i32;
            self.players_buf[o + 3] = (p.anim * 100.0) as i32;
            self.players_buf[o + 4] = flags;
            self.players_buf[o + 5] = p.color_idx as i32;
            self.players_buf[o + 6] = p.ctrl_slot as i32;
            self.players_buf[o + 7] = p.hp as i32;
            self.players_buf[o + 8] = p.bombs_max as i32;
            self.players_buf[o + 9] = p.bombs_out as i32;
            self.players_buf[o + 10] = p.fire as i32;
            self.players_buf[o + 11] = p.speed as i32;
            self.players_buf[o + 12] = (p.dash_cd * 100.0) as i32;
            self.players_buf[o + 13] = ((p.dash_t * 100.0) as i32) | (((p.hatch_t * 100.0) as i32) << 16);
            self.players_buf[o + 14] = (p.invuln * 100.0) as i32;
            self.players_buf[o + 15] = (p.skull as i32) | (ws.battle_scores[i] << 8);
        }

        // Bombs (stride = 8)
        let mut bn = 0;
        for b in &ws.bombs {
            if b.active == 0 { continue; }
            let o = bn * 8;
            self.bombs_buf[o + 0] = (b.x * 100.0) as i32;
            self.bombs_buf[o + 1] = (b.y * 100.0) as i32;
            self.bombs_buf[o + 2] = b.c as i32;
            self.bombs_buf[o + 3] = b.r as i32;
            self.bombs_buf[o + 4] = (b.fuse * 100.0) as i32;
            self.bombs_buf[o + 5] = (b.anim * 100.0) as i32;
            self.bombs_buf[o + 6] = (b.remote as i32) | ((b.thrown as i32) << 1);
            self.bombs_buf[o + 7] = (b.throw_t * 1000.0) as i32;
            bn += 1;
        }
        self.bombs_vis_count = bn;

        // Flames (stride = 6)
        let mut fn_ = 0;
        for f in &ws.flames {
            if f.active == 0 { continue; }
            let o = fn_ * 6;
            self.flames_buf[o + 0] = f.c as i32;
            self.flames_buf[o + 1] = f.r as i32;
            self.flames_buf[o + 2] = f.dir as i32;
            self.flames_buf[o + 3] = (f.is_tip as i32) | ((f.is_center as i32) << 1);
            self.flames_buf[o + 4] = (f.timer * 1000.0) as i32;
            self.flames_buf[o + 5] = (f.max_timer * 1000.0) as i32;
            fn_ += 1;
        }
        self.flames_vis_count = fn_;

        // Items (stride = 4)
        let mut in_ = 0;
        for it in &ws.items {
            if it.active == 0 { continue; }
            let o = in_ * 4;
            self.items_buf[o + 0] = it.c as i32;
            self.items_buf[o + 1] = it.r as i32;
            self.items_buf[o + 2] = it.kind as i32;
            self.items_buf[o + 3] = (it.bob * 100.0) as i32;
            in_ += 1;
        }
        self.items_vis_count = in_;

        // Enemies (stride = 8)
        let mut en = 0;
        for e in &ws.enemies {
            if e.active == 0 { continue; }
            let o = en * 8;
            self.enemies_buf[o + 0] = (e.x * 100.0) as i32;
            self.enemies_buf[o + 1] = (e.y * 100.0) as i32;
            self.enemies_buf[o + 2] = e.kind as i32;
            self.enemies_buf[o + 3] = e.dir as i32;
            self.enemies_buf[o + 4] = (e.anim * 100.0) as i32;
            self.enemies_buf[o + 5] = e.hp as i32;
            self.enemies_buf[o + 6] = e.max_hp as i32;
            self.enemies_buf[o + 7] = (e.invuln * 100.0) as i32;
            en += 1;
        }
        self.enemies_vis_count = en;

        // Boss (12 i32s)
        let b = &ws.boss;
        self.boss_buf[0] = b.active as i32;
        self.boss_buf[1] = b.alive as i32;
        self.boss_buf[2] = b.id as i32;
        self.boss_buf[3] = b.phase as i32;
        self.boss_buf[4] = b.hp;
        self.boss_buf[5] = b.max_hp;
        self.boss_buf[6] = (b.x * 100.0) as i32;
        self.boss_buf[7] = (b.y * 100.0) as i32;
        self.boss_buf[8] = (b.anim * 100.0) as i32;
        self.boss_buf[9] = (b.invuln * 100.0) as i32;
        self.boss_buf[10] = (b.dying_t * 100.0) as i32;
        self.boss_buf[11] = b.w as i32;

        // Boss Shots (stride = 5)
        let mut sn = 0;
        for s in &ws.shots {
            if s.active == 0 { continue; }
            let o = sn * 5;
            self.shots_buf[o + 0] = (s.x * 100.0) as i32;
            self.shots_buf[o + 1] = (s.y * 100.0) as i32;
            self.shots_buf[o + 2] = s.r as i32;
            self.shots_buf[o + 3] = s.col_idx as i32;
            self.shots_buf[o + 4] = s.spin as i32;
            sn += 1;
        }
        self.shots_vis_count = sn;

        // Soft Breaks (stride = 4)
        let mut brn = 0;
        for br in &ws.breaks {
            if br.active == 0 { continue; }
            let o = brn * 4;
            self.breaks_buf[o + 0] = br.c as i32;
            self.breaks_buf[o + 1] = br.r as i32;
            self.breaks_buf[o + 2] = (br.t * 1000.0) as i32;
            self.breaks_buf[o + 3] = (br.max_t * 1000.0) as i32;
            brn += 1;
        }
        self.breaks_vis_count = brn;
    }
}
