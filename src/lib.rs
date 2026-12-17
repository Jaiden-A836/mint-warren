//! Mint Warren is a small maze chase that plays in a window, with synthesized sound.
//!
//! Movement is "Step by Step" (One cell for each key press), the ghosts are
//! "Wanderers" (Ghosts that roam and sometimes chase) and the rules follow
//! "Sudden Death" (One life, bonus fruit and no second chances). Every level is a new maze built from
//! the seed, with more and faster ghosts.

#[cfg(not(target_os = "macos"))]
compile_error!("Mint Warren supports macOS only.");

pub mod app;
pub mod audio;
pub mod base;
pub mod gui;
pub mod rng;

use std::collections::VecDeque;

use base::{ramp_tick, roll};
pub use base::{Game, Hazard, Input, Pos, Status};

/// Playfield width in cells; always odd.
pub const WIDTH: i32 = 24 | 1;
/// Playfield height in cells; always odd.
pub const HEIGHT: i32 = 15 | 1;
/// Tick after which a game always ends as a win.
pub const TURN_LIMIT: u32 = 966;
/// Milliseconds between ticks on the first level.
pub const TICK_MS: u32 = 160;
/// Name of the counter that grows as the game goes on.
pub const LEVEL_NAME: &str = "Level";
/// Whether the game runs on its own clock (otherwise it waits for each move).
pub const REALTIME: bool = true;
/// Whether Up jumps, which lets the window send Up together with Left or Right.
pub const JUMPING: bool = false;
/// Seed used when none is given on the command line.
pub const DEFAULT_SEED: u64 = 642885768;

const GHOST_BASE: usize = 2;
const DOT_SCORE: u32 = 10;
const GHOST_SCORE: u32 = 200;
const DESIRED_X: usize = 0;
const DESIRED_Y: usize = 1;
const SAFE: usize = 2;
const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// Whether the left and right edges are linked by a tunnel.
const WRAP: bool = false;

/// The player moves one cell per key press and stands still otherwise.
fn move_player(game: &mut Game, input: Input) {
    let (mut dx, dy) = input.axis();
    if dx != 0 && dy != 0 {
        dx = 0;
    }
    if (dx, dy) == (0, 0) {
        return;
    }
    if let Some(next) = neighbor(game, game.player, (dx, dy)) {
        game.player = next;
        game.velocity = (dx, dy);
    }
}

/// Ghosts mostly pick a random way at junctions and sometimes turn towards the player.
fn choose_direction(
    game: &mut Game,
    ghost: Hazard,
    _index: usize,
    options: &[(i32, i32)],
) -> (i32, i32) {
    if game.rng.chance(0.25) {
        return options
            .iter()
            .copied()
            .min_by_key(|dir| {
                distance(
                    neighbor(game, ghost.pos, *dir).unwrap_or(ghost.pos),
                    game.player,
                )
            })
            .unwrap_or((0, 0));
    }
    options[roll(&mut game.rng, 0, options.len() as i32 - 1) as usize]
}

/// Lives at the start of a game.
pub const MAX_LIVES: u32 = 1;
/// Label of the countdown, empty because this game has none.
pub const TIMER_LABEL: &str = "";

fn level_ready(_game: &mut Game) {}

/// One life only. Fruit appears now and then and is worth a lot; clear the dots to go on.
fn evaluate_rules(game: &mut Game) {
    if game.collect_bonus() > 0 {
        game.score += 100 * game.wave;
    }
    if game.bonus.is_empty() && game.every(90) {
        if let Some(cell) = random_open_cell(game) {
            game.bonus.push(cell);
        }
    }
    if game.tick_on(90, 30) {
        game.bonus.clear();
    }
    if game.targets.is_empty() {
        game.score += 100 * game.wave;
        next_level(game);
    }
}

impl Game {
    /// Start a new game on the first maze.
    pub fn new(seed: u64) -> Self {
        let mut game = Self::empty(seed);
        build_level(&mut game);
        respawn(&mut game);
        game
    }

    /// Milliseconds until the next tick; later levels are faster.
    pub fn tick_ms(&self) -> u32 {
        ramp_tick(TICK_MS, self.wave)
    }

