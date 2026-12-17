# Squaregg Bot

A bot that plays Squaregg. It is a program of its own that the game talks to with the
[bot protocol](../../docs/bot-protocol.md), so it is also an example for writing one.

There is no luck in Squaregg, and nothing is hidden. So the bot doesn't need training, it looks ahead: it goes through the
round pop by pop, and after each of them it only keeps the few thousand positions that look best. That is a beam search.

| | |
|---|---|
| `src/board.rs`, `src/simd.rs` | Finds everything that can be popped, for 11 rows at once |
| `src/evaluation.rs` | What a position is worth apart from its points. Change the numbers here to make it play differently |
| `src/beam.rs` | One run of the search |
| `src/search.rs` | Uses the time there is for that, and goes on after a pop of the bot or a teammate |
| `src/bot.rs`, `src/protocol.rs` | The messages |
| `src/main.rs` | The program for the desktop |
| `src/worker.rs`, [`web/bots/squaregg-bot/worker.js`](../../web/bots/squaregg-bot/worker.js) | The worker for browsers |
| [`crates/squaregg_rules`](../squaregg_rules) | The rules, which it shares with the game. Only what they allow is suggested |
