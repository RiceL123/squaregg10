# Squaregg Bot

A bot that plays Squaregg. It is a program of its own that the game talks to with the
[bot protocol](../../docs/bot-protocol.md), so it is also an example for writing one.

There is no luck in Squaregg, and nothing is hidden. So the bot doesn't need training, it looks ahead: it goes through the
round pop by pop, and after each of them it only keeps the positions that look best, up to 1,000. That is a beam search.
One such search misses a lot, so it makes as many as it has the time for, judges the positions a bit differently in each,
and begins half of them in the middle of the best round so far. The first one only takes a few milliseconds.

| | |
|---|---|
| `src/board.rs`, `src/simd.rs` | Finds everything that can be popped, for 11 rows at once |
| `src/evaluation.rs` | What a position is worth apart from its points. Change the numbers here to make it play differently |
| `src/beam.rs` | One run of the search |
| `src/search.rs` | Uses the time there is for that, and goes on after a pop of the bot or a teammate |
| `src/bot.rs`, `src/protocol.rs` | The messages |
| `src/main.rs` | The program for the desktop |
| `examples/puzzles.rs` | Makes puzzles to pick from for the game |
| `src/worker.rs`, [`web/bots/squaregg-bot/worker.js`](../../web/bots/squaregg-bot/worker.js) | The worker for browsers |
| [`crates/squaregg_rules`](../squaregg_rules) | The rules, which it shares with the game. Only what they allow is suggested |
