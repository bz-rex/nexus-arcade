//! Fixed-memory #[repr(C)] deterministic data structures for Saturn Bomberman Rust/WASM Core.
//! Zero heap allocations inside the simulation loop -> instant ~12 KB rollback snapshots!

pub const MAX_COLS: usize = 19;
pub const MAX_ROWS: usize = 15;
pub const MAX_GRID: usize = MAX_COLS * MAX_ROWS; // 285 cells
pub const MAX_PLAYERS: usize = 8;
pub const MAX_BOMBS: usize = 48;
pub const MAX_FLAMES: usize = 192;
pub const MAX_ITEMS: usize = 64;
pub const MAX_ENEMIES: usize = 16;
pub const MAX_SHOTS: usize = 40;
pub const MAX_BREAKS: usize = 40;
pub const MAX_WARPS: usize = 8;
pub const MAX_EVENTS: usize = 64;
pub const ROLLBACK_SLOTS: usize = 16;

// Cell Types
pub const T_FLOOR: u8 = 0;
pub const T_HARD: u8 = 1;
pub const T_SOFT: u8 = 2;
pub const T_KEG: u8 = 3;
pub const T_WARP: u8 = 4;
pub const T_CONV_U: u8 = 5;
pub const T_CONV_D: u8 = 6;
pub const T_CONV_L: u8 = 7;
pub const T_CONV_R: u8 = 8;
pub const T_ICE: u8 = 9;
pub const T_PRESS: u8 = 10;
pub const T_CORE: u8 = 11; // Stationary destructible +500pt Saturn Core Mechanism Pod (Saracen)!

// Powerup Types (matches saturn_powerups_16.png 0..9!)
pub const PU_FIRE: u8 = 0;
pub const PU_BOMB: u8 = 1;
pub const PU_SPEED: u8 = 2;
pub const PU_KICK: u8 = 3;
pub const PU_GLOVE: u8 = 4;
pub const PU_REMOTE: u8 = 5;
pub const PU_PASS: u8 = 6;
pub const PU_FULLFIRE: u8 = 7;
pub const PU_EGG: u8 = 8;
pub const PU_SKULL: u8 = 9;

// Directions
pub const DIR_D: u8 = 0;
pub const DIR_U: u8 = 1;
pub const DIR_L: u8 = 2;
pub const DIR_R: u8 = 3;
pub const DIR_C: u8 = 4;

// Input Bitmask
pub const INP_U: u32 = 1;
pub const INP_D: u32 = 2;
pub const INP_L: u32 = 4;
pub const INP_R: u32 = 8;
pub const INP_BOMB: u32 = 16;
pub const INP_SPEC: u32 = 32;

// Modes
pub const MODE_STORY: u8 = 0;
pub const MODE_BATTLE: u8 = 1;
pub const MODE_ONLINE: u8 = 2;

// Sim Screens
pub const SCR_PLAYING: u8 = 0;
pub const SCR_STAGE_CLEAR: u8 = 1;
pub const SCR_ROUND_OVER: u8 = 2;

// Skull Curses
pub const SKULL_NONE: u8 = 0;
pub const SKULL_FAST: u8 = 1;
pub const SKULL_SLOW: u8 = 2;
pub const SKULL_AUTO: u8 = 3;
pub const SKULL_TINY: u8 = 4;

// Event Kinds (emitted to thin JS Shell for Audio / Particles / Floating Text / UI!)
pub const EV_SFX: i32 = 1;
pub const EV_BURST: i32 = 2;
pub const EV_FLOAT: i32 = 3;
pub const EV_TOAST: i32 = 4;
pub const EV_BANNER: i32 = 5;
pub const EV_STAGE_CLEAR: i32 = 6;
pub const EV_ROUND_OVER: i32 = 7;

// SFX IDs
pub const SFX_PLACE: i32 = 0;
pub const SFX_BOOM: i32 = 1;
pub const SFX_ITEM: i32 = 2;
pub const SFX_KICK: i32 = 3;
pub const SFX_THROW: i32 = 4;
pub const SFX_DIE: i32 = 5;
pub const SFX_HURRY: i32 = 6;
pub const SFX_BOSSHIT: i32 = 7;
pub const SFX_SKULL: i32 = 8;

