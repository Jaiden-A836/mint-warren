# Mint Warren

Mint Warren is a maze chase with Step by Step movement, Wanderers as hazards and Sudden Death rules. It gets harder as you play, keeps your best score and has sound synthesized in code. Rust, browser window; covered by tests, no extra dependencies.

**Works on:** macOS only. **Edition:** Rust, browser window.

## How it plays

| Part | Choice | What it does |
| --- | --- | --- |
| Movement | Step by Step | One cell for each key press |
| Rules | Sudden Death | One life, bonus fruit and no second chances |
| Hazards | Wanderers | Ghosts that roam and sometimes chase |
| Look | Cartoon | Round, friendly shapes with bold outlines |
| Theme | Ocean Pulse | Accent colour #33EDF8 |

You get one life. Eat the dots and grab the fruit while it lasts. The field is 24 by 15 cells. The game gets faster with every
level, your best score is kept in the browser, and a game ends when you lose or after at most
966 ticks. Games are deterministic: the same `--seed` always plays out the same way.
All sounds and the music are synthesized by the program at start-up; no audio files are shipped.

## Play

You need [Rust](https://rustup.rs). Then, in this folder:

```bash
cargo run --release
```

Your browser opens the game. Arrow keys or W A S D to steer. Your hero keeps moving until it hits a wall. Press `Space` to pause and `M` to
mute. On-screen buttons work too. If the browser does not open, copy the address printed in the
terminal. Press `Ctrl+C` in the terminal to quit.

Options: `--seed N` replays a game, `--port N` fixes the port, `--no-open` only prints the address,
`--smoke` runs a quick self check and prints a JSON summary.

The window listens on `127.0.0.1` only and every request needs a random token printed in the address.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
