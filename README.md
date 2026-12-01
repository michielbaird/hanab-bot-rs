# hanab-bot-rs

[![CI](https://github.com/michielbaird/hanab-bot-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/michielbaird/hanab-bot-rs/actions/workflows/ci.yml)

An unofficial Rust port of [scala-bot](https://github.com/will-hanabi-bot/scala-bot), a deterministic Hanabi bot for
[hanab.live](https://hanab.live). It plays H-Group conventions (levels 1-13), Referential Sieve and Reactor. GPLv3, like the original. Repository: <https://github.com/michielbaird/hanab-bot-rs>.

```
cargo build --release
cargo test -j2

# self-play (no network)
cargo run --release --bin self_play -- games=10 players=3 convention=HGroup5

# the hanab.live bot: put HANABI_USERNAME0 / HANABI_PASSWORD0 (and optionally HANABI_HOSTNAME) in ./.env
cargo run --release --bin bot -- index=0

# several bots in one process (HANABI_USERNAME0/1/2 ...): one login, connection and decision thread each
cargo run --release --bin bot -- index=0,1,2
```

Hosting several bots in one process shares the (small) variant tables and the runtime; a bot's memory is a few MB.
With several bots, console commands take the bot's index or username first (`1 hand Bob`). Logging in the live bot is compiled out unless
you build with `--features verbose-logs`.

Then PM the bot `!settings HGroup5` (or `Reactor1`, `RefSieve`, ...), and create a table and invite or `!join` it.
Other tools: `replay`, `analyze` (exported games).

See `HANDOFF.md` for the current state and how to continue, `PLAN.md` for the milestones, `PORTING_NOTES.md` for the design
and Scala-vs-Rust differences, and `FIX_LATER.md` for Scala oddities noted during the port.

## Using it as a library

The `net` feature (on by default) is everything that touches the network: the `bot` and `analyze_history` binaries, which use tokio, a websocket
client and an HTTP client, and downloading a game by replay id. Without it the crate depends on serde and nothing else, so it can be embedded in
another program (an app, a different transport) that owns the connection:

```toml
hanab-bot-rs = { git = "https://github.com/michielbaird/hanab-bot-rs", default-features = false }
```

```rust
use std::sync::mpsc;
use hanab_bot::basics::Variant;
use hanab_bot::client::{BotClient, BotConfig, Out};

// Once per process: the contents of hanab.live's variants.json and suits.json (fetched by you).
Variant::init(&variants_json, &suits_json)?;

let (tx, rx) = mpsc::channel();
let mut client = BotClient::new(BotConfig::default(), tx);

// For every text message the websocket delivers (this can take seconds when the bot is choosing a move,
// so call it from a worker thread, not a UI thread):
client.handle_msg(&text);

// Whatever the bot wants to say back, in order:
for out in rx.try_iter() {
    match out {
        Out::Send(text) => { /* write it to the websocket */ }
        Out::Wait(pause) => { /* wait this long before the next one (the bot paces its moves) */ }
    }
}
```

The bot's `!analyze <replayId> <convention>` command fetches the game from the server. With the `net` feature it does that over HTTPS; without it
(as above) it needs a fetcher from the app that owns the network, which the library has no HTTP client for:

```rust
use hanab_bot::tools::game_data::ExportFetcher;

#[derive(Debug)]
struct MyFetcher; // whatever your app uses to fetch a URL; it may block (the command runs on its own thread)

impl ExportFetcher for MyFetcher {
    fn fetch(&self, hostname: &str, id: &str) -> Result<String, String> {
        /* the text of https://{hostname}/export/{id} */
    }
}

let config = BotConfig { export_fetcher: Some(std::sync::Arc::new(MyFetcher)), ..BotConfig::default() };
```

Without one, `!analyze` answers that this build has no way to fetch games. (`GameData::fetch_with(&fetcher, hostname, id)` does the same outside the bot.)

Choosing a move can take seconds late in a game at 5 or more players. `hanab_bot::budget::set_default_move_timeout(Some(duration))` (process-wide; the
library has none by default) makes the lookahead of a move stop where it is once its budget is spent (every action is still evaluated, only less deep), so a move
is bounded; a move that finishes in time is the same as without one. (The moves then depend on how fast the machine is when a budget is spent.)

Analysing a finished game (`Game::analyze_comments_with`, after rebuilding it with `tools::game_data::build_game`) replays it once per player,
on one thread per player by default (`threads: 1` keeps it on the calling thread), and can report progress and be cancelled:

```rust
use std::sync::atomic::AtomicBool;
use hanab_bot::basics::game::{AnalysisOptions, AnalysisProgress, Cancelled};

let cancel = AtomicBool::new(false); // set it from another thread (e.g. the UI) to stop
let progress = |p: AnalysisProgress| { /* p.moves_done out of p.moves_total */ };
match game.analyze_comments_with(&AnalysisOptions { progress: Some(&progress), cancel: Some(&cancel), ..Default::default() }) {
    Ok(comments) => { /* each has a turn, player_index, mistake flag and text */ }
    Err(Cancelled) => {}
}
```

Logging into hanab.live (the `POST /login` that returns the session cookie) and the websocket itself are the embedder's job; `src/bin/bot.rs`
shows the whole thing, including reconnecting and pacing. Several `BotClient`s can run in one process, each on its own thread. The `!analyze`
chat command needs the `net` feature and answers that it is unavailable without it.

## Changing the convention

The bot's commands start with `!` (hanab.live keeps `/<command>` for itself, so a `/settings` typed in its chat may never reach the bot; the bot takes `/` as well as `!`, which is what it used before version 1.6.3).

PM the bot (or say in the table chat) `!settings <convention>` / `!setall <convention>`, for example `HGroup3`, `Reactor1`, `RefSieve`. That applies from the **next** game; the
game in progress is still played with the convention it started with, and the bot says so.

A bot can be at several tables at once, each with its own convention, so a command is about **your** table (a person is at one table at a time):

- A PM from someone at one of the bot's tables sets that table. The bot says in the table's chat which convention it will play there when it joins, and again
  when you change it before the game. A rematch (the next game of the same people) keeps the table's convention.
- `!setall <convention>` in a table's chat sets that table, for every bot at it.
- A PM from someone at none of its tables sets the default for the tables it comes to later (Reactor until you say). With several tables, `!settings` on its own
  tells you the setting of your table and the default.
- `!start`, `!leave`, `!terminate` and `!stay` are likewise about your table, and the bot goes back to all its games after a reconnect.

To switch the game in progress, add `force`:

```
!settings HGroup3 force
```

The bot rebuilds the game from its start with the new convention, rewrites its notes (the first card now names the new convention; notes the old
convention wrote on other cards are updated or cleared), says so at the table and replays the whole game to catch up, then carries on (and plays at
once if it is its turn). Its earlier moves were made with the old convention and some of them may now be read differently, which can cause
misreads, but that is usually better than ending the game with a strike. Only players in the current game can force a switch. The rewrite sends one note per
card, so it takes some seconds.

## Docker

```
docker build -t hanab-bot-rs .

# the bots: accounts come from the environment (HANABI_USERNAME0/PASSWORD0, ...), see below for PUID/PGID
docker run -d --name hanab-bots --restart unless-stopped \
    -e PUID=1026 -e PGID=100 --env-file .env -v /volume1/docker/hanab:/data \
    hanab-bot-rs bot index=0,1,2

# analyze the bots' games (reads /data/feedback.jsonl, writes /data/analysis)
docker run --rm -e PUID=1026 -e PGID=100 -v /volume1/docker/hanab:/data \
    hanab-bot-rs analyze_history users=bot1,bot2,bot3 since=2026-10-27
```

- **Command:** the image has no default command; give the program and its arguments (`bot index=0,1,2`, or `bot index=0` for one account).
  Programs: `bot`, `analyze_history`, `analyze`, `replay`, `self_play`.
- **User:** the container starts as root only to make `/data` belong to `PUID:PGID` (default `10001:10001`), then drops to that user. Set both to
  the owner of the data folder on the host (on a NAS, the UID/GID of the account that owns the share). If the platform already starts the
  container as a non-root user (`--user`), the entrypoint just runs the command as that user and `/data` must be writable by it.
- **Data:** `/data` is the working directory; `feedback.jsonl` and the analysis output (`/data/analysis`) live there.

## Development

CI (`.github/workflows/ci.yml`) runs on every push to `main` and every pull request:

| Job | What it checks | Same thing locally |
|---|---|---|
| test | all tests, with and without the `net` feature | `cargo test --locked` and `cargo test --locked --no-default-features` |
| fmt and clippy | formatting and no clippy warnings, both feature sets | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings` (and with `--no-default-features`) |
| library has no network dependencies | the library without `net` builds and its dependency tree has no tokio, reqwest, hyper, tungstenite or futures | `cargo tree --no-default-features -e normal` |
| docker image | the image builds; no command gives the usage message; `PUID`/`PGID` are honoured and own `/data`; the bot starts | `docker build -t hanab-bot-rs .` |

## Benchmark

`benchmark` plays the same seeded self-play games repeatedly and prints the time per repetition, a fingerprint of every move played (to check that
a change did not alter the bot's behaviour) and, with `--features stats`, counts of the work done. See [PERFORMANCE.md](PERFORMANCE.md).

## Reporting problems

Open an issue at <https://github.com/michielbaird/hanab-bot-rs/issues> (the bug report template asks for the replay link, which bot and
convention, and what you expected). In a game you can also PM the bot `!feedback <what happened>`. Known problems, including the ones the
original scala-bot still has open, are tracked there too.

## Feedback

When a game starts the bot tells the table (once per person per 24 hours, so "Play again", which keeps the chat, doesn't repeat it): *"I'm an unofficial Rust port of scala-bot. If I'm behaving weirdly, please send feedback with:
/pm <bot> !feedback <what happened>"*. `!feedback <message>` (by PM) appends a JSON line to `feedback.jsonl` with the sender, the message, the bot's
convention and version, the table, variant, players, turn and the game's seed. `convention` is the one the game is being played with; `setting` is what the bot will use for its next game (a `!settings` change during a game only applies from the next game, and the bot says so). The game itself is in the bot's history on hanab.live. Messages are limited to 1000 characters and 5 per person per hour.

| Environment variable | Effect |
|---|---|
| `HANABI_FEEDBACK_FILE` | file to append to (default `feedback.jsonl`; `off` or empty turns `!feedback` off) |
| `HANABI_ENDGAME_THREADS` | how many threads one endgame search may use (default `1`). The move chosen is the same for any number, as long as the search finishes in time; more threads make that likelier. Several bots in one process share the cores, so keep it low there |
| `HANABI_ENDGAME_TIMEOUT_MS` | how long the endgame solver may search per move (default `3000`; self-play often hits the limit, so raise it if you have time to spare) |
| `HANABI_MOVE_TIMEOUT_MS` | how long choosing a move may take before its lookahead is cut short (default `5000`; `0` is no limit). A move that finishes sooner is the same as without a limit; only a few late moves at 5 players take longer |
| `HANABI_FEEDBACK_INTRO` | `0` stops the announcement at the start of each game (default `1`) |
| `HANABI_LEAVE_REPLAY_IF_ONLY_BOTS` | `0` keeps a bot in a replay (of a game it played, or one it was invited to) when only bots are left watching it (default `1`: it leaves). A bot also leaves a pregame once only bots are left at the table; `!stay` (by PM) keeps it there |
| `HANABI_BOT_NAME_PREFIXES` | comma-separated name prefixes (for example `my-bot-`) of accounts that count as bots in the two rules above. The accounts that hanab.live marks as bots (those that logged in with `client=bot`, which is what this bot does) count as well, so this is only for a bot that the server does not mark. Someone who has not shown up in the lobby yet counts as a person |

## Analyzing the bots' games

```
cargo run --release --bin analyze_history -- users=bot1,bot2,bot3 since=2026-10-27 feedback=feedback.jsonl out=analysis threads=2
```

Lists each user's games from the public hanab.live history, fetches every replay, and analyzes it with the convention the bot wrote in its first-card
note (`convention=` is the fallback). Per game it writes `analysis/<id>.txt` (readable) and `<id>.json`; games already analyzed are reused
(`force=1` redoes them, e.g. after upgrading the bot). Games that a player terminated (or that timed out) are counted separately, with who ended them and after how many actions, and are left out of the averages. `analysis/summary.md` has a table per convention (average score, perfect games, strikeouts,
how often the bot disagrees with its own moves and with everyone else's) and a list of games worth a look, with any `!feedback` that carries the
same seed. A disagreement with the bot's *own* move means the bot has changed since or isn't deterministic; disagreements with humans are expected.

Endgame comments compare the winrates of the bot's move and the player's move from the real position at that turn (everyone's hand revealed, including the mover's own), so they are about what really happens, not about what the bot's conventions would have predicted.
The searches run on a time budget, so their fractions are not exact: it is only a "mistake!" when the move played can't win and the bot's can, and otherwise a "suggest" when the bot's move is clearly better. A search that runs out of time says nothing, and a game that was won only hears about a move that was at least 50 points better (as a "suggest", never a "mistake!").
`ANALYZE_ENDGAME_TIMEOUT_MS` (default 500) sets how long each endgame winrate may take.
