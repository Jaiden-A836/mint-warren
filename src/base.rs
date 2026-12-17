//! The parts every arcade game shares: commands, cells, the state of a game and its JSON view.

use crate::rng::Rng;
use crate::{HEIGHT, JUMPING, LEVEL_NAME, MAX_LIVES, REALTIME, TIMER_LABEL, TURN_LIMIT, WIDTH};

/// A player command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Towards the top, or jump.
    Up,
    /// Towards the bottom.
    Down,
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Jump and move left at the same time.
    UpLeft,
    /// Jump and move right at the same time.
    UpRight,
    /// Let the turn pass.
    Wait,
}

impl Input {
    /// Parse a key: `w`, `a`, `s`, `d` or `.` (wait).
    pub fn from_char(key: char) -> Option<Self> {
        match key.to_ascii_lowercase() {
            'w' => Some(Self::Up),
            's' => Some(Self::Down),
            'a' => Some(Self::Left),
            'd' => Some(Self::Right),
            '.' => Some(Self::Wait),
            _ => None,
        }
    }

    /// Parse a name sent by the window: `up`, `down`, `left`, `right`, `upleft`, `upright` or `wait`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "upleft" => Some(Self::UpLeft),
            "upright" => Some(Self::UpRight),
            "wait" => Some(Self::Wait),
            _ => None,
        }
    }

    /// The command as the name the window uses.
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::UpLeft => "upleft",
            Self::UpRight => "upright",
            Self::Wait => "wait",
        }
    }

    /// Horizontal and vertical direction of the command, each -1, 0 or 1.
    pub fn axis(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
            Self::UpLeft => (-1, -1),
            Self::UpRight => (1, -1),
            Self::Wait => (0, 0),
        }
    }
}

/// A cell on the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    /// Column, `0` is the left edge.
    pub x: i32,
    /// Row, `0` is the top edge.
    pub y: i32,
}

/// A moving obstacle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hazard {
    /// Current cell.
    pub pos: Pos,
    /// Horizontal speed in cells per turn.
    pub dx: i32,
    /// Vertical speed in cells per turn.
    pub dy: i32,
    /// Free value for the hazard style, for example a mode or a countdown.
    pub state: i32,
}

impl Hazard {
    /// A hazard at `pos` moving by `dx` and `dy` each turn.
    pub fn new(pos: Pos, dx: i32, dy: i32) -> Self {
        Self {
            pos,
            dx,
            dy,
            state: 0,
        }
    }
}

/// Progress of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The game is still going.
    Running,
    /// The player met the winning condition.
    Won,
    /// The player lost.
    Lost,
}

/// The complete state of one game.
#[derive(Debug, Clone)]
pub struct Game {
    /// Player position.
    pub player: Pos,
    /// Player momentum, used by movement styles with inertia or gravity.
    pub velocity: (i32, i32),
    /// Active hazards.
    pub hazards: Vec<Hazard>,
    /// Collectible targets.
    pub targets: Vec<Pos>,
    /// Special collectibles such as power pellets or fruit.
    pub bonus: Vec<Pos>,
    /// Solid cells.
    pub walls: Vec<Pos>,
    /// The cell that finishes a level, when there is one.
    pub goal: Option<Pos>,
    /// Points scored so far.
    pub score: u32,
    /// Turns played so far.
    pub turn: u32,
    /// Current wave or level, starting at 1.
    pub wave: u32,
    /// Lives left.
    pub lives: u32,
    /// A countdown shown next to the score, `0` when unused.
    pub timer: i32,
    /// Free counters for the game style.
    pub aux: [i32; 4],
    /// Whether the game is over.
    pub status: Status,
    /// What happened in the last turn; the window turns it into a sound.
    pub event: &'static str,
    pub(crate) rng: Rng,
}

/// Interval between turns after `level - 1` levels: every level is a little faster, up to twice as fast.
pub fn ramp_tick(base: u32, level: u32) -> u32 {
    let scale = 0.94f64.powi(level.saturating_sub(1) as i32).max(0.5);
    (f64::from(base) * scale) as u32
}

pub(crate) fn roll(rng: &mut Rng, low: i32, high: i32) -> i32 {
    rng.range(i64::from(low), i64::from(high)) as i32
}