// Floating Text IDs
pub const FLT_FIRE: i32 = 1;
pub const FLT_BOMB: i32 = 2;
pub const FLT_SPEED: i32 = 3;
pub const FLT_KICK: i32 = 4;
pub const FLT_GLOVE: i32 = 5;
pub const FLT_REMOTE: i32 = 6;
pub const FLT_PASS: i32 = 7;
pub const FLT_FULLFIRE: i32 = 8;
pub const FLT_TIRRA_HATCH: i32 = 9;
pub const FLT_TIRRA_DASH: i32 = 10;
pub const FLT_TIRRA_SHIELD: i32 = 11;
pub const FLT_HP_LEFT: i32 = 12;
pub const FLT_REVENGE: i32 = 13;
pub const FLT_EXIT: i32 = 14;
pub const FLT_SCORE: i32 = 15;
pub const FLT_BOSS_DMG: i32 = 16;
pub const FLT_SKULL_FAST: i32 = 17;
pub const FLT_SKULL_SLOW: i32 = 18;
pub const FLT_SKULL_AUTO: i32 = 19;
pub const FLT_SKULL_TINY: i32 = 20;
pub const FLT_SKULL_CLEAR: i32 = 21;
pub const FLT_SKULL_PASS: i32 = 22;

// Player bitflags (for flat render view!)
pub const PF_ALIVE: i32 = 1 << 0;
pub const PF_DYING: i32 = 1 << 1;
pub const PF_REVENGE: i32 = 1 << 2;
pub const PF_MOVING: i32 = 1 << 3;
pub const PF_TIRRA: i32 = 1 << 4;
pub const PF_KICK: i32 = 1 << 5;
pub const PF_GLOVE: i32 = 1 << 6;
pub const PF_REMOTE: i32 = 1 << 7;
pub const PF_PASS: i32 = 1 << 8;
pub const PF_HUMAN: i32 = 1 << 9;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Rng {
    pub state: u32,
}

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Self { state: if seed == 0 { 0xA511_E9B3 } else { seed } }
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() & 0x00FF_FFFF) as f32 / 16777216.0
    }
    #[inline]
    pub fn range_usize(&mut self, n: usize) -> usize {
        if n <= 1 { return 0; }
        (self.next_u32() as usize) % n
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Player {
    pub id: u8,
    pub color_idx: u8,
    pub is_human: u8,
    pub ctrl_slot: u8, // 0=AI, 1=P1, 2=P2, 3=OnlineGuest
    pub dir: u8,
    pub moving: u8,
    pub alive: u8,
    pub dying: u8,
    pub revenge: u8,
    pub bombs_max: u8,
    pub bombs_out: u8,
    pub fire: u8,
    pub speed: u8,
    pub kick: u8,
    pub glove: u8,
    pub remote: u8,
    pub pass: u8,
    pub has_tirra: u8,
    pub skull: u8,
    pub hp: u8,
    pub max_hp: u8,
    pub prev_bomb: u8,
    pub prev_spec: u8,
    pub ai_dir: u8, // 0..3 or 255=none

    pub x: f32,
    pub y: f32,
    pub anim: f32,
    pub death_t: f32,
    pub invuln: f32,
    pub hatch_t: f32,
    pub skull_t: f32,
    pub dash_t: f32,
    pub dash_cd: f32,
    pub warp_cd: f32,
    pub rev_pos: f32,
    pub rev_cd: f32,
    pub ai_bomb_cd: f32,
}

impl Player {
    pub const fn empty() -> Self {
        Self {
            id: 0, color_idx: 0, is_human: 0, ctrl_slot: 0, dir: 0,
            moving: 0, alive: 0, dying: 0, revenge: 0,
            bombs_max: 0, bombs_out: 0, fire: 0, speed: 0,
            kick: 0, glove: 0, remote: 0, pass: 0, has_tirra: 0,
            skull: 0, hp: 0, max_hp: 0, prev_bomb: 0, prev_spec: 0, ai_dir: 0,
            x: 0.0, y: 0.0, anim: 0.0, death_t: 0.0, invuln: 0.0, hatch_t: 0.0,
            skull_t: 0.0, dash_t: 0.0, dash_cd: 0.0, warp_cd: 0.0,
            rev_pos: 0.0, rev_cd: 0.0, ai_bomb_cd: 0.0,
        }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Bomb {
    pub active: u8,
    pub owner_id: i8, // -99 for boss
    pub c: u8,
    pub r: u8,
    pub range: u8,
    pub remote: u8,
    pub kicking: u8,
    pub thrown: u8,
    pub pass_mask: u8, // bitmask of player IDs 0..7 currently allowed to walk through!
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub sx: f32,
    pub sy: f32,
    pub tx: f32,
    pub ty: f32,
    pub fuse: f32,
    pub throw_t: f32,
    pub anim: f32,
}

impl Bomb {
    pub const fn empty() -> Self {
        Self {
            active: 0, owner_id: 0, c: 0, r: 0, range: 0, remote: 0, kicking: 0, thrown: 0, pass_mask: 0,
            x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, sx: 0.0, sy: 0.0, tx: 0.0, ty: 0.0,
            fuse: 0.0, throw_t: 0.0, anim: 0.0,
        }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Flame {
    pub active: u8,
    pub c: u8,
    pub r: u8,
    pub dir: u8,
    pub is_tip: u8,
    pub is_center: u8,
    pub owner_id: i8,
    pub timer: f32,
    pub max_timer: f32,
}

impl Flame {
    pub const fn empty() -> Self {
        Self { active: 0, c: 0, r: 0, dir: 0, is_tip: 0, is_center: 0, owner_id: 0, timer: 0.0, max_timer: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Item {
    pub active: u8,
    pub c: u8,
    pub r: u8,
    pub kind: u8,
    pub bob: f32,
}

impl Item {
    pub const fn empty() -> Self {
        Self { active: 0, c: 0, r: 0, kind: 0, bob: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Enemy {
    pub active: u8,
    pub kind: u8, // 0..7
    pub dir: u8,
    pub hp: u8,
    pub max_hp: u8,
    pub score: i32,
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub smart: f32,
    pub invuln: f32,
    pub anim: f32,
    pub turn_cd: f32,
}

impl Enemy {
    pub const fn empty() -> Self {
        Self { active: 0, kind: 0, dir: 0, hp: 0, max_hp: 0, score: 0, x: 0.0, y: 0.0, speed: 0.0, smart: 0.0, invuln: 0.0, anim: 0.0, turn_cd: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Boss {
    pub active: u8,
    pub alive: u8,
    pub id: u8, // 0..4
    pub phase: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub invuln: f32,
    pub atk_timer: f32,
    pub anim: f32,
    pub dying_t: f32,
}

impl Boss {
    pub const fn empty() -> Self {
        Self { active: 0, alive: 0, id: 0, phase: 0, hp: 0, max_hp: 0, x: 0.0, y: 0.0, w: 0.0, h: 0.0, vx: 0.0, vy: 0.0, invuln: 0.0, atk_timer: 0.0, anim: 0.0, dying_t: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct BossShot {
    pub active: u8,
    pub spin: u8,
    pub col_idx: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub life: f32,
}

impl BossShot {
    pub const fn empty() -> Self {
        Self { active: 0, spin: 0, col_idx: 0, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, r: 0.0, life: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct SoftBreak {
    pub active: u8,
    pub c: u8,
    pub r: u8,
    pub t: f32,
    pub max_t: f32,
}

impl SoftBreak {
    pub const fn empty() -> Self {
        Self { active: 0, c: 0, r: 0, t: 0.0, max_t: 0.0 }
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct WorldState {
    pub frame: u32,
    pub rng: Rng,
    pub cols: u8,
    pub rows: u8,
    pub tile: f32,
    pub min_c: u8,
    pub max_c: u8,
    pub min_r: u8,
    pub max_r: u8,

    pub mode: u8,
    pub screen: u8,
    pub world_idx: u8,
    pub stage_idx: u8,
    pub hurry_up: u8,
    pub revenge_enabled: u8,
    pub rich_eggs: u8,
    pub exit_c: u8,
    pub exit_r: u8,
    pub exit_revealed: u8,
    pub has_exit: u8,
    pub cores_left: u8,
    pub cores_total: u8,

    pub timer: f32,
    pub tick: f32,
    pub shake_t: f32,
    pub shake_mag: f32,
    pub spiral_timer: f32,
    pub spiral_idx: u16,
    pub spiral_len: u16,
    pub score: i32,
    pub player_count: u8,
    pub warp_count: u8,
    pub winner_id: i8,
    pub battle_rounds_win: u8,

    pub grid: [u8; MAX_GRID],
    pub no_soft: [u8; MAX_GRID],
    pub spiral_c: [u8; MAX_GRID],
    pub spiral_r: [u8; MAX_GRID],
    pub warps_c: [u8; MAX_WARPS],
    pub warps_r: [u8; MAX_WARPS],
    pub battle_scores: [i32; MAX_PLAYERS],

    pub players: [Player; MAX_PLAYERS],
    pub bombs: [Bomb; MAX_BOMBS],
    pub flames: [Flame; MAX_FLAMES],
    pub items: [Item; MAX_ITEMS],
    pub enemies: [Enemy; MAX_ENEMIES],
    pub boss: Boss,
    pub shots: [BossShot; MAX_SHOTS],
    pub breaks: [SoftBreak; MAX_BREAKS],
}

impl WorldState {
    pub const fn new() -> Self {
        Self {
            frame: 0,
            rng: Rng { state: 0 },
            cols: 0, rows: 0, tile: 0.0,
            min_c: 0, max_c: 0, min_r: 0, max_r: 0,
            mode: 0, screen: 0, world_idx: 0, stage_idx: 0,
            hurry_up: 0, revenge_enabled: 0, rich_eggs: 0,
            exit_c: 0, exit_r: 0, exit_revealed: 0, has_exit: 0, cores_left: 0, cores_total: 0,
            timer: 0.0, tick: 0.0, shake_t: 0.0, shake_mag: 0.0,
            spiral_timer: 0.0, spiral_idx: 0, spiral_len: 0,
            score: 0, player_count: 0, warp_count: 0, winner_id: 0, battle_rounds_win: 0,
            grid: [0; MAX_GRID],
            no_soft: [0; MAX_GRID],
            spiral_c: [0; MAX_GRID],
            spiral_r: [0; MAX_GRID],
            warps_c: [0; MAX_WARPS],
            warps_r: [0; MAX_WARPS],
            battle_scores: [0; MAX_PLAYERS],
            players: [Player::empty(); MAX_PLAYERS],
            bombs: [Bomb::empty(); MAX_BOMBS],
            flames: [Flame::empty(); MAX_FLAMES],
            items: [Item::empty(); MAX_ITEMS],
            enemies: [Enemy::empty(); MAX_ENEMIES],
            boss: Boss::empty(),
            shots: [BossShot::empty(); MAX_SHOTS],
            breaks: [SoftBreak::empty(); MAX_BREAKS],
        }
    }

    #[inline]
    pub fn cell(&self, c: i32, r: i32) -> u8 {
        if c < 0 || r < 0 || c >= self.cols as i32 || r >= self.rows as i32 {
            return T_HARD;
        }
        self.grid[(r as usize) * (self.cols as usize) + (c as usize)]
    }

    #[inline]
    pub fn set_cell(&mut self, c: usize, r: usize, v: u8) {
        if c < self.cols as usize && r < self.rows as usize {
            self.grid[r * (self.cols as usize) + c] = v;
        }
    }

    #[inline]
    pub fn is_no_soft(&self, c: usize, r: usize) -> bool {
        if c < self.cols as usize && r < self.rows as usize {
            self.no_soft[r * (self.cols as usize) + c] != 0
        } else {
            true
        }
    }

    pub fn is_solid_for(&self, c: i32, r: i32, pass_soft: bool, ignore_pid: i32) -> bool {
        let t = self.cell(c, r);
        if t == T_HARD || t == T_PRESS || t == T_CORE { return true; }
        if (t == T_SOFT || t == T_KEG) && !pass_soft { return true; }
        for b in &self.bombs {
            if b.active == 0 || b.thrown != 0 { continue; }
            if b.c as i32 == c && b.r as i32 == r {
                if ignore_pid >= 0 && ignore_pid < 8 && (b.pass_mask & (1u8 << ignore_pid)) != 0 {
                    continue;
                }
                return true;
            }
        }
        false
    }

    /// Fast deterministic FNV-1a state checksum for WebRTC Rollback sync verification!
    pub fn checksum(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        let mix = |h: &mut u32, v: u32| {
            *h ^= v;
            *h = h.wrapping_mul(0x0100_0193);
        };
        mix(&mut h, self.frame);
        mix(&mut h, self.rng.state);
        mix(&mut h, self.score as u32);
        for i in 0..(self.cols as usize * self.rows as usize) {
            mix(&mut h, self.grid[i] as u32);
        }
        for i in 0..self.player_count as usize {
            let p = &self.players[i];
            mix(&mut h, (p.x * 16.0) as i32 as u32);
            mix(&mut h, (p.y * 16.0) as i32 as u32);
            mix(&mut h, (p.alive as u32) | ((p.has_tirra as u32) << 1) | ((p.hp as u32) << 4));
        }
        for b in &self.bombs {
            if b.active != 0 {
                mix(&mut h, ((b.c as u32) << 8) | (b.r as u32) | (((b.fuse * 60.0) as u32) << 16));
            }
        }
        h
    }
}