    /// Play one tick. Does nothing once the game is over.
    pub fn step(&mut self, input: Input) {
        if self.status != Status::Running {
            return;
        }
        let before = self.score;
        self.event = "move";
        self.turn += 1;
        move_player(self, input);
        let taken = self.collect_targets();
        self.score += taken as u32 * DOT_SCORE;
        resolve_contacts(self);
        if self.status == Status::Running {
            advance_hazards(self);
            resolve_contacts(self);
        }
        if self.status == Status::Running {
            evaluate_rules(self);
        }
        self.timer = (self.timer - 1).max(0);
        self.aux[SAFE] = (self.aux[SAFE] - 1).max(0);
        if self.status == Status::Running && self.turn >= TURN_LIMIT {
            self.status = Status::Won;
        }
        self.settle(before);
    }

    /// A simple computer player: walk to the nearest dot and keep away from ghosts.
    pub fn auto_input(&self) -> Input {
        let goals = if self.targets.is_empty() {
            self.bonus.clone()
        } else {
            self.targets.clone()
        };
        let scared = frightened(self);
        let near_ghost = |cell: Pos| {
            !scared
                && self
                    .hazards
                    .iter()
                    .any(|ghost| distance(ghost.pos, cell) <= 1)
        };
        for avoid in [true, false] {
            if let Some(dir) = first_step(self, &goals, |cell| avoid && near_ghost(cell)) {
                return match dir {
                    (0, -1) => Input::Up,
                    (0, 1) => Input::Down,
                    (-1, 0) => Input::Left,
                    _ => Input::Right,
                };
            }
        }
        Input::Wait
    }
}

fn distance(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

fn frightened(game: &Game) -> bool {
    game.timer > 0 && TIMER_LABEL == "Power"
}

/// The cell next to `pos` in direction `dir`, or `None` when a wall is in the way.
fn neighbor(game: &Game, pos: Pos, dir: (i32, i32)) -> Option<Pos> {
    let mut next = Pos {
        x: pos.x + dir.0,
        y: pos.y + dir.1,
    };
    if WRAP {
        next.x = next.x.rem_euclid(WIDTH);
    }
    (!game.is_wall(next)).then_some(next)
}

fn player_start() -> Pos {
    Pos {
        x: (WIDTH / 2) | 1,
        y: HEIGHT - 2,
    }
}

/// Where ghosts start, in the middle of the maze.
fn homes() -> Vec<Pos> {
    let (cx, cy) = ((WIDTH / 2) | 1, (HEIGHT / 2) | 1);
    [(0, 0), (-2, 0), (2, 0), (0, -2), (0, 2)]
        .iter()
        .map(|(dx, dy)| Pos {
            x: cx + dx,
            y: cy + dy,
        })
        .collect()
}

fn respawn(game: &mut Game) {
    game.player = player_start();
    game.velocity = (0, 0);
    game.aux[DESIRED_X] = 0;
    game.aux[DESIRED_Y] = 0;
    game.aux[SAFE] = 12;
    let homes = homes();
    for (index, ghost) in game.hazards.iter_mut().enumerate() {
        ghost.pos = homes[index % homes.len()];
        ghost.dx = 0;
        ghost.dy = 0;
    }
}

fn lose_life(game: &mut Game) {
    game.lives = game.lives.saturating_sub(1);
    game.event = "hit";
    if game.lives == 0 {
        game.status = Status::Lost;
    } else {
        respawn(game);
    }
}

fn next_level(game: &mut Game) {
    game.wave += 1;
    build_level(game);
    respawn(game);
    game.event = "level";
}

/// A random open cell that is not under the player.
#[allow(dead_code)]
fn random_open_cell(game: &mut Game) -> Option<Pos> {
    for _ in 0..80 {
        let cell = Pos {
            x: roll(&mut game.rng, 1, WIDTH - 2),
            y: roll(&mut game.rng, 1, HEIGHT - 2),
        };
        if !game.is_wall(cell) && cell != game.player {
            return Some(cell);
        }
    }
    None
}

/// Carve a new maze, put dots in every corridor and place the ghosts.
fn build_level(game: &mut Game) {
    let (w, h) = (WIDTH, HEIGHT);
    let index = |x: i32, y: i32| (y * w + x) as usize;
    let mut open = vec![false; (w * h) as usize];
    open[index(1, 1)] = true;
    let mut stack = vec![(1, 1)];
    while let Some(&(x, y)) = stack.last() {
        let options: Vec<(i32, i32)> = DIRS
            .iter()
            .copied()
            .filter(|(dx, dy)| {
                let (nx, ny) = (x + dx * 2, y + dy * 2);
                nx > 0 && nx < w - 1 && ny > 0 && ny < h - 1 && !open[index(nx, ny)]
            })
            .collect();
        if options.is_empty() {
            stack.pop();
            continue;
        }
        let (dx, dy) = options[roll(&mut game.rng, 0, options.len() as i32 - 1) as usize];
        open[index(x + dx, y + dy)] = true;
        open[index(x + dx * 2, y + dy * 2)] = true;
        stack.push((x + dx * 2, y + dy * 2));
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if (x + y) % 2 == 1 && !open[index(x, y)] && game.rng.chance(0.3) {
                open[index(x, y)] = true;
            }
        }
    }
    if WRAP {
        let middle = (h / 2) | 1;
        open[index(0, middle)] = true;
        open[index(w - 1, middle)] = true;
    }
    game.walls.clear();
    game.targets.clear();
    game.bonus.clear();
    game.hazards.clear();
    game.goal = None;
    let start = player_start();
    for y in 0..h {
        for x in 0..w {
            let cell = Pos { x, y };
            if !open[index(x, y)] {
                game.walls.push(cell);
            } else if cell != start {
                game.targets.push(cell);
            }
        }
    }
    let count = (GHOST_BASE + (game.wave / 2) as usize).min(5);
    let homes = homes();
    for slot in 0..count {
        game.hazards
            .push(Hazard::new(homes[slot % homes.len()], 0, 0));
    }
    level_ready(game);
}