impl Game {
    /// A game with nothing on the field yet.
    pub fn empty(seed: u64) -> Self {
        Self {
            player: Pos { x: 0, y: 0 },
            velocity: (0, 0),
            hazards: Vec::new(),
            targets: Vec::new(),
            bonus: Vec::new(),
            walls: Vec::new(),
            goal: None,
            score: 0,
            turn: 0,
            wave: 1,
            lives: MAX_LIVES,
            timer: 0,
            aux: [0; 4],
            status: Status::Running,
            event: "start",
            rng: Rng::new(seed),
        }
    }

    /// Whether a cell is inside the field.
    pub fn in_field(pos: Pos) -> bool {
        (0..WIDTH).contains(&pos.x) && (0..HEIGHT).contains(&pos.y)
    }

    /// Whether a cell is solid. Cells outside the field count as solid.
    pub fn is_wall(&self, pos: Pos) -> bool {
        !Self::in_field(pos) || self.walls.contains(&pos)
    }

    /// Whether any hazard shares the player's cell.
    pub fn hazard_hit(&self) -> bool {
        self.hazards.iter().any(|hazard| hazard.pos == self.player)
    }

    /// Remove targets on the player's cell and return how many were taken.
    pub fn collect_targets(&mut self) -> usize {
        let before = self.targets.len();
        let player = self.player;
        self.targets.retain(|target| *target != player);
        before - self.targets.len()
    }

    /// Remove bonus items on the player's cell and return how many were taken.
    pub fn collect_bonus(&mut self) -> usize {
        let before = self.bonus.len();
        let player = self.player;
        self.bonus.retain(|item| *item != player);
        before - self.bonus.len()
    }

    /// Whether the current turn is a multiple of `n`.
    #[allow(unknown_lints, clippy::manual_is_multiple_of)]
    pub fn every(&self, n: u32) -> bool {
        n != 0 && self.turn % n == 0
    }

    /// Whether `turn + offset` is a multiple of `n`.
    #[allow(unknown_lints, clippy::manual_is_multiple_of)]
    pub fn tick_on(&self, n: u32, offset: u32) -> bool {
        n != 0 && (self.turn + offset) % n == 0
    }

    /// Decide what to tell the window about the turn that just ended.
    pub fn settle(&mut self, score_before: u32) {
        self.event = match self.status {
            Status::Won => "win",
            Status::Lost => "lose",
            Status::Running if self.score < score_before || self.event == "hit" => "hit",
            Status::Running if self.event == "level" => "level",
            Status::Running if self.score > score_before => "collect",
            Status::Running if self.event == "jump" => "jump",
            Status::Running => "move",
        };
    }

