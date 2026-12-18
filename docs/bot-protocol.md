# Squaregg Bot Protocol

Version 1. With this, anyone can write a bot that plays Squaregg, in any language. The game starts a bot, tells it the
position and asks for moves. It works like the
[Tetris Bot Protocol](https://github.com/tetris-bot-protocol/tbp-spec) and is named after it.

## How they talk

Every message is a JSON object with a `type`.

* **On the web** a bot is a script that the game starts as a module [Web Worker](https://developer.mozilla.org/docs/Web/API/Web_Workers_API).
  They send each other objects with `postMessage`.
* **On the desktop** a bot is a program. The game writes to its standard input and reads from its standard output, one
  message per line. Standard error is free for anything else.

Which bots there are is in [`web/bots/bots.json`](../web/bots/bots.json), and the player chooses one of them. One program
can be several bots: the list can give a script a query, such as `worker.js?style=area`, and a program arguments. The
script finds the query in `self.location.search`.

Both sides ignore messages with a `type` they don't know, and fields they don't know. That way the protocol can grow.

## A round

1. The bot sends `info`.
2. The game sends `rules`, and the bot answers with `ready` or `error`.
3. The game sends `start`. From here on the bot may think.
4. The game sends `suggest`, and the bot answers with `suggestion`.
5. The game plays a move and sends `popped`. Back to 4, until the round is over.
6. The game sends `stop`. For another round or another position it goes on with `start`.
7. The game sends `quit`, or just ends the worker or the program.

In versus, the others pop eggs too, so a `popped` can arrive at any time, also between `suggest` and `suggestion`. This is
what `position` is for: every `start` and `popped` has a new number, and a `suggestion` repeats the one it's for. The game
ignores suggestions for an old position and asks again.

## Areas

A move is the rectangle of squares that gets selected:

```json
{ "left": 3, "right": 5, "lower": 0, "upper": 0 }
```

All four are included. Columns count from 0 at the left, rows from 0 **at the bottom**. The eggs in it have to add up to
the target. Empty squares may be in it, and don't matter: what counts is the smallest rectangle around the eggs.

## From the game to the bot

### `rules`

| Field | |
|---|---|
| `rows`, `cols` | The size of the board: 11 and 18 |
| `target` | What eggs have to add up to: 10 |
| `seconds` | How long a round is: 200 |
| `scoring` | `"standard"`, see [below](#scoring) |

### `start`

Think about this position, and forget the one from before. It doesn't have to be the beginning of a round.

| Field | |
|---|---|
| `position` | The number of this position |
| `board` | A list of rows, the bottom one first. Every row is a list of numbers, with `null` where there is no egg |
| `last_area` | The area that popped last, or `null`. An overlap with it makes a combo |
| `combo` | How many pops in a row have overlapped the one before them |
| `score` | The points so far |
| `left_ms` | How much of the round is left, in milliseconds |
| `pace_ms` | About how long the game waits between two moves of this bot. 0 if it doesn't wait |

### `suggest`

Asks for moves.

| Field | |
|---|---|
| `position` | The position to answer for |
| `think_ms` | The answer should come within this time. A bot that has nothing better to do with it can answer sooner |

### `popped`

A move was made, by the bot or by someone else. The bot goes on from the new position.

| Field | |
|---|---|
| `position` | The number of the new position |
| `area` | The smallest rectangle around the eggs that popped |
| `own` | Whether it was a move of this bot |
| `combo`, `score`, `left_ms` | As in `start`, after the move |

If the board changes in another way, the game sends a new `start`. That happens some time after nothing
adds up to 10 any more, as the eggs that are left shuffle then.

### `stop`

Stop thinking.

### `quit`

Exit.

## From the bot to the game

### `info`

The first message, without being asked.

| Field | |
|---|---|
| `name`, `version`, `author` | For people, as text |
| `protocol` | The version of this protocol: 1 |
| `features` | A list of optional things that the bot supports. There are none yet |

### `ready`

The bot can play with these rules.

### `error`

| Field | |
|---|---|
| `reason` | `"unsupported_rules"`, or another text for people |

### `suggestion`

| Field | |
|---|---|
| `position` | The position that this is for |
| `moves` | Areas, with the best one first. Empty if nothing can be popped |
| `line` | Optional: the areas that the bot expects to pop from here to the end, starting with the first of `moves`. If it stops before the end, the game asks again from there when it needs more |
| `expected` | Optional: what that brings from here on, as `{ "eggs": 12, "area": 40, "combos": 65 }` |

The game plays the first of the moves that is possible. It checks every move with its own rules, so the worst that a
broken bot can do is nothing.

## Scoring

A pop gives the sum of:

* **Eggs:** 1 point for each of them.
* **Area:** the width times the height of the smallest rectangle around them, also counting the empty squares.
* **Combo:** if that rectangle overlaps the one that popped before it, the combo goes up by 1, and otherwise back to 0.
  It gives twice the combo: 2 points for the first one, then 4, 6, 8 and so on.

## An example

`>` is from the game and `<` from the bot. The board is shortened.

```
< {"type":"info","name":"Example","version":"1","author":"You","protocol":1,"features":[]}
> {"type":"rules","rows":11,"cols":18,"target":10,"seconds":200,"scoring":"standard"}
< {"type":"ready"}
> {"type":"start","position":1,"board":[[3,7,4,6,…],…],"last_area":null,"combo":0,"score":0,"left_ms":200000,"pace_ms":1500}
> {"type":"suggest","position":1,"think_ms":500}
< {"type":"suggestion","position":1,"moves":[{"left":0,"right":1,"lower":0,"upper":0}]}
> {"type":"popped","position":2,"area":{"left":0,"right":1,"lower":0,"upper":0},"own":true,"combo":0,"score":4,"left_ms":198500}
> {"type":"suggest","position":2,"think_ms":500}
```

## Adding your own bot

1. Copy [`web/bots/example`](../web/bots/example), a bot in 60 lines of JavaScript that pops the first eggs it finds, to
   `web/bots/<your bot>`. Everything that a bot needs has to be in its folder.
2. Make it better. It can be in any language that runs in a Web Worker, for instance compiled to WebAssembly as
   [ours](../crates/squaregg_bot) is.
3. Add it to [`web/bots/bots.json`](../web/bots/bots.json), where `worker` is the path of its script from there:

   ```json
   {
     "id": "your-bot",
     "name": "Your Bot",
     "author": "You",
     "about": "Pops the first eggs it finds.",
     "worker": "your-bot/worker.js"
   }
   ```

   | Field | |
   |---|---|
   | `id` | For links, such as `#/maps/123456/bot/your-bot`. Small letters, digits and `-`, and it has to stay the same |
   | `name`, `author` | For people |
   | `about` | Optional: what it does, in up to 45 characters. Players see it when they choose a bot |
   | `worker` | The path of the script, and a query if it needs one |
   | `program` | Optional: for the desktop, the name of a program next to the game's own and then its arguments, such as `["squaregg-bot", "area"]`. Without it the bot is only there in browsers |

   The first one in the list has to be the strongest, as replays ask that one for the best play. The list is built into the
   game, so build that again after a change.
4. Open a pull request. Say how many points it gets on some maps and how long it thinks for that.

A bot gets the time of one processor core, and on a phone that is a slow one. The game ends a bot that takes too long to
answer, so look at new messages while it thinks: a worker only gets them when its script is not busy.

To try a bot without the game, start it from the console of the browser on the page of the game:

```js
bot = new Worker("bots/example/worker.js", { type: "module" });
bot.onmessage = ({ data }) => console.log(data);
bot.postMessage({ type: "rules", rows: 11, cols: 18, target: 10, seconds: 200, scoring: "standard" });
```