/// Take a life from any ghost touching the player, or eat ghosts while they are frightened.
fn resolve_contacts(game: &mut Game) {
    let scared = frightened(game);
    let player = game.player;
    let homes = homes();
    let mut hurt = false;
    for (index, ghost) in game.hazards.iter_mut().enumerate() {
        if ghost.pos != player {
            continue;
        }
        if scared {
            ghost.pos = homes[index % homes.len()];
            game.score += GHOST_SCORE;
        } else {
            hurt = true;
        }
    }
    if hurt && game.aux[SAFE] == 0 {
        lose_life(game);
    }
}

fn flee(game: &Game, from: Pos, options: &[(i32, i32)]) -> (i32, i32) {
    options
        .iter()
        .copied()
        .max_by_key(|dir| distance(neighbor(game, from, *dir).unwrap_or(from), game.player))
        .unwrap_or((0, 0))
}

/// Move every ghost one cell. Frightened ghosts run away at half speed; at first ghosts
/// also rest every fourth tick.
fn advance_hazards(game: &mut Game) {
    let scared = frightened(game);
    let mut hazards = std::mem::take(&mut game.hazards);
    for (index, ghost) in hazards.iter_mut().enumerate() {
        if scared {
            if !game.every(2) {
                continue;
            }
        } else if game.wave < 3 && game.tick_on(4, index as u32) {
            continue;
        }
        let options: Vec<(i32, i32)> = DIRS
            .iter()
            .copied()
            .filter(|dir| neighbor(game, ghost.pos, *dir).is_some())
            .collect();
        if options.is_empty() {
            continue;
        }
        let forward: Vec<(i32, i32)> = options
            .iter()
            .copied()
            .filter(|dir| *dir != (-ghost.dx, -ghost.dy))
            .collect();
        let pool = if forward.is_empty() {
            &options
        } else {
            &forward
        };
        let dir = if scared {
            flee(game, ghost.pos, pool)
        } else {
            choose_direction(game, *ghost, index, pool)
        };
        if let Some(next) = neighbor(game, ghost.pos, dir) {
            ghost.pos = next;
            ghost.dx = dir.0;
            ghost.dy = dir.1;
        }
    }
    game.hazards = hazards;
}

/// Breadth-first search to the nearest goal; returns the first step of the path.
fn first_step(game: &Game, goals: &[Pos], blocked: impl Fn(Pos) -> bool) -> Option<(i32, i32)> {
    let index = |pos: Pos| (pos.y * WIDTH + pos.x) as usize;
    let mut seen = vec![false; (WIDTH * HEIGHT) as usize];
    let mut queue = VecDeque::new();
    seen[index(game.player)] = true;
    for dir in DIRS {
        if let Some(next) = neighbor(game, game.player, dir) {
            if !seen[index(next)] && !blocked(next) {
                seen[index(next)] = true;
                queue.push_back((next, dir));
            }
        }
    }
    while let Some((pos, first)) = queue.pop_front() {
        if goals.contains(&pos) {
            return Some(first);
        }
        for dir in DIRS {
            if let Some(next) = neighbor(game, pos, dir) {
                if !seen[index(next)] && !blocked(next) {
                    seen[index(next)] = true;
                    queue.push_back((next, first));
                }
            }
        }
    }
    None
}
