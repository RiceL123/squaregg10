# Squaregg Bot

Three bots that play Squaregg. They are one program, which the game talks to with the
[bot protocol](../../docs/bot-protocol.md), so it is also an example for writing one.

| | | Points on average | Longest combo |
|---|---|---|---|
| Squaregg Bot | The strongest. It plans the whole round, and first clears the way for long combos | 2150 | 33 |
| Combo Bot | Goes for the longest combo from here, and when that's over for the next one. It never prepares anything | 1371 | 24 |
| Area Bot | Always pops the biggest area there is, and never looks ahead | 355 | 4 |

That was on 112 maps with 2 seconds to think, with `examples/maps.rs`.

There is no luck in Squaregg, and nothing is hidden. So the strongest bot doesn't need training, it looks ahead: it goes
through the round pop by pop, and after each of them it only keeps the positions that look best, up to 1,000. That is a
beam search. One such search misses a lot, so it makes as many as it has the time for, judges the positions a bit
differently in each, and begins half of them in the middle of the best round so far. The first one only takes a few
milliseconds.

Combo Bot searches in the same way, but only until the combo ends, and the longest one is the best.

| | |
|---|---|
| `src/board.rs`, `src/simd.rs` | Finds everything that can be popped, for 11 rows at once |
| `src/evaluation.rs` | What a position is worth apart from its points. Change the numbers here to make it play differently |
| `src/beam.rs` | One run of the search |
| `src/search.rs` | Uses the time there is for that, and goes on after a pop of the bot or someone else |
| `src/greedy.rs` | Area Bot, which needs no search |
| `src/style.rs` | What the three have in common, and what they are called |
| `src/bot.rs`, `src/protocol.rs` | The messages |
| `src/main.rs` | The program for the desktop: `squaregg-bot`, `squaregg-bot combo` and `squaregg-bot area` |
| `examples/maps.rs` | How many points each of them gets |
| `examples/puzzles.rs` | Makes puzzles to pick from for the game |
| `src/worker.rs`, [`web/bots/squaregg-bot/worker.js`](../../web/bots/squaregg-bot/worker.js) | The worker for browsers |
| [`crates/squaregg_rules`](../squaregg_rules) | The rules, which it shares with the game. Only what they allow is suggested |
