//! What the window of Mint Warren can ask for: the page, the game and the sounds.

use std::collections::HashMap;

use crate::audio;
use crate::gui::{Request, Response};
use crate::{Game, Input, Status};

const PAGE: &str = include_str!("../assets/index.html");

/// A running game and the seed it started from.
#[derive(Debug)]
pub struct App {
    seed: u64,
    game: Game,
    sounds: HashMap<String, Vec<u8>>,
}

impl App {
    /// Start with a fresh game.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            game: Game::new(seed),
            sounds: HashMap::new(),
        }
    }

    /// WAV data of a sound. Each sound is synthesized once and then reused.
    fn sound(&mut self, name: &str) -> Option<Vec<u8>> {
        if let Some(data) = self.sounds.get(name) {
            return Some(data.clone());
        }
        let data = audio::clip(name, self.seed)?;
        self.sounds.insert(name.to_owned(), data.clone());
        Some(data)
    }

    /// Answer one request from the page.
    pub fn handle(&mut self, request: &Request) -> Response {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => Response::html(PAGE),
            ("GET", "/api/state") => Response::json(self.game.snapshot(self.seed, "state")),
            ("POST", "/api/new") => {
                if let Some(seed) = request.param("seed").and_then(|text| text.parse().ok()) {
                    self.seed = seed;
                } else {
                    self.seed = self.seed.wrapping_add(1);
                }
                self.game = Game::new(self.seed);
                self.sounds.clear();
                Response::json(self.game.snapshot(self.seed, "start"))
            }
            ("POST", "/api/step") => {
                let Some(input) = request
                    .param("input")
                    .and_then(|name| Input::from_name(&name))
                else {
                    return Response::error(400, "unknown input");
                };
                Response::json(self.step(input))
            }
            ("GET", path) => match path
                .strip_prefix("/audio/")
                .and_then(|name| name.strip_suffix(".wav"))
            {
                Some(name) => self
                    .sound(name)
                    .map_or_else(|| Response::text(404, "no such sound"), Response::wav),
                None => Response::text(404, "not found"),
            },
            _ => Response::text(404, "not found"),
        }
    }

    fn step(&mut self, input: Input) -> String {
        let was_running = self.game.status == Status::Running;
        self.game.step(input);
        let event = if was_running { self.game.event } else { "idle" };
        self.game.snapshot(self.seed, event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(path: &str, body: &str) -> Request {
        Request {
            method: "POST".into(),
            path: path.into(),
            body: body.into(),
            ..Request::default()
        }
    }

    fn get(path: &str) -> Request {
        Request {
            method: "GET".into(),
            path: path.into(),
            ..Request::default()
        }
    }

    #[test]
    fn serves_the_page_and_the_state() {
        let mut app = App::new(1);
        let page = app.handle(&get("/"));
        assert_eq!(page.status, 200);
        assert!(String::from_utf8_lossy(&page.body).contains("<canvas"));
        let state = app.handle(&get("/api/state"));
        assert!(String::from_utf8_lossy(&state.body).contains("\"status\":\"running\""));
    }

    #[test]
    fn steps_change_the_turn_and_report_an_event() {
        let mut app = App::new(1);
        let reply = app.handle(&post("/api/step", "input=wait"));
        let text = String::from_utf8_lossy(&reply.body).into_owned();
        assert!(text.contains("\"turn\":1"), "{text}");
        assert!(text.contains("\"event\":"));
    }

    #[test]
    fn bad_input_is_rejected() {
        let mut app = App::new(1);
        assert_eq!(app.handle(&post("/api/step", "input=fly")).status, 400);
        assert_eq!(app.handle(&post("/api/step", "")).status, 400);
        assert_eq!(app.handle(&get("/nothing")).status, 404);
    }

    #[test]
    fn new_games_restart_with_the_given_seed() {
        let mut app = App::new(1);
        app.handle(&post("/api/step", "input=wait"));
        let reply = app.handle(&post("/api/new", "seed=9"));
        let text = String::from_utf8_lossy(&reply.body).into_owned();
        assert!(
            text.contains("\"seed\":9") && text.contains("\"turn\":0"),
            "{text}"
        );
    }

    #[test]
    fn serves_every_sound() {
        let mut app = App::new(1);
        for name in [
            "move", "collect", "hit", "win", "lose", "jump", "level", "music",
        ] {
            let reply = app.handle(&get(&format!("/audio/{name}.wav")));
            assert_eq!(reply.status, 200, "{name}");
            assert_eq!(&reply.body[..4], b"RIFF");
        }
        assert_eq!(app.handle(&get("/audio/none.wav")).status, 404);
    }

    #[test]
    fn a_finished_game_stays_finished() {
        let mut app = App::new(2);
        let mut last = String::new();
        for _ in 0..crate::TURN_LIMIT + 5 {
            let name = app.game.auto_input().name();
            last = String::from_utf8_lossy(
                &app.handle(&post("/api/step", &format!("input={name}")))
                    .body,
            )
            .into_owned();
        }
        assert!(!last.contains("\"status\":\"running\""), "{last}");
        assert!(last.contains("\"event\":\"idle\""), "{last}");
    }
}