    /// The field as text: `@` player, `X` hazard, `*` target, `+` bonus, `#` wall, `G` goal, `.` empty.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let cell = Pos { x, y };
                let symbol = if cell == self.player {
                    '@'
                } else if self.hazards.iter().any(|hazard| hazard.pos == cell) {
                    'X'
                } else if self.targets.contains(&cell) {
                    '*'
                } else if self.bonus.contains(&cell) {
                    '+'
                } else if self.walls.contains(&cell) {
                    '#'
                } else if self.goal == Some(cell) {
                    'G'
                } else {
                    '.'
                };
                out.push(symbol);
            }
            out.push('\n');
        }
        out
    }

    /// The whole state as a JSON document for the window. `event` names what just happened.
    pub fn snapshot(&self, seed: u64, event: &str) -> String {
        let cells = |cells: &mut dyn Iterator<Item = Pos>| {
            let list: Vec<String> = cells.map(|c| format!("[{},{}]", c.x, c.y)).collect();
            format!("[{}]", list.join(","))
        };
        let goal = self
            .goal
            .map_or_else(|| "null".to_owned(), |g| format!("[{},{}]", g.x, g.y));
        let status = match self.status {
            Status::Running => "running",
            Status::Won => "won",
            Status::Lost => "lost",
        };
        format!(
            "{{\"width\":{WIDTH},\"height\":{HEIGHT},\"player\":[{},{}],\"hazards\":{},\"targets\":{},\"bonus\":{},\"walls\":{},\"goal\":{goal},\"score\":{},\"turn\":{},\"turn_limit\":{TURN_LIMIT},\"wave\":{},\"level_name\":\"{LEVEL_NAME}\",\"lives\":{},\"max_lives\":{MAX_LIVES},\"timer\":{},\"timer_label\":\"{TIMER_LABEL}\",\"realtime\":{REALTIME},\"jumping\":{JUMPING},\"status\":\"{status}\",\"seed\":{seed},\"tick_ms\":{},\"event\":\"{event}\"}}",
            self.player.x,
            self.player.y,
            cells(&mut self.hazards.iter().map(|h| h.pos)),
            cells(&mut self.targets.iter().copied()),
            cells(&mut self.bonus.iter().copied()),
            cells(&mut self.walls.iter().copied()),
            self.score,
            self.turn,
            self.wave,
            self.lives,
            self.timer,
            self.tick_ms(),
        )
    }

    /// One line describing the current state.
    pub fn summary(&self) -> String {
        format!(
            "status={:?} score={} turn={}/{} wave={} lives={}",
            self.status, self.score, self.turn, TURN_LIMIT, self.wave, self.lives
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_SEED;

    fn play_automatically(seed: u64) -> Game {
        let mut game = Game::new(seed);
        while game.status == Status::Running {
            let input = game.auto_input();
            game.step(input);
        }
        game
    }

    fn sane(game: &Game) {
        assert!(
            Game::in_field(game.player),
            "player left the field: {:?}",
            game.player
        );
        assert!(
            !game.walls.contains(&game.player),
            "player is inside a wall: {:?}",
            game.player
        );
        assert!(
            game.hazards.iter().all(|h| Game::in_field(h.pos)),
            "hazard left the field"
        );
        assert!(
            game.targets.iter().all(|t| Game::in_field(*t)),
            "target left the field"
        );
        assert!(game.lives <= MAX_LIVES);
    }

    #[test]
    fn games_end_by_the_turn_limit() {
        for seed in 0..12 {
            let game = play_automatically(seed);
            assert_ne!(game.status, Status::Running);
            assert!(game.turn <= TURN_LIMIT);
        }
    }

    #[test]
    fn same_seed_plays_out_identically() {
        let a = play_automatically(DEFAULT_SEED);
        let b = play_automatically(DEFAULT_SEED);
        assert_eq!(a.summary(), b.summary());
        assert_eq!(a.render(), b.render());
    }

    #[test]
    fn everything_stays_on_the_field() {
        let keys = [
            Input::Up,
            Input::Down,
            Input::Left,
            Input::Right,
            Input::UpLeft,
            Input::UpRight,
            Input::Wait,
        ];
        for seed in [3, 11] {
            let mut chooser = Rng::new(9);
            let mut game = Game::new(seed);
            sane(&game);
            while game.status == Status::Running {
                let key = chooser.pick(&keys).copied().unwrap_or(Input::Wait);
                game.step(key);
                sane(&game);
            }
        }
    }

    #[test]
    fn a_game_gets_faster_but_never_stops() {
        let game = Game::new(1);
        assert!(game.tick_ms() > 0);
        assert!(ramp_tick(100, 20) >= 50);
        assert!(ramp_tick(100, 3) < ramp_tick(100, 1));
    }

    #[test]
    fn finished_games_ignore_input() {
        let mut game = play_automatically(1);
        let before = game.summary();
        game.step(Input::Up);
        assert_eq!(game.summary(), before);
    }

    #[test]
    fn snapshot_is_complete_json() {
        let game = Game::new(4);
        let text = game.snapshot(4, "start");
        for key in [
            "width", "height", "player", "hazards", "targets", "bonus", "walls", "goal", "score",
            "lives", "realtime", "jumping", "status", "tick_ms", "event",
        ] {
            assert!(text.contains(&format!("\"{key}\":")), "missing {key}");
        }
        assert!(text.ends_with('}'));
    }

    #[test]
    fn names_parse_to_inputs() {
        assert_eq!(Input::from_name("left"), Some(Input::Left));
        assert_eq!(Input::from_name("upright"), Some(Input::UpRight));
        assert_eq!(Input::from_name("wait"), Some(Input::Wait));
        assert_eq!(Input::from_name("LEFT"), None);
        for input in [
            Input::Up,
            Input::Down,
            Input::Left,
            Input::Right,
            Input::UpLeft,
            Input::UpRight,
            Input::Wait,
        ] {
            assert_eq!(Input::from_name(input.name()), Some(input));
        }
    }

    #[test]
    fn keys_parse_case_insensitively() {
        assert_eq!(Input::from_char('W'), Some(Input::Up));
        assert_eq!(Input::from_char('.'), Some(Input::Wait));
        assert_eq!(Input::from_char('x'), None);
    }

    #[test]
    fn render_draws_every_cell() {
        let text = Game::new(1).render();
        assert_eq!(text.lines().count(), HEIGHT as usize);
        assert!(text
            .lines()
            .all(|line| line.chars().count() == WIDTH as usize));
        assert_eq!(text.matches('@').count(), 1);
    }
}
